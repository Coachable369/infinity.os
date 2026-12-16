//! Bounded installation transfers independent of executable and FAT file sizes.
use super::BlockDevice;
pub struct Image {
    pub bytes: &'static [u8],
    pub length: usize,
    pub crc: u32,
    pub slot: u32,
    pub sha256: [u8; 32],
}
// Retain the expected digest and address of at most nine evenly spaced
// sectors, including the first sector and the padded tail.
#[derive(Debug)]
pub struct DiskSamples {
    sectors: [(u64, [u8; 32]); 9],
    count: usize,
}
impl DiskSamples {
    // ------------------------=
    // FUNC: verify
    // DESC: Checks flushed sectors against receipts captured during the authenticated copy.
    // ------------------=
    pub fn verify<D: BlockDevice>(&self, device: &mut D) -> Result<(), ()> {
        use sha2::{Digest, Sha256};
        let mut sector = [0u8; 512];
        for (lba, digest) in &self.sectors[..self.count] {
            if !device.read_blocks(*lba, &mut sector) || Sha256::digest(sector).as_slice() != digest {
                return Err(());
            }
        }
        Ok(())
    }
}
pub struct TransferProgress {
    total:usize,start:u8,end:u8,last:u8,
}
impl TransferProgress {
    // ------------------------=
    // FUNC: new
    // DESC: Tracks the last published percentage independently of the payload's transfer batch size.
    // ------------------=
    pub fn new(bytes:usize,start:u8,end:u8)->Self {
        Self{total:bytes.div_ceil(512).max(1),start,end:end.max(start),last:start}
    }
    // ------------------------=
    // FUNC: advance
    // DESC: Reports a newly crossed percentage from actual completed sectors without duplicating or regressing progress.
    // ------------------=
    pub fn advance(&mut self,completed:usize)->Option<(u8,usize)> {
        let completed=completed.min(self.total);
        let percent=self.start+(completed*usize::from(self.end-self.start)/self.total)as u8;
        if percent<=self.last{return None;}
        self.last=percent;Some((percent,completed))
    }
}
// Installer workspace lives outside the kernel stack. The lease also prevents
// overlapping transfers from sharing firmware I/O memory.
#[repr(align(4096))]
struct TransferBuffer([u8; 1024 * 1024]);
static mut TRANSFER_BUFFER: TransferBuffer = TransferBuffer([0; 1024 * 1024]);
static TRANSFERRING: core::sync::atomic::AtomicBool = core::sync::atomic::AtomicBool::new(false);
struct TransferLease;
impl Drop for TransferLease {
    // ------------------------=
    // FUNC: drop
    // DESC: Releases the installer workspace after success or any early I/O failure.
    // ------------------=
    fn drop(&mut self) {
        TRANSFERRING.store(false, core::sync::atomic::Ordering::Release);
    }
}
static mut BRIDGE: u64 = 0;
// ------------------------=
// FUNC: initialize
// DESC: Retains the bootloader's target-specific bounded payload read capability.
// ------------------=
pub fn initialize(address: u64) {
    unsafe {
        BRIDGE = address;
    }
}
impl Image {
    // ------------------------=
    // FUNC: embedded
    // DESC: Preserves the legacy in-executable payload for non-streaming builds.
    // ------------------=
    pub const fn embedded(bytes: &'static [u8]) -> Self {
        Self {
            bytes,
            length: bytes.len(),
            crc: 0,
            slot: 0,
            sha256: [0; 32],
        }
    }
    // ------------------------=
    // FUNC: len
    // DESC: Returns the complete logical payload size, not its shard size.
    // ------------------=
    pub const fn len(&self) -> usize {
        self.length
    }
    // ------------------------=
    // FUNC: checksum
    // DESC: Returns the manifest CRC used by the existing boot generation contract.
    // ------------------=
    pub fn checksum(&self) -> u32 {
        if self.bytes.is_empty() {
            return self.crc;
        }
        let mut crc = !0u32;
        for byte in self.bytes {
            crc ^= *byte as u32;
            for _ in 0..8 {
                crc = (crc >> 1) ^ (0xedb88320 & 0u32.wrapping_sub(crc & 1));
            }
        }
        !crc
    }
    // ------------------------=
    // FUNC: read
    // DESC: Reads one bounded logical range without allocating payload-sized memory.
    // ------------------=
    fn read(&self, offset: usize, output: &mut [u8]) -> Result<(), ()> {
        if offset.checked_add(output.len()).ok_or(())? > self.length {
            return Err(());
        }
        if !self.bytes.is_empty() {
            output.copy_from_slice(&self.bytes[offset..offset + output.len()]);
            return Ok(());
        }
        #[cfg(any(target_arch = "aarch64", target_arch = "x86_64"))]
        unsafe {
            if BRIDGE == 0 {
                return Err(());
            }
            let read: extern "efiapi" fn(u32, u64, usize, *mut u8) -> u64 =
                core::mem::transmute(BRIDGE as usize);
            if read(self.slot, offset as u64, output.len(), output.as_mut_ptr()) == 0 {
                return Ok(());
            }
        }
        Err(())
    }
    // ------------------------=
    // FUNC: transfer
    // DESC: Streams or verifies sectors and checks the full source SHA before activation can proceed.
    // ------------------=
    pub fn transfer<D: BlockDevice, F: FnMut(usize)>(
        &self,
        device: &mut D,
        lba: u64,
        verify: bool,
        mut progress: F,
    ) -> Result<DiskSamples, ()> {
        use sha2::{Digest, Sha256};
        let blocks = (self.length as u64).checked_add(511).ok_or(())? / 512;
        if lba.checked_add(blocks).ok_or(())? > device.block_count() {
            return Err(());
        }
        use core::sync::atomic::Ordering;
        TRANSFERRING.compare_exchange(false, true, Ordering::Acquire, Ordering::Relaxed)
            .map_err(|_| ())?;
        let _lease = TransferLease;
        let buffer = unsafe { &mut (*(&raw mut TRANSFER_BUFFER)).0 };
        let mut hash = Sha256::new();
        let mut samples = DiskSamples { sectors: [(0, [0; 32]); 9], count: 0 };
        let sample_count = blocks.min(samples.sectors.len() as u64) as usize;
        let mut offset = 0usize;
        while offset < self.length {
            let count = (self.length - offset).min(buffer.len());
            let padded = count.div_ceil(512) * 512;
            if !verify {
                self.read(offset, &mut buffer[..count])?;
                buffer[count..padded].fill(0);
            }
            let target = lba + offset as u64 / 512;
            if !verify {
                while samples.count < sample_count {
                    let sector = (blocks - 1) * samples.count as u64 / sample_count.saturating_sub(1).max(1) as u64;
                    let relative = sector as usize * 512 - offset;
                    if relative >= padded { break; }
                    samples.sectors[samples.count] = (lba + sector, Sha256::digest(&buffer[relative..relative + 512]).into());
                    samples.count += 1;
                }
            }
            if verify {
                if !device.read_blocks(target, &mut buffer[..padded])
                    || buffer[count..padded].iter().any(|&byte| byte != 0)
                {
                    return Err(());
                }
                if !self.bytes.is_empty() && self.bytes[offset..offset + count] != buffer[..count] {
                    return Err(());
                }
            } else if !device.write_blocks(target, &buffer[..padded]) {
                return Err(());
            }
            if self.bytes.is_empty() {
                hash.update(&buffer[..count]);
            }
            offset += count;
            progress(offset.div_ceil(512));
        }
        if self.bytes.is_empty() && hash.finalize().as_slice() != self.sha256 {
            return Err(());
        }
        Ok(samples)
    }
}
