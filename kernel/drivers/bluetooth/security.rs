//! LE central pairing policy and SMP/L2CAP framing.
use super::*;
use infinity_bluetooth::{Output, Pairing};

// ------------------------=
// FUNC: address
// DESC: Encodes a controller-order address for the Bluetooth key derivation transcript.
// ------------------=
fn address(kind: u8, mut bytes: Address) -> [u8; 7] {
    bytes.reverse();
    let mut a = [kind; 7];
    a[1..].copy_from_slice(&bytes);
    a
}
// ------------------------=
// FUNC: entropy
// DESC: Supplies fresh kernel CSPRNG bytes for each pairing, failing closed if unavailable.
// ------------------=
fn entropy(out: &mut [u8]) -> bool {
    #[cfg(all(
        target_os = "none",
        any(target_arch = "aarch64", target_arch = "x86_64")
    ))]
    {
        super::super::ssh_entropy::fill(out)
    }
    #[cfg(not(all(
        target_os = "none",
        any(target_arch = "aarch64", target_arch = "x86_64")
    )))]
    {
        #[cfg(test)]
        if super::secure_tests::seed_for_test(out) {
            return true;
        }
        let _ = out;
        false
    }
}
// ------------------------=
// FUNC: storage
// DESC: Uses native service-private storage and refuses persistence on unsupported platforms.
// ------------------=
fn storage(local: Address, bytes: &mut [u8], save: bool) -> Result<usize, ()> {
    #[cfg(all(
        target_os = "none",
        any(target_arch = "aarch64", target_arch = "x86_64")
    ))]
    {
        crate::storage::bluetooth::access(local, bytes, save).map_err(|_| ())
    }
    #[cfg(not(all(
        target_os = "none",
        any(target_arch = "aarch64", target_arch = "x86_64")
    )))]
    {
        #[cfg(test)]
        {
            super::secure_tests::store_for_test(local, bytes, save)
        }
        #[cfg(not(test))]
        {
            let _ = (local, bytes, save);
            Err(())
        }
    }
}
impl Host {
    // ------------------------=
    // FUNC: bonds
    // DESC: Stores authenticated LE keys for this controller, or restores its peer list on discovery.
    // ------------------=
    pub(super) fn bonds(&mut self, save: bool) -> bool {
        if self.local == [0; 6] {
            return false;
        }
        let mut bytes = zeroize::Zeroizing::new([0; 8 + 23 * 16]);
        bytes[..8].copy_from_slice(b"INFBOND1");
        if save {
            for (record, p) in bytes[8..].chunks_exact_mut(23).zip(
                self.peers[..self.count]
                    .iter()
                    .filter(|p| p.le_type.is_some() && p.key.is_some()),
            ) {
                record[0] = 1 + p.le_type.unwrap();
                record[1..7].copy_from_slice(&p.addr);
                record[7..].copy_from_slice(&p.key.unwrap());
            }
        }
        match storage(self.local, &mut bytes[..], save) {
            Ok(0) if !save => true,
            Ok(n) if n == bytes.len() && &bytes[..8] == b"INFBOND1" => {
                if !save {
                    let mut seen = 0;
                    for r in bytes[8..].chunks_exact(23) {
                        if r[0] > 2
                            || r[0] != 0
                                && (r[1..7] == [0; 6]
                                    || r[7..] == [0; 16]
                                    || bytes[8..8 + seen * 23]
                                        .chunks_exact(23)
                                        .any(|old| old[..7] == r[..7]))
                        {
                            return false;
                        }
                        seen += 1;
                    }
                    for r in bytes[8..].chunks_exact(23) {
                        if r[0] == 0 {
                            continue;
                        }
                        if r[0] > 2 {
                            return false;
                        }
                        let Some(i) = self.radio_peer(r[1..7].try_into().unwrap(), Some(r[0] - 1))
                        else {
                            return false;
                        };
                        self.peers[i].key = Some(r[7..].try_into().unwrap());
                        self.peers[i].connectable = true;
                    }
                }
                true
            }
            _ => false,
        }
    }
    // ------------------------=
    // FUNC: begin_pairing
    // DESC: Starts authenticated numeric comparison for a public or static-random peer identity.
    // ------------------=
    pub(super) fn begin_pairing(&mut self) {
        let p = self.peers[self.selected];
        let mut seed = zeroize::Zeroizing::new([0; 48]);
        if !self.bonds_ready || !entropy(&mut seed[..]) {
            self.fail(b"Pairing credentials unavailable");
            return;
        }
        let Some((session, first)) = Pairing::start(
            &seed,
            address(0, self.local),
            address(p.le_type.unwrap(), p.addr),
        ) else {
            self.fail(b"Pairing initialization failed");
            return;
        };
        self.pairing = Some(session);
        self.smp_output(Some(first));
    }
    // ------------------------=
    // FUNC: encrypt_le
    // DESC: Starts controller encryption with the Secure Connections key in Bluetooth wire order.
    // ------------------=
    pub(super) fn encrypt_le(&mut self, key: [u8; 16]) {
        let mut cmd = [0; 28];
        cmd[..2].copy_from_slice(&self.peers[self.selected].handle.to_le_bytes());
        cmd[12..].copy_from_slice(&key);
        self.command(0x2019, &cmd);
    }
    // ------------------------=
    // FUNC: smp_output
    // DESC: Dispatches the next protocol message, comparison prompt or encryption operation.
    // ------------------=
    pub(super) fn smp_output(&mut self, result: Option<Output>) {
        match result {
            Some(Output::Wait) => {}
            Some(Output::Compare(n)) => {
                self.prompt = Prompt::Number(n);
                self.status = b"Compare code on both devices";
            }
            Some(Output::Encrypt(key)) => {
                self.pending_key = Some(key);
                self.encrypt_le(key);
            }
            Some(Output::Send { bytes, len }) => {
                if self.tx_end > 0 || self.acl_limit < 4 {
                    self.fail(b"Invalid pairing transport state");
                    return;
                }
                self.smp_tx[..4].copy_from_slice(&[len as u8, 0, 6, 0]);
                self.smp_tx[4..len + 4].copy_from_slice(&bytes[..len]);
                self.tx_end = len + 4;
                self.tx_pos = 0;
            }
            None => self.fail(b"Secure pairing rejected"),
        }
    }
    // ------------------------=
    // FUNC: send_smp_fragment
    // DESC: Submits one ACL fragment per controller credit within the advertised data length.
    // ------------------=
    pub(super) fn send_smp_fragment(&mut self) {
        let start = self.tx_pos;
        let end = self.tx_end.min(start + self.acl_limit);
        let n = end - start;
        let flags = self.peers[self.selected].handle | if start == 0 { 0 } else { 0x1000 };
        let mut pkt = [0; 73];
        pkt[..2].copy_from_slice(&flags.to_le_bytes());
        pkt[2] = n as u8;
        pkt[4..n + 4].copy_from_slice(&self.smp_tx[start..end]);
        if self.exchange(3, &mut pkt[..n + 4]) != (n + 4) as i64 {
            self.fail(b"Pairing transport failed");
            return;
        }
        self.tx_pos = end;
        self.tx_credit = false;
        if end == self.tx_end {
            self.tx_end = 0;
        }
    }
    // ------------------------=
    // FUNC: receive_smp
    // DESC: Delivers a complete or fragmented SMP packet only for the active pairing link.
    // ------------------=
    pub(super) fn receive_smp(&mut self, acl: &[u8]) -> bool {
        if self.pairing.is_none() || acl.len() < 4 {
            return false;
        }
        let value = u16::from_le_bytes([acl[0], acl[1]]);
        if value & 0xfff != self.peers[self.selected].handle
            || value >> 14 != 0
            || usize::from(u16::from_le_bytes([acl[2], acl[3]])) + 4 != acl.len()
        {
            return false;
        }
        let payload = match value >> 12 {
            0 | 2 => {
                self.smp_len = 0;
                self.smp_target = 0;
                if acl.len() < 8 || acl[6..8] != [6, 0] {
                    return false;
                }
                self.smp_target = u16::from_le_bytes([acl[4], acl[5]]) as usize;
                &acl[8..]
            }
            1 if self.smp_target > 0 => &acl[4..],
            _ => return false,
        };
        if self.smp_target == 0
            || self.smp_target > 65
            || self.smp_len + payload.len() > self.smp_target
        {
            self.fail(b"Invalid pairing message");
            return true;
        }
        self.smp_buf[self.smp_len..self.smp_len + payload.len()].copy_from_slice(payload);
        self.smp_len += payload.len();
        if self.smp_len == self.smp_target {
            let result = self
                .pairing
                .as_mut()
                .unwrap()
                .receive(&self.smp_buf[..self.smp_len]);
            self.smp_target = 0;
            self.smp_len = 0;
            self.smp_output(result);
        }
        true
    }
}
