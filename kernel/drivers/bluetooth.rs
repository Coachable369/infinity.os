//! Bluetooth host management. All HCI requests and state changes are owned by the desktop event loop.
use core::sync::atomic::{AtomicUsize, Ordering};
#[path = "bluetooth/bcm4388.rs"]
mod bcm4388;
#[path = "bluetooth/h4.rs"]
mod h4;
#[path = "bluetooth/security.rs"]
mod security;
const READ_ADDRESS: u16 = 0x1009;

const FEATURES: u16 = 0x1003;
const LE_CONNECT: u16 = 0x200d;
const LE_MASK: u16 = 0x2001;
const LE_SCAN_PARAMS: u16 = 0x200b;
const LE_SCAN_ENABLE: u16 = 0x200c;
const RESET: u16 = 0x0c03;
const EVENTS: u16 = 0x0c01;
const SSP: u16 = 0x0c56;
const READ_KEYS: u16 = 0x0c0d;
const WRITE_KEY: u16 = 0x0c11;
const DELETE_KEY: u16 = 0x0c12;
const INQUIRY: u16 = 0x0401;
const CONNECT: u16 = 0x0405;
const DISCONNECT: u16 = 0x0406;
const AUTH: u16 = 0x0411;
const ENCRYPT: u16 = 0x0413;
const NO_HANDLE: u16 = 0xffff;
type Address = [u8; 6];

#[derive(Clone, Copy)]
struct Peer {
    addr: Address,
    le_type: Option<u8>,
    connectable: bool,
    battery: Option<u8>,
    model_pending: bool,
    model: [u8; 20],
    show_model: bool,
    battery_pending: bool,
    battery_until: u64,
    name: [u8; 32],
    key: Option<[u8; 16]>,
    handle: u16,
    encrypted: bool,
}
impl Peer {
    const EMPTY: Self = Self {
        addr: [0; 6],
        le_type: None,
        connectable: false,
        battery: None,
        model_pending: false,
        model: [0; 20],
        show_model: false,
        battery_pending: false,
        battery_until: 0,
        name: [0; 32],
        key: None,
        handle: NO_HANDLE,
        encrypted: false,
    };
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Stage {
    Offline,
    RadioBoot,
    Starting,
    Ready,
    Scan,
    LeScan,
    StoppingScan,
    Pair,
    Connect,
    Disconnect,
    Forget,
    Failed,
    Resetting,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Action {
    Scan,
    Next,
    Pair,
    Connect,
    Disconnect,
    Forget,
    Confirm,
    Cancel,
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum Prompt {
    None,
    Number(u32),
    Forget,
}
#[derive(Clone, Copy)]
struct Command {
    data: [u8; 32],
    len: usize,
}
impl Command {
    const EMPTY: Self = Self {
        data: [0; 32],
        len: 0,
    };
}
pub(crate) struct Host {
    radio: Option<bcm4388::Radio>,
    pairing: Option<infinity_bluetooth::Pairing>,
    local: Address,
    bonds_ready: bool,
    acl_limit: usize,
    smp_tx: [u8; 69],
    tx_pos: usize,
    tx_end: usize,
    tx_credit: bool,
    smp_buf: [u8; 65],
    smp_len: usize,
    smp_target: usize,
    serial: h4::Serial,
    dedicated_uart: bool,
    peers: [Peer; 16],
    count: usize,
    selected: usize,
    stage: Stage,
    prompt: Prompt,
    accepted: bool,
    pending_key: Option<[u8; 16]>,
    authenticated: bool,
    commands: [Command; 8],
    queued: usize,
    supports_le: bool,
    classic: bool,
    credits: u8,
    waiting: u16,
    command_until: u64,
    until: u64,
    next_poll: u64,
    status: &'static [u8],
}
impl Host {
    // ------------------------=
    // FUNC: exchange
    // DESC: Routes HCI through the selected kernel controller transport.
    // ------------------=
    fn exchange(&mut self, op: u32, buf: &mut [u8]) -> i64 {
        #[cfg(all(target_arch = "x86_64", target_os = "none"))]
        if self.dedicated_uart {
            return self.serial.exchange(op, buf);
        }
        if let Some(radio)=self.radio.as_mut(){return radio.exchange(op,buf);}
        exchange(op, buf)
    }
    // ------------------------=
    // FUNC: new
    // DESC: Starts with empty controller state and no trusted peers.
    // ------------------=
    pub(crate) const fn new() -> Self {
        Self {
            radio: None,
            pairing: None,
            local: [0; 6],
            bonds_ready: false,
            acl_limit: 0,
            smp_tx: [0; 69],
            tx_pos: 0,
            tx_end: 0,
            tx_credit: true,
            smp_buf: [0; 65],
            smp_len: 0,
            smp_target: 0,
            serial: h4::Serial::new(),
            dedicated_uart: false,
            peers: [Peer::EMPTY; 16],
            count: 0,
            selected: 0,
            stage: Stage::Offline,
            prompt: Prompt::None,
            accepted: false,
            pending_key: None,
            authenticated: false,
            commands: [Command::EMPTY; 8],
            queued: 0,
            supports_le: false,
            classic: true,
            credits: 1,
            waiting: 0,
            command_until: 0,
            until: 0,
            next_poll: 0,
            status: b"Scan to find an adapter",
        }
    }
    // ------------------------=
    // FUNC: command
    // DESC: Enqueues a bounded HCI command without issuing overlapping USB requests.
    // ------------------=
    fn command(&mut self, op: u16, args: &[u8]) {
        if self.queued == self.commands.len() || args.len() > 29 {
            self.fail(b"Controller command overflow");
            return;
        }
        let mut cmd = Command::EMPTY;
        cmd.data[..2].copy_from_slice(&op.to_le_bytes());
        cmd.data[2] = args.len() as u8;
        cmd.data[3..3 + args.len()].copy_from_slice(args);
        cmd.len = 3 + args.len();
        self.commands[self.queued] = cmd;
        self.queued += 1;
    }
    // ------------------------=
    // FUNC: fail
    // DESC: Requires a fresh probe and HCI reset before reusing uncertain controller state.
    // ------------------=
    fn fail(&mut self, message: &'static [u8]) {
        let reset = matches!(
            self.stage,
            Stage::Pair | Stage::Connect | Stage::Forget | Stage::Disconnect
        );
        let use_uart = self.dedicated_uart;
        let radio=self.radio.take();
        *self = Self::new();
        self.radio=radio;
        self.dedicated_uart = use_uart;
        self.stage = Stage::Failed;
        self.status = message;
        if reset {
            self.stage = Stage::Resetting;
            self.command(RESET, &[]);
        }
    }
    // ------------------------=
    // FUNC: ready
    // DESC: Completes the active operation and discards ephemeral pairing data.
    // ------------------=
    fn ready(&mut self, message: &'static [u8]) {
        self.tx_pos = 0;
        self.tx_end = 0;
        self.tx_credit = true;
        self.pairing = None;
        self.smp_len = 0;
        self.smp_target = 0;
        self.stage = Stage::Ready;
        self.prompt = Prompt::None;
        self.pending_key = None;
        self.accepted = false;
        self.authenticated = false;
        self.until = 0;
        self.status = message;
    }
    // ------------------------=
    // FUNC: peer
    // DESC: Preserves stable slots while deduplicating discovery and controller bond records.
    // ------------------=
    fn peer(&mut self, addr: Address) -> Option<usize> {
        self.radio_peer(addr, None)
    }
    // ------------------------=
    // FUNC: radio_peer
    // DESC: Keeps Classic, LE public and LE random identities in distinct slots.
    // ------------------=
    fn radio_peer(&mut self, addr: Address, le_type: Option<u8>) -> Option<usize> {
        if let Some(i) = self.peers[..self.count]
            .iter()
            .position(|p| p.addr == addr && p.le_type == le_type)
        {
            return Some(i);
        }
        if self.count == self.peers.len() {
            return None;
        }
        let i = self.count;
        self.count += 1;
        self.peers[i] = Peer {
            addr,
            le_type,
            ..Peer::EMPTY
        };
        Some(i)
    }
    // ------------------------=
    // FUNC: action
    // DESC: Starts only legal user operations and binds confirmations to the selected device.
    // ------------------=
    fn action(&mut self, a: Action, now: u64) {
        let p = self.peers[self.selected];
        if let Prompt::Number(_) = self.prompt {
            if matches!(a, Action::Confirm | Action::Cancel) {
                self.accepted = a == Action::Confirm;
                self.prompt = Prompt::None;
                if self.pairing.is_some() {
                    let result = if self.accepted {
                        self.pairing.as_mut().and_then(|s| s.approve())
                    } else {
                        None
                    };
                    self.smp_output(result);
                    return;
                }
                self.command(if self.accepted { 0x042c } else { 0x042d }, &p.addr);
                self.status = if self.accepted {
                    b"Waiting for remote confirmation"
                } else {
                    b"Pairing declined"
                };
            }
            return;
        }
        if self.prompt == Prompt::Forget {
            if a == Action::Confirm {
                if p.le_type.is_some() {
                    self.peers[self.selected].key = None;
                    if self.bonds(true) {
                        self.ready(b"Device forgotten");
                    } else {
                        self.fail(b"Could not confirm bond removal");
                    }
                    return;
                }
                let mut param = [0; 7];
                param[..6].copy_from_slice(&p.addr);
                self.stage = Stage::Forget;
                self.prompt = Prompt::None;
                self.until = now + 5000;
                self.command(DELETE_KEY, &param);
            }
            if a == Action::Cancel {
                self.ready(b"Forget cancelled");
            }
            return;
        }
        if self.stage != Stage::Ready {
            return;
        }
        if a == Action::Scan {
            let mut keep = 0;
            for i in 0..self.count {
                if self.peers[i].key.is_some() || self.peers[i].handle != NO_HANDLE {
                    self.peers[keep] = self.peers[i];
                    keep += 1;
                }
            }
            self.peers[keep..].fill(Peer::EMPTY);
            self.count = keep;
            self.selected = 0;
            if !self.classic {
                self.begin_le_scan(now);
                return;
            }
            self.stage = Stage::Scan;
            self.until = now + 15000;
            self.status = b"Discovering nearby devices";
            self.command(INQUIRY, &[0x33, 0x8b, 0x9e, 6, 12]);
            return;
        }
        if self.count == 0 {
            self.status = b"No devices found";
            return;
        }
        match a {
            Action::Next => self.selected = (self.selected + 1) % self.count,
            Action::Pair | Action::Connect => {
                if let Some(kind) = p.le_type {
                    if a == Action::Pair
                        && (p.key.is_some()
                            || !self.bonds_ready
                            || kind == 1 && p.addr[5] >> 6 != 3)
                    {
                        self.status = if p.key.is_some() {
                            b"Device already paired"
                        } else if !self.bonds_ready {
                            b"Bond storage unavailable"
                        } else {
                            b"Private peer identity unsupported"
                        };
                        return;
                    }
                    if p.handle != NO_HANDLE {
                        if a == Action::Pair {
                            self.stage = Stage::Pair;
                            self.until = now + 60000;
                            self.begin_pairing();
                            return;
                        }
                        self.status = b"Already connected";
                        return;
                    }
                    if !p.connectable {
                        self.status = b"Broadcast-only device";
                        return;
                    }
                    let mut params = [0u8; 25];
                    params[..6].copy_from_slice(&[0x20, 0, 0x10, 0, 0, kind]);
                    params[6..12].copy_from_slice(&p.addr);
                    params[13..21].copy_from_slice(&[24, 0, 40, 0, 0, 0, 200, 0]);
                    self.stage = if a == Action::Pair {
                        Stage::Pair
                    } else {
                        Stage::Connect
                    };
                    self.until = now + 15000;
                    self.status = b"Connecting to LE device";
                    self.command(LE_CONNECT, &params);
                    return;
                }
                if (a == Action::Pair) != p.key.is_none() {
                    self.status = b"Choose Pair for a new device";
                    return;
                }
                if p.handle != NO_HANDLE {
                    self.status = b"Already connected";
                    return;
                }
                self.stage = if a == Action::Pair {
                    Stage::Pair
                } else {
                    Stage::Connect
                };
                self.status = b"Connecting to selected device";
                self.until = now + 60000;
                let mut param = [0u8; 13];
                param[..6].copy_from_slice(&p.addr);
                param[6..9].copy_from_slice(&[0x18, 0xcc, 1]);
                param[12] = 1;
                self.command(CONNECT, &param);
            }
            Action::Disconnect if p.handle != NO_HANDLE => {
                self.stage = Stage::Disconnect;
                self.until = now + 5000;
                let [lo, hi] = p.handle.to_le_bytes();
                self.command(DISCONNECT, &[lo, hi, 0x13]);
                self.status = b"Disconnecting";
            }
            Action::Forget if p.key.is_some() && p.handle == NO_HANDLE => {
                self.prompt = Prompt::Forget;
                self.status = b"Confirm removal of this bond";
            }
            Action::Forget if p.handle != NO_HANDLE => {
                self.status = b"Disconnect before forgetting"
            }
            _ => {}
        }
    }
    // ------------------------=
    // FUNC: begin_le_scan
    // DESC: Starts a bounded active scan to obtain advertising and scan-response names.
    // ------------------=
    fn begin_le_scan(&mut self, now: u64) {
        self.stage = Stage::LeScan;
        self.until = now + 10000;
        self.status = b"Scanning Bluetooth LE";
        self.command(LE_SCAN_PARAMS, &[1, 0x20, 0, 0x10, 0, 0, 0]);
    }
    // ------------------------=
    // FUNC: reports
    // DESC: Consumes variable-length legacy advertising reports including the trailing RSSI octet.
    // ------------------=
    fn reports(&mut self, data: &[u8]) {
        let Some((&count, mut records)) = data.split_first() else {
            return;
        };
        for _ in 0..count {
            if records.len() < 10 {
                return;
            }
            let end = 9 + records[8] as usize;
            if end >= records.len() {
                return;
            }
            let rec = &records[..end];
            records = &records[end + 1..];
            if rec[0] > 4 || rec[1] > 1 {
                continue;
            }
            if let Some(i) = self.radio_peer(rec[2..8].try_into().unwrap(), Some(rec[1])) {
                if rec[0] != 4 {
                    self.peers[i].connectable = matches!(rec[0], 0 | 1);
                }
                let mut fields = &rec[9..];
                while let Some((&n, tail)) = fields.split_first() {
                    let n = n as usize;
                    if n == 0 || n > tail.len() {
                        break;
                    }
                    if tail[0] == 9 || tail[0] == 8 && self.peers[i].name[0] == 0 {
                        let name = &mut self.peers[i].name;
                        name.fill(0);
                        for (dst, &b) in name.iter_mut().zip(&tail[1..n]) {
                            *dst = if b.is_ascii_graphic() || b == 32 {
                                b
                            } else {
                                b'?'
                            };
                        }
                    }
                    fields = &tail[n..];
                }
            }
        }
    }
    // ------------------------=
    // FUNC: store_key
    // DESC: Persists an authenticated link key only after successful user comparison and authentication.
    // ------------------=
    fn store_key(&mut self) {
        if self.stage != Stage::Pair || !self.authenticated || !self.accepted {
            return;
        }
        if let Some(key) = self.pending_key {
            let mut args = [0; 23];
            args[0] = 1;
            args[1..7].copy_from_slice(&self.peers[self.selected].addr);
            args[7..].copy_from_slice(&key);
            self.command(WRITE_KEY, &args);
            self.authenticated = false;
        }
    }
    // ------------------------=
    // FUNC: complete
    // DESC: Advances initialization and bond operations using controller-confirmed results.
    // ------------------=
    fn complete(&mut self, op: u16, r: &[u8], now: u64) {
        if r.first() != Some(&0) && op != 0x0c45 && !(op == READ_KEYS && r.first() == Some(&1)) {
            self.fail(b"Controller rejected operation");
            return;
        }
        if self.stage == Stage::Resetting && op == RESET {
            self.stage = Stage::Failed;
            return;
        }
        match op {
            RESET => self.command(READ_ADDRESS, &[]),
            READ_ADDRESS if r.len() == 7 => {
                self.local.copy_from_slice(&r[1..]);
                self.bonds_ready = self.bonds(false);
                self.command(FEATURES, &[]);
            }
            READ_ADDRESS => self.fail(b"Invalid controller address"),
            FEATURES if r.len() == 9 => {
                self.supports_le = r[5] & 0x40 != 0;
                self.classic = r[5] & 0x20 == 0;
                let mut mask = 0u64;
                for event in [
                    1, 2, 3, 5, 6, 8, 0x0e, 0x0f, 0x15, 0x16, 0x17, 0x18, 0x22, 0x2f, 0x31, 0x33,
                    0x36, 0x13,
                ] {
                    mask |= 1u64 << (event - 1);
                }
                if self.supports_le {
                    mask |= 1 << 61;
                }
                self.command(EVENTS, &mask.to_le_bytes());
            }
            FEATURES => self.fail(b"Invalid controller features"),
            EVENTS if self.supports_le => self.command(LE_MASK, &3u64.to_le_bytes()),
            LE_MASK => self.command(0x2002, &[]),
            0x2002 if r.len() == 4 && r[3] == 0 => self.command(0x1005, &[]),
            0x2002 | 0x1005 if r.len() >= 4 => {
                self.acl_limit = usize::from(u16::from_le_bytes([r[1], r[2]])).min(69);
                if self.classic {
                    self.command(SSP, &[1]);
                } else {
                    self.ready(b"Bluetooth LE ready");
                    self.action(Action::Scan, now);
                }
            }
            0x2002 | 0x1005 => self.fail(b"Invalid controller buffers"),
            EVENTS => self.command(SSP, &[1]),
            LE_SCAN_PARAMS => self.command(LE_SCAN_ENABLE, &[1, 1]),
            LE_SCAN_ENABLE if self.stage == Stage::LeScan => self.until = now + 6000,
            LE_SCAN_ENABLE if self.stage == Stage::StoppingScan => self.ready(if self.count > 0 {
                b"Select a device below"
            } else {
                b"No devices found"
            }),
            SSP => self.command(0x0c45, &[2]),
            0x0c45 => self.command(READ_KEYS, &[0, 0, 0, 0, 0, 0, 1]),
            READ_KEYS => {
                self.ready(b"Bluetooth ready");
                self.action(Action::Scan, now);
            }
            WRITE_KEY if self.stage == Stage::Pair && r.get(1) == Some(&1) => {
                self.peers[self.selected].key = self.pending_key.take();
                let [lo, hi] = self.peers[self.selected].handle.to_le_bytes();
                self.command(ENCRYPT, &[lo, hi, 1]);
                self.status = b"Securing paired connection";
            }
            DELETE_KEY if self.stage == Stage::Forget && r.len() >= 3 => {
                self.peers[self.selected].key = None;
                self.ready(b"Device forgotten");
            }
            WRITE_KEY | DELETE_KEY => self.fail(b"Could not update controller bond"),
            _ => {}
        }
    }
    // ------------------------=
    // FUNC: event
    // DESC: Validates HCI event framing and matches asynchronous results to their address or connection handle.
    // ------------------=
    fn event(&mut self, packet: &[u8], now: u64) {
        if packet.len() < 2 || packet[1] as usize + 2 != packet.len() {
            return;
        }
        let e = packet[0];
        let d = &packet[2..];
        let p = self.peers[self.selected];
        let target = matches!(self.stage, Stage::Pair | Stage::Connect);
        match e {
            0x13 if !d.is_empty() && d.len() == 1 + 4 * d[0] as usize => {
                for entry in d[1..].chunks_exact(4) {
                    if u16::from_le_bytes([entry[0], entry[1]]) == p.handle && entry[2..] != [0, 0]
                    {
                        self.tx_credit = true;
                    }
                }
            }
            0x0e if d.len() >= 3 => {
                self.credits = d[0];
                let op = u16::from_le_bytes([d[1], d[2]]);
                if op != 0 && op == self.waiting {
                    self.waiting = 0;
                    self.complete(op, &d[3..], now);
                }
            }
            0x0f if d.len() == 4 => {
                self.credits = d[1];
                let op = u16::from_le_bytes([d[2], d[3]]);
                if op != 0 && op == self.waiting {
                    self.waiting = 0;
                    if d[0] != 0 {
                        self.fail(b"Bluetooth operation failed");
                    }
                }
            }
            0x15 if self.stage == Stage::Starting
                && !d.is_empty()
                && d.len() == 1 + d[0] as usize * 22 =>
            {
                for item in d[1..].chunks_exact(22) {
                    if let Some(i) = self.peer(item[..6].try_into().unwrap()) {
                        self.peers[i].key = Some(item[6..].try_into().unwrap());
                    }
                }
            }
            2 | 0x22 | 0x2f if self.stage == Stage::Scan && !d.is_empty() => {
                let count = d[0] as usize;
                let stride = if e == 0x2f { 254 } else { 14 };
                if count == 0 || d.len() != 1 + count * stride {
                    return;
                }
                for entry in d[1..].chunks_exact(stride) {
                    let addr = &entry[..6];
                    if let Some(i) = self.peer(addr.try_into().unwrap()) {
                        if e == 0x2f && count == 1 && d.len() >= 15 {
                            let mut fields = &d[15..];
                            while !fields.is_empty() {
                                let n = fields[0] as usize;
                                if n == 0 || n >= fields.len() {
                                    break;
                                }
                                if matches!(fields[1], 8 | 9) {
                                    let name = &fields[2..1 + n];
                                    self.peers[i].name.fill(0);
                                    for (dst, src) in self.peers[i].name.iter_mut().zip(name) {
                                        *dst = if src.is_ascii_graphic() || *src == 32 {
                                            *src
                                        } else {
                                            b'?'
                                        };
                                    }
                                    break;
                                }
                                fields = &fields[1 + n..];
                            }
                        }
                    }
                }
            }
            0x3e if d.len() == 19 && d[0] == 1 => {
                if target && p.le_type.is_some() && d[1] != 0 {
                    self.ready(b"LE connection failed");
                    return;
                }
                if d[1] != 0 {
                    return;
                }
                let handle = u16::from_le_bytes([d[2], d[3]]);
                if target && d[4] == 0 && Some(d[5]) == p.le_type && d[6..12] == p.addr {
                    self.peers[self.selected].handle = handle;
                    if self.stage == Stage::Pair {
                        self.until = now + 60000;
                        self.status = b"Negotiating secure pairing";
                        self.begin_pairing();
                    } else if let Some(key) = p.key {
                        self.encrypt_le(key);
                    } else {
                        self.ready(b"LE connected (unpaired)");
                        self.read_battery(handle, now);
                    }
                } else {
                    self.command(DISCONNECT, &[d[2], d[3], 0x13]);
                }
            }
            0x3e if self.stage == Stage::LeScan && d.first() == Some(&2) => self.reports(&d[1..]),
            1 if self.stage == Stage::Scan && d == [0] && self.supports_le => {
                self.begin_le_scan(now)
            }
            1 if self.stage == Stage::Scan && d == [0] => self.ready(if self.count == 0 {
                b"No devices found"
            } else {
                b"Select a device below"
            }),
            8 if d.len() == 4
                && target
                && p.le_type.is_some()
                && u16::from_le_bytes([d[1], d[2]]) == p.handle =>
            {
                if d[0] != 0 || d[3] != 1 {
                    self.fail(b"LE encryption failed");
                    return;
                }
                if self.stage == Stage::Pair {
                    if !self.accepted || self.pending_key.is_none() {
                        self.fail(b"Pairing not authenticated");
                        return;
                    }
                    self.peers[self.selected].key = self.pending_key.take();
                    if !self.bonds(true) {
                        self.peers[self.selected].key = None;
                        self.fail(b"Could not save authenticated bond");
                        return;
                    }
                } else if p.key.is_none() {
                    self.fail(b"No trusted LE bond");
                    return;
                }
                self.peers[self.selected].encrypted = true;
                self.ready(b"Secure LE connection");
                self.read_battery(p.handle, now);
            }
            3 if d.len() == 11 && p.le_type.is_none() && target && d[3..9] == p.addr => {
                if d[0] != 0 {
                    self.ready(b"Connection failed");
                    return;
                }
                let handle = u16::from_le_bytes([d[1], d[2]]);
                self.peers[self.selected].handle = handle;
                self.command(AUTH, &handle.to_le_bytes());
            }
            0x31 if d.len() == 6 => {
                if p.le_type.is_none() && self.stage == Stage::Pair && d == p.addr {
                    let mut args = [0; 9];
                    args[..6].copy_from_slice(d);
                    args[6] = 1;
                    args[8] = 5;
                    self.command(0x042b, &args);
                } else {
                    let mut args = [0; 7];
                    args[..6].copy_from_slice(d);
                    args[6] = 0x18;
                    self.command(0x0434, &args);
                }
            }
            0x33 if d.len() == 10 => {
                let number = u32::from_le_bytes(d[6..10].try_into().unwrap());
                if p.le_type.is_none()
                    && self.stage == Stage::Pair
                    && d[..6] == p.addr
                    && number < 1000000
                {
                    self.prompt = Prompt::Number(number);
                    self.status = b"Compare code on both devices";
                } else {
                    self.command(0x042d, &d[..6]);
                }
            }
            0x16 if d.len() == 6 => self.command(0x040e, d),
            0x17 if d.len() == 6 => {
                if let Some(key) = p
                    .key
                    .filter(|_| p.le_type.is_none() && target && d == p.addr)
                {
                    let mut args = [0; 22];
                    args[..6].copy_from_slice(d);
                    args[6..].copy_from_slice(&key);
                    self.command(0x040b, &args);
                } else {
                    self.command(0x040c, d);
                }
            }
            0x18 if d.len() == 23
                && p.le_type.is_none()
                && self.stage == Stage::Pair
                && d[..6] == p.addr =>
            {
                if !self.accepted || !matches!(d[22], 5 | 8) {
                    self.fail(b"Authenticated comparison required");
                    return;
                }
                self.pending_key = Some(d[6..22].try_into().unwrap());
                self.store_key();
            }
            6 if d.len() == 3
                && p.le_type.is_none()
                && target
                && u16::from_le_bytes([d[1], d[2]]) == p.handle =>
            {
                if d[0] != 0 {
                    self.fail(b"Authentication failed");
                    return;
                }
                if self.stage == Stage::Pair {
                    self.authenticated = true;
                    self.store_key();
                } else {
                    self.command(ENCRYPT, &[d[1], d[2], 1]);
                }
            }
            8 if d.len() == 4 && target && u16::from_le_bytes([d[1], d[2]]) == p.handle => {
                if d[0] != 0 || d[3] == 0 || self.peers[self.selected].key.is_none() {
                    self.fail(b"Could not secure link");
                    return;
                }
                self.peers[self.selected].encrypted = true;
                self.ready(b"Connected");
            }
            5 if d.len() == 4 && d[0] == 0 => {
                let handle = u16::from_le_bytes([d[1], d[2]]);
                if let Some(i) = self.peers[..self.count]
                    .iter()
                    .position(|p| p.handle == handle)
                {
                    self.peers[i].show_model = false;
                    self.peers[i].model_pending = false;
                    self.peers[i].battery = None;
                    self.peers[i].battery_pending = false;
                    self.peers[i].handle = NO_HANDLE;
                    self.peers[i].encrypted = false;
                    if i == self.selected {
                        self.ready(b"Disconnected");
                    }
                }
            }
            0x36 if d.len() == 7 && self.stage == Stage::Pair && d[1..] == p.addr && d[0] != 0 => {
                self.fail(b"Pairing declined or failed");
            }
            8 if d.len() == 4 => {
                let handle = u16::from_le_bytes([d[1], d[2]]);
                if let Some(peer) = self.peers[..self.count]
                    .iter_mut()
                    .find(|peer| peer.handle == handle)
                {
                    peer.encrypted = d[0] == 0 && d[3] != 0;
                    if !peer.encrypted {
                        self.command(DISCONNECT, &[d[1], d[2], 0x13]);
                    }
                }
            }
            _ => {}
        }
    }
}

type Exchange = unsafe extern "efiapi" fn(u32, *mut u8, usize) -> i64;
static CONTROLLER: AtomicUsize = AtomicUsize::new(0);

// ------------------------=
// FUNC: install
// DESC: Registers the platform controller transport at kernel startup.
// ------------------=
pub(crate) fn install(address: usize) {
    CONTROLLER.store(address, Ordering::Release);
}

// ------------------------=
// FUNC: exchange
// DESC: Transfers a single bounded HCI packet via the registered controller.
// ------------------=
fn exchange(op: u32, data: &mut [u8]) -> i64 {
    let address = CONTROLLER.load(Ordering::Acquire);
    if address == 0 {
        return -1;
    }
    let transport: Exchange = unsafe { core::mem::transmute(address) };
    unsafe { transport(op, data.as_mut_ptr(), data.len()) }
}

impl Host {
    // ------------------------=
    // FUNC: request
    // DESC: Starts controller discovery on demand or dispatches an authorized management action.
    // ------------------=
    pub(crate) fn request(&mut self, row: usize, now: u64) {
        #[cfg(all(target_arch = "x86_64", target_os = "none"))]
        if row == 8 && matches!(self.stage, Stage::Offline | Stage::Failed) {
            self.dedicated_uart = !self.dedicated_uart;
            self.status = if self.dedicated_uart {
                b"COM2 H4 selected; scan to start"
            } else {
                b"Automatic controller selection"
            };
            return;
        }
        if row == 9 && self.stage == Stage::Ready && self.count > 0 && self.prompt == Prompt::None {
            let p = self.peers[self.selected];
            if p.le_type.is_none() || p.handle == NO_HANDLE {
                self.status = b"Connect an LE device first";
                return;
            }
            if p.battery_pending || p.model_pending {
                self.status = b"Waiting for device response";
                return;
            }
            let [lo, hi] = p.handle.to_le_bytes();
            let mut request = [lo, hi, 11, 0, 7, 0, 4, 0, 8, 1, 0, 255, 255, 0x24, 0x2a];
            if self.exchange(3, &mut request) == request.len() as i64 {
                self.peers[self.selected].model_pending = true;
                self.peers[self.selected].show_model = false;
                self.peers[self.selected].battery_until = now + 5000;
                self.status = b"Reading device model";
            } else {
                self.status = b"Device information unavailable";
            }
            return;
        }
        let Some(&action) = [
            Action::Scan,
            Action::Next,
            Action::Pair,
            Action::Connect,
            Action::Disconnect,
            Action::Forget,
            Action::Confirm,
            Action::Cancel,
        ]
        .get(row) else {
            return;
        };
        if action == Action::Scan && matches!(self.stage, Stage::Offline | Stage::Failed) {
            let probe = self.exchange(0, &mut []);
            if probe == -2 && self.radio.is_none() {
                match bcm4388::Radio::start() {
                    Ok(radio) => {self.radio=Some(radio);self.stage=Stage::RadioBoot;
                        self.until=now+60000;self.status=b"Starting BCM4388 firmware";}
                    Err(reason)=>self.fail(reason),
                }
                return;
            }
            if probe != 0 {
                self.fail(if probe == -2 {
                    b"BCM4388 found; radio not initialized"
                } else {
                    b"No supported controller found"
                });
                return;
            }
            let use_uart = self.dedicated_uart;
            let radio=self.radio.take();
            *self = Self::new();
            self.radio=radio;
            self.dedicated_uart = use_uart;
            self.stage = Stage::Starting;
            self.until = now + 10000;
            self.status = b"Starting Bluetooth";
            self.command(RESET, &[]);
        } else {
            self.action(action, now);
        }
    }
    // ------------------------=
    // FUNC: end_session
    // DESC: Revokes an unfinished user pairing or removal when the desktop session locks.
    // ------------------=
    pub(crate) fn end_session(&mut self) {
        if matches!(self.stage, Stage::Pair | Stage::Connect) {
            self.fail(b"Session ended");
        } else if self.prompt == Prompt::Forget {
            self.ready(b"Forget cancelled");
        }
    }
    // ------------------------=
    // FUNC: poll
    // DESC: Drives command completion and events without waiting for a remote user or discovery cycle.
    // ------------------=
    pub(crate) fn poll(&mut self, now: u64) -> bool {
        if matches!(self.stage, Stage::Offline | Stage::Failed) || now < self.next_poll {
            return false;
        }
        self.next_poll = now + if self.dedicated_uart { 1 } else { 24 };
        if self.stage == Stage::RadioBoot{
            if now>=self.until {self.fail(b"BCM4388 startup timed out");return true;}
            match self.radio.as_mut().unwrap().advance(){
                Ok(true)=>{self.stage=Stage::Starting;self.until=now+10000;self.command(RESET,&[]);}
                Ok(false)=>return false,
                Err(_)=>self.fail(b"BCM4388 startup failed"),
            }
            return true;
        }
        if self.stage == Stage::LeScan && now >= self.until && self.waiting == 0 && self.queued == 0
        {
            self.stage = Stage::StoppingScan;
            self.until = now + 5000;
            self.command(LE_SCAN_ENABLE, &[0, 0]);
        }
        if self.until != 0 && now >= self.until || self.waiting != 0 && now >= self.command_until {
            self.fail(b"Operation timed out; scan again");
            return true;
        }
        if self.waiting == 0 && self.credits > 0 && self.queued > 0 {
            self.credits -= 1;
            let mut cmd = self.commands[0];
            self.commands.copy_within(1..self.queued, 0);
            self.queued -= 1;
            if self.exchange(1, &mut cmd.data[..cmd.len]) != 0 {
                self.fail(b"Controller unavailable");
                return true;
            }
            self.waiting = u16::from_le_bytes([cmd.data[0], cmd.data[1]]);
            self.command_until = now + 5000;
        }
        if self.tx_end > 0 && self.tx_credit {
            self.send_smp_fragment();
        }
        let mut buf = [0u8; 257];
        for peer in &mut self.peers[..self.count] {
            if peer.model_pending && now >= peer.battery_until {
                peer.model_pending = false;
                self.status = b"Device information timed out";
            }
            if peer.battery_pending && now >= peer.battery_until {
                peer.battery_pending = false;
            }
        }
        let mut profile_changed = false;
        if self.pairing.is_some()
            || self.peers[..self.count]
                .iter()
                .any(|p| p.battery_pending || p.model_pending)
        {
            let mut acl = [0; 1028];
            let n = self.exchange(4, &mut acl);
            if (4..=1028).contains(&n) {
                profile_changed = self.receive_smp(&acl[..n as usize])
                    || self.battery_response(&acl[..n as usize]);
            }
        }
        let n = self.exchange(2, &mut buf);
        if n == 0 {
            return profile_changed;
        }
        if !(2..=257).contains(&n) {
            self.fail(b"Lost Bluetooth controller");
            return true;
        }
        self.event(&buf[..n as usize], now);
        true
    }
    // ------------------------=
    // FUNC: battery_response
    // DESC: Accepts a Battery Level read response only from the requested connection and ATT channel.
    // ------------------=
    fn battery_response(&mut self, packet: &[u8]) -> bool {
        if packet.len() < 9 {
            return false;
        }
        let flags = u16::from_le_bytes([packet[0], packet[1]]);
        if flags >> 12 != 2 && flags >> 12 != 0 {
            return false;
        }
        let acl_len = u16::from_le_bytes([packet[2], packet[3]]) as usize;
        let sdu_len = u16::from_le_bytes([packet[4], packet[5]]) as usize;
        if acl_len + 4 != packet.len() || sdu_len + 8 != packet.len() || packet[6..8] != [4, 0] {
            return false;
        }
        let Some(peer) = self.peers[..self.count]
            .iter_mut()
            .find(|p| p.handle == flags & 0xfff && (p.battery_pending || p.model_pending))
        else {
            return false;
        };
        let att = &packet[8..];
        if peer.model_pending {
            match att {
                [9, size, items @ ..]
                    if *size > 2
                        && items.len() >= *size as usize
                        && items.len() % *size as usize == 0
                        && items[..2] != [0, 0] =>
                {
                    peer.model.fill(0);
                    for (dst, &src) in peer.model.iter_mut().zip(&items[2..*size as usize]) {
                        *dst = if src.is_ascii_graphic() || src == 32 {
                            src
                        } else {
                            b'?'
                        };
                    }
                    peer.show_model = true;
                    self.status = b"Device model";
                }
                [1, 8, _, _, _] => self.status = b"Model information unavailable",
                _ => return false,
            }
            peer.model_pending = false;
            return true;
        }
        match att {
            [9, 3, items @ ..]
                if items.len() >= 3
                    && items.len() % 3 == 0
                    && items[..2] != [0, 0]
                    && items[2] <= 100 =>
            {
                peer.battery = Some(items[2])
            }
            [1, 8, _, _, _] => {}
            _ => return false,
        }
        peer.battery_pending = false;
        true
    }
    // ------------------------=
    // FUNC: read_battery
    // DESC: Reads the Battery Level characteristic over an established ATT link.
    // ------------------=
    fn read_battery(&mut self, handle: u16, now: u64) {
        // Read only the public Battery Level characteristic at the default ATT MTU.
        let [lo, hi] = handle.to_le_bytes();
        let mut read = [lo, hi, 11, 0, 7, 0, 4, 0, 8, 1, 0, 255, 255, 0x19, 0x2a];
        self.peers[self.selected].battery_until = now + 5000;
        self.peers[self.selected].battery_pending =
            self.exchange(3, &mut read) == read.len() as i64;
    }
    // ------------------------=
    // FUNC: label
    // DESC: Formats only public device information and the current confirmation challenge for the menu.
    // ------------------=
    pub(crate) fn label(&self, row: usize, buf: &mut [u8; 64]) -> usize {
        if row == 0 {
            if self.status == b"Device model"
                && self.count != 0
                && self.peers[self.selected].show_model
            {
                let model = &self.peers[self.selected].model;
                let n = model.iter().position(|x| *x == 0).unwrap_or(model.len());
                buf[..7].copy_from_slice(b"Model: ");
                buf[7..7 + n].copy_from_slice(&model[..n]);
                return 7 + n;
            }
            let n = self.status.len();
            buf[..n].copy_from_slice(self.status);
            return n;
        }
        if row == 2 && self.count > 0 {
            let p = self.peers[self.selected];
            let name_len = p
                .name
                .iter()
                .position(|b| *b == 0)
                .unwrap_or(p.name.len())
                .min(18);
            let mut n = 0;
            if name_len > 0 {
                buf[..name_len].copy_from_slice(&p.name[..name_len]);
                n = name_len;
                buf[n] = 32;
                n += 1;
            }
            let hex = b"0123456789ABCDEF";
            for (i, b) in p.addr.iter().rev().enumerate() {
                if i > 0 {
                    buf[n] = b':';
                    n += 1;
                }
                buf[n] = hex[(b >> 4) as usize];
                buf[n + 1] = hex[(b & 15) as usize];
                n += 2;
            }
            if p.le_type.is_some() {
                buf[n..n + 3].copy_from_slice(b" LE");
                n += 3;
            }
            if let Some(level) = p.battery {
                buf[n] = 32;
                n += 1;
                if level == 100 {
                    buf[n..n + 3].copy_from_slice(b"100");
                    n += 3;
                } else {
                    if level >= 10 {
                        buf[n] = 48 + level / 10;
                        n += 1;
                    }
                    buf[n] = 48 + level % 10;
                    n += 1;
                }
                buf[n] = b'%';
                n += 1;
            }
            return n;
        }
        if row == 7 {
            if let Prompt::Number(mut value) = self.prompt {
                buf[..8].copy_from_slice(b"Confirm ");
                for i in (8..14).rev() {
                    buf[i] = 48 + (value % 10) as u8;
                    value /= 10;
                }
                return 14;
            }
        }
        0
    }
}

use core::sync::atomic::AtomicU8;
static LABELS: [[AtomicU8; 64]; 3] = [const { [const { AtomicU8::new(0) }; 64] }; 3];
// ------------------------=
// FUNC: publish_labels
// DESC: Publishes presentation data before the desktop paints the menu.
// ------------------=
pub(crate) fn publish_labels(host: &Host) {
    for (slot, row) in LABELS.iter().zip([0, 2, 7]) {
        let mut b = [0u8; 64];
        host.label(row, &mut b);
        for (dst, src) in slot.iter().zip(b) {
            dst.store(src, Ordering::Relaxed);
        }
    }
}
// ------------------------=
// FUNC: read_label
// DESC: Copies the visible menu label without accessing the console or its controller state.
// ------------------=
pub(crate) fn read_label(row: usize, buf: &mut [u8; 64]) -> usize {
    let slot = match row {
        0 => 0,
        2 => 1,
        7 => 2,
        _ => return 0,
    };
    for (i, a) in LABELS[slot].iter().enumerate() {
        buf[i] = a.load(Ordering::Relaxed);
        if buf[i] == 0 {
            return i;
        }
    }
    64
}

#[cfg(test)]
mod tests {
    use super::*;

    // ------------------------=
    // FUNC: profile_reply_is_bound_to_peer_and_request
    // DESC: Rejects unsolicited, cross-peer and invalid Battery Level responses.
    // ------------------=
    #[test]
    fn profile_reply_is_bound_to_peer_and_request() {
        let mut host = Host::new();
        host.radio_peer([1; 6], Some(0));
        host.peers[0].handle = 23;
        let mut packet = [23, 32, 9, 0, 5, 0, 4, 0, 9, 3, 7, 0, 20];
        assert!(!host.battery_response(&packet));
        host.peers[0].battery_pending = true;
        packet[0] = 24;
        assert!(!host.battery_response(&packet));
        packet[0] = 23;
        packet[12] = 101;
        assert!(!host.battery_response(&packet));
        packet[12] = 20;
        assert!(host.battery_response(&packet));
        assert_eq!(host.peers[0].battery, Some(20));
    }
    // ------------------------=
    // FUNC: le_only_controller_skips_classic_setup
    // DESC: Ensures a BLE-only controller can scan without Classic pairing or inquiry commands.
    // ------------------=
    #[test]
    fn le_only_controller_skips_classic_setup() {
        let mut host = Host::new();
        host.complete(FEATURES, &[0, 0, 0, 0, 0, 0x60, 0, 0, 0], 0);
        host.complete(EVENTS, &[0], 1);
        host.complete(LE_MASK, &[0], 2);
        host.complete(0x2002, &[0, 27, 0, 1], 3);
        assert_eq!(host.stage, Stage::LeScan);
        assert_eq!(&host.commands[3].data[..3], &[11, 32, 7]);
        host.reports(&[1, 3, 1, 6, 5, 4, 3, 2, 1, 0, 200]);
        host.ready(b"");
        host.action(Action::Connect, 3);
        assert_eq!(host.stage, Stage::Ready);
        assert_eq!(host.queued, 4);
    }
    // ------------------------=
    // FUNC: discovery_and_peer_selection
    // DESC: Exercises batched inquiry records, duplicate addresses, and independent selection.
    // ------------------=
    #[test]
    fn discovery_and_peer_selection() {
        let mut h = Host::new();
        h.ready(b"");
        h.action(Action::Scan, 0);
        let mut event = [0; 31];
        event[..3].copy_from_slice(&[2, 29, 2]);
        event[3..9].fill(1);
        event[17..23].fill(2);
        h.event(&event, 1);
        h.event(&event, 2);
        assert_eq!(h.count, 2);
        h.event(&[1, 1, 0], 3);
        h.action(Action::Next, 4);
        h.action(Action::Pair, 5);
        assert_eq!(h.stage, Stage::Pair);
        assert_eq!(&h.commands[h.queued - 1].data[3..9], &[2; 6]);
    }
    // ------------------------=
    // FUNC: authenticated_bond_lifecycle
    // DESC: Requires comparison, controller storage, encryption and confirmed removal in order.
    // ------------------=
    #[test]
    fn authenticated_bond_lifecycle() {
        let mut h = Host::new();
        h.ready(b"");
        h.peer([1; 6]);
        h.action(Action::Pair, 0);
        h.event(&[3, 11, 0, 3, 0, 1, 1, 1, 1, 1, 1, 1, 0], 1);
        h.event(&[0x33, 10, 1, 1, 1, 1, 1, 1, 42, 0, 0, 0], 2);
        assert!(matches!(h.prompt, Prompt::Number(42)));
        h.action(Action::Confirm, 3);
        let mut key = [7; 25];
        key[..2].copy_from_slice(&[0x18, 23]);
        key[2..8].fill(1);
        key[24] = 8;
        h.event(&key, 4);
        h.event(&[6, 3, 0, 3, 0], 5);
        assert_eq!(h.peers[0].key, None);
        h.complete(WRITE_KEY, &[0, 1], 6);
        assert_eq!(h.peers[0].key, Some([7; 16]));
        assert!(!h.peers[0].encrypted);
        h.event(&[8, 4, 0, 3, 0, 1], 7);
        assert!(h.peers[0].encrypted);
        h.action(Action::Disconnect, 8);
        h.event(&[5, 4, 0, 3, 0, 0x13], 9);
        h.action(Action::Connect, 10);
        assert_eq!(h.stage, Stage::Connect);
        h.event(&[3, 11, 4, 0, 0, 1, 1, 1, 1, 1, 1, 1, 0], 11);
        h.action(Action::Forget, 12);
        h.action(Action::Confirm, 13);
        h.complete(DELETE_KEY, &[0, 1, 0], 14);
        assert!(h.peers[0].key.is_none());
        assert_eq!(h.stage, Stage::Ready);
    }
    // ------------------------=
    // FUNC: reject_unconfirmed_key
    // DESC: An unsolicited link key cannot become a trusted bond.
    // ------------------=
    #[test]
    fn reject_unconfirmed_key() {
        let mut h = Host::new();
        h.ready(b"");
        h.peer([1; 6]);
        h.action(Action::Pair, 0);
        let mut packet = [1; 25];
        packet[..2].copy_from_slice(&[0x18, 23]);
        packet[24] = 8;
        h.event(&packet, 2);
        assert_eq!(h.stage, Stage::Resetting);
        assert!(h.peers[0].key.is_none());
        assert_eq!(&h.commands[0].data[..3], &[3, 12, 0]);
    }
}

#[cfg(test)]
mod controller_tests {
    use super::*;
    use std::collections::VecDeque;
    use std::sync::Mutex;

    static EVENTS_PENDING: Mutex<VecDeque<Vec<u8>>> = Mutex::new(VecDeque::new());
    static ISSUED: Mutex<Vec<u16>> = Mutex::new(Vec::new());

    // ------------------------=
    // FUNC: virtual_radio
    // DESC: Responds to the production transport ABI with controller events for discovery.
    // ------------------=
    unsafe extern "efiapi" fn virtual_radio(op: u32, data: *mut u8, n: usize) -> i64 {
        let mut events = EVENTS_PENDING.lock().unwrap();
        match op {
            0 => 0,
            1 => {
                let command = unsafe { core::slice::from_raw_parts(data, n) };
                let opcode = u16::from_le_bytes([command[0], command[1]]);
                ISSUED.lock().unwrap().push(opcode);
                if opcode == 0x2002 {
                    events.push_back(vec![14, 7, 1, 2, 32, 0, 27, 0, 1]);
                } else if opcode == READ_ADDRESS {
                    events.push_back(vec![14, 10, 1, 9, 16, 0, 1, 2, 3, 4, 5, 6]);
                } else if opcode == FEATURES {
                    let mut event = vec![14, 12, 1, command[0], command[1], 0];
                    event.resize(14, 0);
                    event[10] = 0x40;
                    events.push_back(event);
                } else if opcode == LE_SCAN_ENABLE && command[3] == 1 {
                    events.push_back(vec![14, 4, 1, command[0], command[1], 0]);
                    events.push_back(vec![
                        0x3e, 16, 2, 1, 0, 1, 6, 5, 4, 3, 2, 1, 4, 3, 9, 65, 66, 196,
                    ]);
                } else if opcode == LE_CONNECT {
                    events.push_back(vec![15, 4, 0, 1, command[0], command[1]]);
                    events.push_back(vec![
                        62, 19, 1, 0, 23, 0, 0, 1, 6, 5, 4, 3, 2, 1, 24, 0, 0, 0, 200, 0, 0,
                    ]);
                } else if opcode == DISCONNECT {
                    events.push_back(vec![15, 4, 0, 1, command[0], command[1]]);
                    events.push_back(vec![5, 4, 0, 23, 0, 0x13]);
                } else if opcode == INQUIRY {
                    events.push_back(vec![15, 4, 0, 1, command[0], command[1]]);
                    let mut peer = vec![2, 15, 1, 6, 5, 4, 3, 2, 1];
                    peer.resize(17, 0);
                    events.push_back(peer);
                    events.push_back(vec![1, 1, 0]);
                } else {
                    events.push_back(vec![14, 4, 1, command[0], command[1], 0]);
                }
                0
            }
            2 => {
                let Some(event) = events.pop_front() else {
                    return 0;
                };
                if event.len() > n {
                    return -1;
                }
                unsafe {
                    core::ptr::copy_nonoverlapping(event.as_ptr(), data, event.len());
                }
                event.len() as i64
            }
            3 => {
                let bytes = unsafe { core::slice::from_raw_parts(data, n) };
                if bytes != [23, 0, 11, 0, 7, 0, 4, 0, 8, 1, 0, 255, 255, 25, 42] {
                    return -1;
                }
                n as i64
            }
            4 => {
                let reply = [23, 32, 9, 0, 5, 0, 4, 0, 9, 3, 7, 0, 87];
                if n < reply.len() {
                    return -1;
                }
                unsafe { core::ptr::copy_nonoverlapping(reply.as_ptr(), data, reply.len()) };
                reply.len() as i64
            }
            _ => -1,
        }
    }
    // ------------------------=
    // FUNC: scan_from_registered_transport
    // DESC: Drives the same transport, scheduling and UI action entry points used in the desktop.
    // ------------------=
    #[test]
    fn scan_from_registered_transport() {
        install(virtual_radio as *const () as usize);
        let mut host = Host::new();
        host.request(0, 0);
        for now in (0..8000).step_by(25) {
            host.poll(now);
        }
        assert_eq!(host.stage, Stage::Ready);
        assert_eq!(host.count, 2);
        assert_eq!(host.peers[1].le_type, Some(1));
        assert_eq!(&host.peers[1].name[..2], b"AB");
        assert_eq!(host.peers[0].addr, [6, 5, 4, 3, 2, 1]);
        assert_eq!(
            *ISSUED.lock().unwrap(),
            [
                RESET,
                READ_ADDRESS,
                FEATURES,
                EVENTS,
                LE_MASK,
                0x2002,
                SSP,
                0x0c45,
                READ_KEYS,
                INQUIRY,
                LE_SCAN_PARAMS,
                LE_SCAN_ENABLE,
                LE_SCAN_ENABLE
            ]
        );
        host.request(1, 8000);
        host.request(3, 8001);
        for now in (8025..8250).step_by(25) {
            host.poll(now);
        }
        assert_eq!(host.peers[1].handle, 23);
        assert_eq!(host.peers[1].battery, Some(87));
        assert!(host.peers[1].key.is_none());
        host.request(4, 8250);
        for now in (8250..8500).step_by(25) {
            host.poll(now);
        }
        assert_eq!(host.peers[1].handle, NO_HANDLE);
        assert_eq!(host.peers[1].battery, None);
        install(0);
    }
}

#[cfg(test)]
#[path = "bluetooth/secure_tests.rs"]
mod secure_tests;
