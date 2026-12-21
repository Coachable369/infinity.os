//! Central-role LE Secure Connections with explicit authenticated numeric comparison.
#![no_std]
pub mod bcm4388;
use cmac::{Cmac, Mac};
use p256::{elliptic_curve::sec1::ToEncodedPoint, PublicKey, SecretKey};
use subtle::ConstantTimeEq;
use zeroize::Zeroize;

type Block = [u8; 16];
const REQUEST: [u8; 7] = [1, 1, 0, 0x0d, 16, 0, 0];
#[derive(PartialEq, Eq)]
enum Phase {
    Features,
    Public,
    Confirm,
    Random,
    Compare,
    Check,
    Done,
}
pub enum Output {
    Wait,
    Send { bytes: [u8; 65], len: usize },
    Compare(u32),
    Encrypt(Block),
}
pub struct Pairing {
    phase: Phase,
    secret: SecretKey,
    ax: [u8; 32],
    bx: [u8; 32],
    na: Block,
    confirm: Block,
    ea: Block,
    eb: Block,
    ltk: Block,
    local: [u8; 7],
    remote: [u8; 7],
    peer_io: [u8; 3],
}
// ------------------------=
// FUNC: mac
// DESC: Evaluates the Bluetooth specification's concatenated CMAC inputs using RustCrypto.
// ------------------=
fn mac(key: &Block, fields: &[&[u8]]) -> Block {
    let mut cm = Cmac::<aes::Aes128>::new_from_slice(key).expect("fixed AES key size");
    for field in fields {
        cm.update(field);
    }
    cm.finalize().into_bytes().into()
}
// ------------------------=
// FUNC: reverse
// DESC: Converts between protocol little-endian values and the primitive byte order.
// ------------------=
fn reverse<const N: usize>(mut a: [u8; N]) -> [u8; N] {
    a.reverse();
    a
}
// ------------------------=
// FUNC: send
// DESC: Encodes an SMP command into one bounded L2CAP payload.
// ------------------=
fn send(op: u8, body: &[u8]) -> Output {
    let mut bytes = [0; 65];
    bytes[0] = op;
    bytes[1..1 + body.len()].copy_from_slice(body);
    Output::Send {
        bytes,
        len: 1 + body.len(),
    }
}
impl Pairing {
    // ------------------------=
    // FUNC: start
    // DESC: Creates a fresh ephemeral key and nonce from caller-supplied CSPRNG output.
    // ------------------=
    pub fn start(random: &[u8; 48], local: [u8; 7], remote: [u8; 7]) -> Option<(Self, Output)> {
        let secret = SecretKey::from_slice(&random[..32]).ok()?;
        let pk = secret.public_key().to_encoded_point(false);
        Some((
            Self {
                phase: Phase::Features,
                secret,
                ax: pk.x()?.as_slice().try_into().ok()?,
                bx: [0; 32],
                na: random[32..].try_into().ok()?,
                confirm: [0; 16],
                ea: [0; 16],
                eb: [0; 16],
                ltk: [0; 16],
                local,
                remote,
                peer_io: [0; 3],
            },
            send(1, &REQUEST[1..]),
        ))
    }
    // ------------------------=
    // FUNC: receive
    // DESC: Advances the central SMP transcript only for the expected authenticated pairing method.
    // ------------------=
    pub fn receive(&mut self, packet: &[u8]) -> Option<Output> {
        match (&self.phase, packet) {
            (Phase::Features, [2, io, 0, auth, 16, 0, 0])
                if matches!(io, 1 | 4) && auth & 0x0f == 0x0d =>
            {
                self.peer_io = [*auth, 0, *io];
                self.phase = Phase::Public;
                let pk = self.secret.public_key().to_encoded_point(false);
                let mut wire = [0; 64];
                wire[..32].copy_from_slice(&reverse(self.ax));
                wire[32..].copy_from_slice(&reverse::<32>(pk.y()?.as_slice().try_into().ok()?));
                Some(send(0x0c, &wire))
            }
            (Phase::Public, [0x0c, coords @ ..]) if coords.len() == 64 => {
                let x = reverse::<32>(coords[..32].try_into().ok()?);
                let y = reverse::<32>(coords[32..].try_into().ok()?);
                // The Bluetooth debug public key is never accepted for an authenticated bond.
                const DEBUG_X: [u8; 32] = [
                    0x20, 0xb0, 0x03, 0xd2, 0xf2, 0x97, 0xbe, 0x2c, 0x5e, 0x2c, 0x83, 0xa7, 0xe9,
                    0xf9, 0xa5, 0xb9, 0xef, 0xf4, 0x91, 0x11, 0xac, 0xf4, 0xfd, 0xdb, 0xcc, 0x03,
                    0x01, 0x48, 0x0e, 0x35, 0x9d, 0xe6,
                ];
                if x == self.ax || x == DEBUG_X {
                    return None;
                }
                let mut sec1 = [4; 65];
                sec1[1..33].copy_from_slice(&x);
                sec1[33..].copy_from_slice(&y);
                let peer = PublicKey::from_sec1_bytes(&sec1).ok()?;
                let shared =
                    p256::ecdh::diffie_hellman(self.secret.to_nonzero_scalar(), peer.as_affine());
                // Retain only the f5 intermediate until the peer nonce is available.
                self.ea = mac(
                    &0x6c888391aaf5a53860370bdb5a6083beu128.to_be_bytes(),
                    &[shared.raw_secret_bytes()],
                );
                self.bx = x;
                self.phase = Phase::Confirm;
                Some(Output::Wait)
            }
            (Phase::Confirm, [3, body @ ..]) if body.len() == 16 => {
                self.confirm = reverse(body.try_into().ok()?);
                self.phase = Phase::Random;
                Some(send(4, &reverse(self.na)))
            }
            (Phase::Random, [4, body @ ..]) if body.len() == 16 => {
                let nb = reverse::<16>(body.try_into().ok()?);
                if !bool::from(mac(&nb, &[&self.bx, &self.ax, &[0]]).ct_eq(&self.confirm)) {
                    return None;
                }
                let key = |counter: u8| {
                    mac(
                        &self.ea,
                        &[
                            &[counter],
                            b"btle",
                            &self.na,
                            &nb,
                            &self.local,
                            &self.remote,
                            &[1, 0],
                        ],
                    )
                };
                let mut mk = key(0);
                self.ltk = reverse(key(1));
                self.ea = mac(
                    &mk,
                    &[
                        &self.na,
                        &nb,
                        &[0; 16],
                        &[REQUEST[3], 0, REQUEST[1]],
                        &self.local,
                        &self.remote,
                    ],
                );
                self.eb = mac(
                    &mk,
                    &[
                        &nb,
                        &self.na,
                        &[0; 16],
                        &self.peer_io,
                        &self.remote,
                        &self.local,
                    ],
                );
                mk.zeroize();
                let g2 = mac(&self.na, &[&self.ax, &self.bx, &nb]);
                self.phase = Phase::Compare;
                Some(Output::Compare(
                    u32::from_be_bytes(g2[12..].try_into().ok()?) % 1_000_000,
                ))
            }
            (Phase::Check, [0x0d, body @ ..])
                if body.len() == 16 && bool::from(reverse(self.eb).as_slice().ct_eq(body)) =>
            {
                self.phase = Phase::Done;
                Some(Output::Encrypt(self.ltk))
            }
            _ => None,
        }
    }
    // ------------------------=
    // FUNC: approve
    // DESC: Emits the local DHKey check only after the user confirms the displayed number.
    // ------------------=
    pub fn approve(&mut self) -> Option<Output> {
        if self.phase != Phase::Compare {
            return None;
        }
        self.phase = Phase::Check;
        Some(send(0x0d, &reverse(self.ea)))
    }
}
impl Drop for Pairing {
    // ------------------------=
    // FUNC: drop
    // DESC: Clears transient session secrets when pairing succeeds, fails, or times out.
    // ------------------=
    fn drop(&mut self) {
        self.na.zeroize();
        self.ea.zeroize();
        self.eb.zeroize();
        self.ltk.zeroize();
    }
}
