//! H4 framing on a dedicated PC-compatible COM2 radio at 115200 8N1.
const COM2: u16 = 0x2f8;

pub(super) struct Serial {
    tx: [u8; 74],
    tx_len: usize,
    sent: usize,
    rx: [u8; 257],
    acl: [u8; 1028],
    acl_len: usize,
    building_acl: [u8; 1028],
    received: usize,
    packet_type: u8,
    discard: usize,
}
impl Serial {
    // ------------------------=
    // FUNC: new
    // DESC: Initializes the packet parser without touching any serial port.
    // ------------------=
    pub(super) const fn new() -> Self {
        Self {
            tx: [0; 74],
            tx_len: 0,
            sent: 0,
            rx: [0; 257],
            acl: [0; 1028],
            acl_len: 0,
            building_acl: [0; 1028],
            received: 0,
            packet_type: 0,
            discard: 0,
        }
    }
    // ------------------------=
    // FUNC: receive
    // DESC: Reassembles H4 events across partial reads and skips length-delimited data packets.
    // ------------------=
    fn receive(&mut self, b: u8, out: &mut [u8]) -> i64 {
        if self.discard > 0 {
            self.discard -= 1;
            return 0;
        }
        if self.packet_type == 0 {
            if !(2..=5).contains(&b) {
                return -1;
            }
            self.packet_type = b;
            self.received = 0;
            return 0;
        }
        if self.packet_type == 2 {
            self.building_acl[self.received] = b;
            self.received += 1;
            if self.received >= 4 {
                let length =
                    u16::from_le_bytes([self.building_acl[2], self.building_acl[3]]) as usize;
                if length > 1024 {
                    self.discard = length;
                    self.packet_type = 0;
                } else if self.received == length + 4 {
                    if self.acl_len == 0 {
                        self.acl[..self.received]
                            .copy_from_slice(&self.building_acl[..self.received]);
                        self.acl_len = self.received;
                    }
                    self.packet_type = 0;
                }
            }
            return 0;
        }
        self.rx[self.received] = b;
        self.received += 1;
        let header = match self.packet_type {
            2 | 5 => 4,
            3 => 3,
            _ => 2,
        };
        if self.received < header {
            return 0;
        }
        if self.packet_type != 4 {
            self.discard = match self.packet_type {
                3 => self.rx[2] as usize,
                2 => u16::from_le_bytes([self.rx[2], self.rx[3]]) as usize,
                _ => (u16::from_le_bytes([self.rx[2], self.rx[3]]) & 0x3fff) as usize,
            };
            self.packet_type = 0;
            return 0;
        }
        if self.received == 2 + self.rx[1] as usize {
            self.packet_type = 0;
            if self.received > out.len() {
                return -1;
            }
            out[..self.received].copy_from_slice(&self.rx[..self.received]);
            return self.received as i64;
        }
        0
    }
    // ------------------------=
    // FUNC: exchange
    // DESC: Services an explicitly selected UART in bounded bursts, leaving the COM1 console alone.
    // ------------------=
    #[cfg(all(target_arch = "x86_64", target_os = "none"))]
    pub(super) fn exchange(&mut self, op: u32, buf: &mut [u8]) -> i64 {
        match op {
            0 => {
                if read(5) == 255 {
                    return -1;
                }
                write(1, 0);
                write(3, 0x80);
                write(0, 1);
                write(1, 0);
                write(3, 3);
                write(2, 7);
                write(4, 3);
                *self = Self::new();
                0
            }
            1 | 3 if self.sent == self.tx_len && buf.len() < self.tx.len() => {
                self.tx[0] = if op == 3 { 2 } else { 1 };
                self.tx[1..buf.len() + 1].copy_from_slice(buf);
                self.tx_len = buf.len() + 1;
                self.sent = 0;
                if op == 3 {
                    buf.len() as i64
                } else {
                    0
                }
            }
            4 => {
                let len = self.acl_len;
                if len > buf.len() {
                    return -1;
                }
                buf[..len].copy_from_slice(&self.acl[..len]);
                self.acl_len = 0;
                len as i64
            }
            2 => {
                if self.sent < self.tx_len && read(5) & 0x20 != 0 {
                    write(0, self.tx[self.sent]);
                    self.sent += 1;
                }
                for _ in 0..257 {
                    let status = read(5);
                    if status & 0x1e != 0 {
                        return -1;
                    }
                    if status & 1 == 0 {
                        break;
                    }
                    let result = self.receive(read(0), buf);
                    if result != 0 {
                        return result;
                    }
                }
                0
            }
            _ => -1,
        }
    }
}
// ------------------------=
// FUNC: read
// DESC: Reads a hardware register on the dedicated radio port.
// ------------------=
#[cfg(all(target_arch = "x86_64", target_os = "none"))]
fn read(offset: u16) -> u8 {
    let value: u8;
    unsafe {
        core::arch::asm!("in al, dx",in("dx") COM2+offset,out("al") value,options(nomem,nostack))
    };
    value
}
// ------------------------=
// FUNC: write
// DESC: Writes one hardware register on the dedicated radio port.
// ------------------=
#[cfg(all(target_arch = "x86_64", target_os = "none"))]
fn write(offset: u16, value: u8) {
    unsafe {
        core::arch::asm!("out dx, al",in("dx") COM2+offset,in("al") value,options(nomem,nostack))
    }
}
#[cfg(test)]
mod tests {
    // ------------------------=
    // FUNC: interleaved_data_and_events
    // DESC: Checks event framing following a data packet containing event-like bytes.
    // ------------------=
    #[test]
    fn interleaved_data_and_events() {
        let mut uart = super::Serial::new();
        let mut out = [0; 257];
        for b in [2, 1, 0, 3, 0, 4, 1, 0, 4, 0x0e, 4, 1, 3, 12] {
            assert_eq!(uart.receive(b, &mut out), 0);
        }
        assert_eq!(uart.receive(0, &mut out), 6);
        assert_eq!(&out[..6], &[14, 4, 1, 3, 12, 0]);
    }
}
