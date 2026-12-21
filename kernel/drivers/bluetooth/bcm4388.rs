//! Polled native PCIe HCI transport. The platform maps one coherent arena and retains it until reboot.
use core::{
    ptr,
    sync::atomic::{fence, Ordering},
};
use infinity_bluetooth::bcm4388::{self as ipc, Boot, Error, Mapping, Registers};
const SIZE: usize = 0x400000;
const FW: usize = 0x100000;
const CAL: usize = 0x91000;
const PTB: usize = 0xa1000;
const TX: [usize; 7] = [0x1000, 0x5000, 0, 0, 0, 0x22000, 0x23000];
const CQ: [usize; 3] = [0x4000, 0xe000, 0x10000];
const STRIDE: usize = 1032;
const CONFIG: [u8; 6] = [0x81, 0x82, 1, 2, 5, 6];
// ------------------------=
// FUNC: dma_barrier
// DESC: Orders coherent memory across the PCI outer shareability domain before and after device ownership changes.
// ------------------=
fn dma_barrier() {
    fence(Ordering::SeqCst);
    #[cfg(target_arch = "aarch64")]
    unsafe {
        core::arch::asm!("dmb osh", options(nostack, preserves_flags));
    }
}
// ------------------------=
// FUNC: platform
// DESC: Dispatches a controller-owned PCI operation, with isolated per-thread bus injection in tests.
// ------------------=
fn platform(op: u32, b: &mut [u8]) -> i64 {
    #[cfg(test)]
    if let Some(result) = fixture::dispatch(op, b) {
        return result;
    }
    super::exchange(op, b)
}
struct Bus;
impl Registers for Bus {
    // ------------------------=
    // FUNC: read
    // DESC: Reads an ordered PCI register via the bound EFI PCI interface.
    // ------------------=
    fn read(&mut self, bar: u8, offset: u32) -> Result<u32, Error> {
        let mut b = [0; 9];
        b[0] = bar;
        b[1..5].copy_from_slice(&offset.to_le_bytes());
        if platform(11, &mut b) != 0 {
            return Err(Error::Transport);
        }
        Ok(u32::from_le_bytes(b[5..].try_into().unwrap()))
    }
    // ------------------------=
    // FUNC: write
    // DESC: Publishes one configuration or doorbell transaction to the bound PCI function.
    // ------------------=
    fn write(&mut self, bar: u8, offset: u32, value: u32) -> Result<(), Error> {
        let mut b = [0; 9];
        b[0] = bar;
        b[1..5].copy_from_slice(&offset.to_le_bytes());
        b[5..].copy_from_slice(&value.to_le_bytes());
        if platform(12, &mut b) == 0 {
            Ok(())
        } else {
            Err(Error::Transport)
        }
    }
}
pub(super) struct Radio {
    cpu: usize,
    bus: u64,
    boot: Boot,
    config: usize,
    waiting: bool,
    cal_size: usize,
    ptb_size: usize,
    table: usize,
    sent: usize,
    cal_pending: bool,
    busy: [u128; 7],
    event: [u8; 260],
    event_len: usize,
    acl: [u8; 1032],
    acl_len: usize,
}
impl Radio {
    // ------------------------=
    // FUNC: region
    // DESC: Describes a nonoverlapping suballocation in the controller's coherent arena.
    // ------------------=
    fn region(&self, off: usize, len: usize) -> Mapping {
        assert!(off <= SIZE && len <= SIZE - off);
        Mapping {
            iova: self.bus + off as u64,
            bytes: len,
        }
    }
    // ------------------------=
    // FUNC: bytes
    // DESC: Borrows host-owned storage before submission or after the corresponding completion fence.
    // ------------------=
    fn bytes(&mut self, off: usize, n: usize) -> &mut [u8] {
        assert!(off <= SIZE && n <= SIZE - off);
        unsafe { core::slice::from_raw_parts_mut((self.cpu + off) as *mut u8, n) }
    }
    // ------------------------=
    // FUNC: index
    // DESC: Loads a ring index shared with the controller and orders subsequent descriptor reads.
    // ------------------=
    fn index(&self, at: usize) -> u16 {
        let v = unsafe { ptr::read_volatile((self.cpu + 0x100 + at) as *const u16) };
        dma_barrier();
        v
    }
    // ------------------------=
    // FUNC: publish
    // DESC: Makes descriptor writes visible before publishing their producer or consumer index.
    // ------------------=
    fn publish(&self, at: usize, value: u16) {
        dma_barrier();
        unsafe { ptr::write_volatile((self.cpu + 0x100 + at) as *mut u16, value) };
        dma_barrier();
    }
    // ------------------------=
    // FUNC: file
    // DESC: Loads the target's locally provisioned firmware or calibration component.
    // ------------------=
    fn file(&mut self, kind: u8, off: usize, cap: usize) -> Result<usize, &'static [u8]> {
        let buf = self.bytes(off - 1, cap + 1);
        buf[0] = kind;
        let n = platform(13, buf);
        if n <= 0 || n as usize > cap {
            return Err(b"Missing BCM4388 board firmware");
        }
        Ok(n as usize)
    }
    // ------------------------=
    // FUNC: start
    // DESC: Verifies provisioned files and submits the matched controller's firmware and control context.
    // ------------------=
    pub(super) fn start() -> Result<Self, &'static [u8]> {
        let mut desc = [0; 24];
        desc[..8].copy_from_slice(&(SIZE as u64).to_le_bytes());
        if platform(10, &mut desc) != 0 {
            return Err(b"BCM4388 DMA mapping unavailable");
        }
        let mut r = Self {
            cpu: u64::from_le_bytes(desc[8..16].try_into().unwrap()) as usize,
            bus: u64::from_le_bytes(desc[16..].try_into().unwrap()),
            boot: Boot::Failed,
            config: 0,
            waiting: false,
            cal_size: 0,
            ptb_size: 0,
            table: 0,
            sent: 0,
            cal_pending: false,
            busy: [0; 7],
            event: [0; 260],
            event_len: 0,
            acl: [0; 1032],
            acl_len: 0,
        };
        if r.cpu == 0
            || r.cpu.checked_add(SIZE).is_none()
            || r.cpu % 4096 != 0
            || r.bus % 512 != 0
            || r.bus > 0xfffffe00 - SIZE as u64
        {
            return Err(b"Invalid BCM4388 DMA mapping");
        }
        let fw = r.file(0, FW, SIZE - FW)?;
        r.cal_size = r.file(2, CAL, 0xf000)?;
        r.ptb_size = r.file(1, PTB, 0x50000)?;
        if platform(14, &mut [0]) != 0 {
            return Err(b"BCM4388 PCI function unavailable");
        }
        let mut io = Bus;
        let err: &[u8] = b"BCM4388 register setup failed";
        for (off, val) in [
            (0x80, 0x18002000),
            (0x70, 0x18109000),
            (0x74, 0x18011000),
            (0x78, 0x18106000),
            (0x84, 0x19000000),
        ] {
            io.write(255, off, val).map_err(|_| err)?;
        }
        let ctrl = io.read(255, 0x88).map_err(|_| err)?;
        io.write(255, 0x88, ctrl | 1 << 16).map_err(|_| err)?;
        let ctx = ipc::control_context(
            r.region(0x100, 60),
            r.region(0x200, 32),
            r.region(TX[0], 128 * 68),
            r.region(CQ[0], 512),
        )
        .map_err(|_| err)?;
        r.bytes(0, 104).copy_from_slice(&ctx);
        dma_barrier();
        r.boot = Boot::load(&mut io, r.region(FW, fw), fw)
            .map_err(|_| &b"BCM4388 firmware boot failed"[..])?;
        Ok(r)
    }
    // ------------------------=
    // FUNC: doorbell
    // DESC: Notifies the controller of newly posted credits or a new transfer.
    // ------------------=
    fn doorbell(id: usize, head: u16) -> Result<(), Error> {
        let bell = [0, 1, 2, 6, 6, 3, 4][id];
        Bus.write(0, 0x174, (u32::from(head) << 16) | (bell << 8) | 32)
    }
    // ------------------------=
    // FUNC: send
    // DESC: Allocates a free message token and posts a control, HCI command or ACL descriptor.
    // ------------------=
    fn send(&mut self, id: usize, p: &[u8]) -> Result<(), Error> {
        let free = (!self.busy[id]).trailing_zeros() as usize;
        if free == 128 {
            return Err(Error::Full);
        }
        let off = TX[id];
        let footer = match id {
            0 => 52,
            1 => 260,
            5 => 0,
            _ => return Err(Error::Ring),
        };
        let head = self.index(24 + id * 2);
        let tail = self.index(42 + id * 2);
        let token = free as u16 | if id == 0 { 0 } else { 256 };
        let pooloff = 0x30000 + free * STRIDE;
        let map = self.region(pooloff, STRIDE);
        if head >= 128 {
            return Err(Error::Ring);
        }
        let mut descriptor = [0u8; 276];
        let slot = &mut descriptor[..16 + footer];
        let next = ipc::enqueue(
            slot,
            128,
            footer,
            head,
            tail,
            token,
            p,
            if id == 5 {
                Some((map, self.bytes(pooloff, STRIDE)))
            } else {
                None
            },
        )?;
        self.bytes(off + head as usize * (16 + footer), 16 + footer)
            .copy_from_slice(slot);
        Bus.write(0, 0x150, 2)?;
        self.busy[id] |= 1 << free;
        self.publish(24 + id * 2, next);
        Self::doorbell(id, next)
    }
    // ------------------------=
    // FUNC: configure
    // DESC: Sends one control request for a firmware-defined HCI or ACL ring.
    // ------------------=
    fn configure(&mut self, k: u8) -> Result<(), Error> {
        let mut b = [0; 52];
        let q = (k & 127) as usize;
        let completion = k & 128 != 0;
        let off = if completion { CQ[q] } else { TX[q] };
        b[0] = if completion { 2 } else { 1 };
        b[4] = q as u8;
        b[6] = q as u8;
        if off != 0 {
            b[8..16].copy_from_slice(&(self.bus + off as u64).to_le_bytes());
        }
        if completion {
            b[2] = if q == 2 { 65 } else { 0 };
            b[16..18].copy_from_slice(&256u16.to_le_bytes());
            b[18..22].fill(255);
            b[30..32].copy_from_slice(&1000u16.to_le_bytes());
            b[32..36].fill(255);
        } else {
            b[2] = if q == 1 { 65 } else { 0 };
            b[24] = 128;
            b[26] = if q == 2 || q == 6 { 2 } else { 1 };
            b[28] = [0, 1, 2, 6, 6, 3, 4][q];
            if q == 2 {
                b[30] = 128;
            }
        }
        self.send(0, &b)?;
        self.waiting = true;
        Ok(())
    }
    // ------------------------=
    // FUNC: configured
    // DESC: Grants receive credits after the controller acknowledges the ring creation.
    // ------------------=
    fn configured(&mut self) -> Result<(), Error> {
        let id = CONFIG[self.config];
        if id == 6 {
            for i in 0..128 {
                let iova = self.region(0x60000 + i * STRIDE, STRIDE).iova;
                let d = self.bytes(TX[6] + i * 16, 16);
                d[0] = 1;
                d[1..3].copy_from_slice(&(STRIDE as u16).to_le_bytes());
                d[4..12].copy_from_slice(&iova.to_le_bytes());
                d[12..14].copy_from_slice(&(256 + i as u16).to_le_bytes());
            }
        }
        if id == 6 || id == 2 {
            self.publish(24 + 2 * id as usize, 15);
            Self::doorbell(id as usize, 15)?;
        }
        self.config += 1;
        self.waiting = false;
        Ok(())
    }
    // ------------------------=
    // FUNC: drain
    // DESC: Consumes bounded completion batches while applying backpressure to unread events and ACL packets.
    // ------------------=
    fn drain(&mut self, q: usize) -> Result<(), Error> {
        let count = if q == 0 { 32 } else { 256 };
        let stride = if q == 2 { 276 } else { 16 };
        for _ in 0..32 {
            let head = self.index(2 * q);
            let tail = self.index(12 + 2 * q);
            if head >= count || tail >= count {
                return Err(Error::Ring);
            }
            if head == tail {
                break;
            }
            let mut entry = [0; 276];
            entry[..stride].copy_from_slice(self.bytes(CQ[q] + tail as usize * stride, stride));
            let generation = if q == 0 { 0 } else { 1 };
            let t = u16::from_le_bytes([entry[2], entry[3]]) as usize;
            if q == 2 && (t == 2 && self.event_len != 0 || t == 6 && self.acl_len != 0) {
                break;
            }
            let mut packet = [0; 1032];
            let action = match ipc::completion(
                q as u16,
                &entry[..stride],
                generation,
                self.bytes(0x60000, 128 * STRIDE),
                STRIDE,
            )? {
                ipc::Completion::Ack { transfer, token } => {
                    let mask = 1u128 << (token & 127);
                    let id = transfer as usize;
                    if self.busy[id] & mask == 0 {
                        return Err(Error::Ring);
                    }
                    self.busy[id] &= !mask;
                    if id == 0 {
                        if !self.waiting || self.config >= CONFIG.len() {
                            return Err(Error::Ring);
                        }
                        self.configured()?;
                    }
                    None
                }
                ipc::Completion::Event(p) | ipc::Completion::Acl(p) => {
                    if p.is_empty() || p.len() > packet.len() {
                        return Err(Error::Ring);
                    }
                    packet[..p.len()].copy_from_slice(p);
                    Some(p.len())
                }
            };
            if let Some(n) = action {
                if t == 2 {
                    if n < 2 || packet[1] as usize + 2 != n || n > self.event.len() {
                        return Err(Error::Ring);
                    }
                    self.event[..n].copy_from_slice(&packet[..n]);
                    self.event_len = n;
                } else {
                    if n < 4 || u16::from_le_bytes([packet[2], packet[3]]) as usize + 4 != n {
                        return Err(Error::Ring);
                    }
                    self.acl[..n].copy_from_slice(&packet[..n]);
                    self.acl_len = n;
                }
                let old = self.index(24 + 2 * t);
                if old >= 128 {
                    return Err(Error::Ring);
                }
                let next = (old + 1) % 128;
                self.publish(24 + 2 * t, next);
                Self::doorbell(t, next)?;
            }
            self.publish(12 + 2 * q, (tail + 1) % count);
        }
        Ok(())
    }
    // ------------------------=
    // FUNC: advance
    // DESC: Boots the transport, creates the packet rings, and acknowledges every board calibration and PTB chunk.
    // ------------------=
    pub(super) fn advance(&mut self) -> Result<bool, Error> {
        let ctx = self.region(0, 104);
        if !self.boot.advance(&mut Bus, ctx, false)? {
            return Ok(false);
        }
        self.drain(0)?;
        if self.config < CONFIG.len() {
            if !self.waiting {
                self.configure(CONFIG[self.config])?;
            }
            return Ok(false);
        }
        self.drain(1)?;
        self.drain(2)?;
        if self.table >= 2 {
            return Ok(true);
        }
        let (opcode, base, len, chunk, prefix) = if self.table == 0 {
            (0xfd97u16, CAL, self.cal_size, 230, 3)
        } else {
            (0xfe0du16, PTB, self.ptb_size, 207, 2)
        };
        if self.cal_pending {
            if self.event_len == 0 {
                return Ok(false);
            }
            let e = &self.event[..self.event_len];
            self.event_len = 0;
            if e.first() != Some(&14) {
                return Ok(false);
            }
            if e.len() < 6 || u16::from_le_bytes([e[3], e[4]]) != opcode || e[5] != 0 {
                return Err(Error::ControllerState);
            }
            self.cal_pending = false;
            self.sent = (self.sent + chunk).min(len);
            if self.sent == len {
                self.table += 1;
                self.sent = 0;
            }
            return Ok(false);
        }
        let n = chunk.min(len - self.sent);
        let left = (len - self.sent - n).div_ceil(chunk) as u16;
        let mut cmd = [0; 236];
        cmd[..2].copy_from_slice(&opcode.to_le_bytes());
        cmd[2] = (chunk + prefix) as u8;
        if prefix == 3 {
            cmd[3] = 3;
        }
        cmd[3 + prefix - 2..3 + prefix].copy_from_slice(&left.to_le_bytes());
        let off = self.sent;
        cmd[3 + prefix..3 + prefix + n].copy_from_slice(self.bytes(base + off, n));
        self.send(1, &cmd[..3 + prefix + chunk])?;
        self.cal_pending = true;
        Ok(false)
    }
    // ------------------------=
    // FUNC: exchange
    // DESC: Exposes controller HCI and ACL packets to the shared Bluetooth management stack.
    // ------------------=
    pub(super) fn exchange(&mut self, op: u32, b: &mut [u8]) -> i64 {
        if self.table < 2 {
            return -1;
        }
        if op == 0 {
            return 0;
        }
        if self.drain(1).and_then(|_| self.drain(2)).is_err() {
            return -1;
        }
        match op {
            1 | 3 => {
                if self.send(if op == 1 { 1 } else { 5 }, b).is_ok() {
                    if op == 1 {
                        0
                    } else {
                        b.len() as i64
                    }
                } else {
                    -1
                }
            }
            2 | 4 => {
                let (p, n) = if op == 2 {
                    (&self.event[..], &mut self.event_len)
                } else {
                    (&self.acl[..], &mut self.acl_len)
                };
                if *n > b.len() {
                    return -1;
                }
                b[..*n].copy_from_slice(&p[..*n]);
                core::mem::take(n) as i64
            }
            _ => -1,
        }
    }
}
#[cfg(test)]
mod fixture {
    use super::*;
    #[repr(align(4096))]
    struct Page([u8; 4096]);
    struct Device {
        arena: Vec<Page>,
        boot: u32,
        runtime: u32,
    }
    std::thread_local! {static DEV:std::cell::RefCell<Option<Device>>=const{std::cell::RefCell::new(None)};}
    // ------------------------=
    // FUNC: dispatch
    // DESC: Provides a test PCI function that independently maps, boots, and acknowledges doorbells.
    // ------------------=
    pub(super) fn dispatch(op: u32, b: &mut [u8]) -> Option<i64> {
        DEV.with(|d| {
            let mut d = d.borrow_mut();
            let d = d.as_mut()?;
            let addr = d.arena[0].0.as_mut_ptr() as usize;
            Some(match op {
                10 => {
                    b[8..16].copy_from_slice(&(addr as u64).to_le_bytes());
                    b[16..].copy_from_slice(&0x100000u64.to_le_bytes());
                    0
                }
                13 => {
                    let size = match b[0] {
                        0 => 400,
                        1 => 221,
                        _ => 240,
                    };
                    b[1..=size].fill(0x53);
                    size as i64
                }
                14 => 0,
                11 | 12 => {
                    let bar = b[0];
                    let off = u32::from_le_bytes(b[1..5].try_into().unwrap());
                    let val = u32::from_le_bytes(b[5..9].try_into().unwrap());
                    if op == 11 {
                        let value = match (bar, off) {
                            (2, 0x400454) => d.boot,
                            (2, 0x40045c) => d.runtime,
                            _ => 0,
                        };
                        b[5..].copy_from_slice(&value.to_le_bytes());
                    } else if (bar, off) == (0, 0x140) {
                        d.boot = 2;
                    } else if (bar, off) == (0, 0x144) {
                        d.runtime = val;
                    }
                    0
                }
                _ => -1,
            })
        })
    }
    // ------------------------=
    // FUNC: inject
    // DESC: Posts a device completion into the DMA arena and advances the controller-owned producer index.
    // ------------------=
    fn inject(r: &mut Radio, q: usize, id: u8, token: u16, data: &[u8]) {
        let head = r.index(2 * q);
        let stride = if q == 2 { 276 } else { 16 };
        let e = r.bytes(CQ[q] + head as usize * stride, stride);
        e.fill(0);
        e[2] = id;
        e[4..6].copy_from_slice(&token.to_le_bytes());
        e[6..10].copy_from_slice(&(data.len() as u32).to_le_bytes());
        e[16..16 + data.len()].copy_from_slice(data);
        r.publish(2 * q, (head + 1) % if q == 0 { 32 } else { 256 });
    }
    // ------------------------=
    // FUNC: runtime_packets
    // DESC: Runs PCIe firmware, six ring acknowledgments, multi-chunk calibration and interleaved HCI and ACL traffic.
    // ------------------=
    #[test]
    fn runtime_packets() {
        DEV.with(|d| {
            *d.borrow_mut() = Some(Device {
                arena: (0..SIZE / 4096).map(|_| Page([0; 4096])).collect(),
                boot: 0,
                runtime: 0,
            })
        });
        let mut r = Radio::start().unwrap();
        for _ in 0..3 {
            assert!(!r.advance().unwrap());
        }
        for (n, expected) in [0x81, 0x82, 1, 2, 5, 6].into_iter().enumerate() {
            assert!(r.waiting);
            let start = 0x1000 + n * 68;
            let tr = r.bytes(start, 68);
            assert_eq!(tr[16], if expected >= 128 { 2 } else { 1 });
            assert_eq!(tr[20], expected & 127);
            let token = u16::from_le_bytes([tr[12], tr[13]]);
            inject(&mut r, 0, 0, token, &[]);
            r.publish(42, (n + 1) as u16);
            assert!(!r.advance().unwrap());
        }
        for (n, opcode) in [0xfd97u16, 0xfd97, 0xfe0d, 0xfe0d].into_iter().enumerate() {
            let tr = r.bytes(0x5000 + n * 276, 276);
            assert_eq!(u16::from_le_bytes([tr[16], tr[17]]), opcode);
            let token = u16::from_le_bytes([tr[12], tr[13]]);
            let [lo, hi] = opcode.to_le_bytes();
            inject(&mut r, 1, 1, token, &[]);
            inject(&mut r, 2, 2, 0, &[14, 4, 1, lo, hi, 0]);
            r.publish(44, (n + 1) as u16);
            assert!(!r.advance().unwrap());
            assert_eq!(r.advance().unwrap(), n == 3);
        }
        assert_eq!(r.exchange(1, &mut [3, 12, 0]), 0);
        assert_eq!(r.exchange(3, &mut [1, 0, 1, 0, 99]), 5);
        assert_eq!(r.bytes(0x30000, 5), &[1, 0, 1, 0, 99]);
        inject(&mut r, 2, 2, 0, &[14, 4, 1, 3, 12, 0]);
        inject(&mut r, 2, 6, 0, &[23, 0, 1, 0, 7]);
        let mut output = [0; 32];
        assert_eq!(r.exchange(4, &mut output), 5);
        assert_eq!(&output[..5], &[23, 0, 1, 0, 7]);
        assert_eq!(r.exchange(2, &mut output), 6);
        assert_eq!(&output[..6], &[14, 4, 1, 3, 12, 0]);
    }
}
