//! Independent LESC numeric-comparison transcript using Core Vol 2 Part G data set 2.
//! Expected transcript values were calculated with OpenSSL CMAC.
use super::*;
pub(super) const SEED: [u8; 48] = [
    6, 165, 22, 105, 60, 154, 163, 26, 96, 132, 84, 93, 12, 93, 182, 65, 180, 133, 114, 185, 114,
    3, 221, 255, 183, 172, 115, 247, 208, 69, 118, 99, 0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12,
    13, 14, 15,
];
const LOCAL: Address = [1, 2, 3, 4, 5, 6];
const PEER: Address = [6, 5, 4, 3, 2, 1];
const PEER_PUBLIC: [u8; 65] = [
    12, 204, 0, 101, 225, 245, 108, 13, 207, 236, 150, 71, 32, 102, 201, 219, 132, 129, 117, 168,
    77, 192, 223, 199, 157, 27, 63, 61, 242, 63, 228, 101, 244, 121, 178, 236, 216, 202, 85, 161,
    168, 67, 77, 107, 202, 16, 176, 194, 1, 194, 51, 78, 22, 36, 196, 239, 238, 153, 216, 187, 188,
    72, 208, 1, 2,
];
const CONFIRM: [u8; 17] = [
    3, 225, 66, 88, 113, 109, 35, 25, 103, 13, 229, 33, 136, 90, 192, 45, 166,
];
const RANDOM: [u8; 17] = [
    4, 31, 30, 29, 28, 27, 26, 25, 24, 23, 22, 21, 20, 19, 18, 17, 16,
];
const PEER_CHECK: [u8; 17] = [
    13, 93, 31, 106, 140, 128, 10, 255, 125, 26, 152, 68, 172, 133, 22, 130, 86,
];
const CHECK: [u8; 17] = [
    13, 163, 239, 218, 92, 205, 87, 3, 173, 7, 225, 8, 203, 96, 57, 8, 144,
];
const LTK: [u8; 16] = [
    45, 250, 16, 11, 108, 177, 2, 113, 127, 18, 139, 180, 179, 160, 29, 203,
];
// ------------------------=
// FUNC: exchange_transcript
// DESC: Checks the public protocol transcript through comparison and independent peer authentication.
// ------------------=
#[test]
fn exchange_transcript() {
    for valid in [true, false] {
        let (mut sm, _) =
            infinity_bluetooth::Pairing::start(&SEED, [0, 6, 5, 4, 3, 2, 1], [0, 1, 2, 3, 4, 5, 6])
                .unwrap();
        assert!(sm.approve().is_none());
        sm.receive(&[2, 1, 0, 13, 16, 0, 0]).unwrap();
        sm.receive(&PEER_PUBLIC).unwrap();
        sm.receive(&CONFIRM).unwrap();
        assert!(matches!(
            sm.receive(&RANDOM),
            Some(infinity_bluetooth::Output::Compare(822720))
        ));
        let infinity_bluetooth::Output::Send { bytes, len } = sm.approve().unwrap() else {
            panic!()
        };
        assert_eq!(&bytes[..len], CHECK);
        let mut check = PEER_CHECK;
        if !valid {
            check[1] ^= 1;
        }
        match sm.receive(&check) {
            Some(infinity_bluetooth::Output::Encrypt(key)) => {
                assert!(valid);
                assert_eq!(key, LTK);
            }
            None => assert!(!valid),
            _ => panic!(),
        }
    }
}

std::thread_local! {
    static RECORD: std::cell::RefCell<Option<Vec<u8>>> = const { std::cell::RefCell::new(None) };
}
// ------------------------=
// FUNC: seed_for_test
// DESC: Supplies the published transcript seed only in an explicitly initialized test fixture.
// ------------------=
pub(super) fn seed_for_test(out: &mut [u8]) -> bool {
    if out.len() != SEED.len() || !RECORD.with(|r| r.borrow().is_some()) {
        return false;
    }
    out.copy_from_slice(&SEED);
    true
}
// ------------------------=
// FUNC: store_for_test
// DESC: Simulates a durable record across independent controller instances in this test thread.
// ------------------=
pub(super) fn store_for_test(local: Address, bytes: &mut [u8], save: bool) -> Result<usize, ()> {
    if local != LOCAL {
        return Err(());
    }
    RECORD.with(|r| {
        let mut state = r.borrow_mut();
        let data = state.as_mut().ok_or(())?;
        if save {
            *data = bytes.to_vec();
        } else {
            bytes.get_mut(..data.len()).ok_or(())?.copy_from_slice(data);
        }
        Ok(data.len())
    })
}
// ------------------------=
// FUNC: restored_host
// DESC: Boots a fresh management instance against the same radio and test store.
// ------------------=
fn restored_host() -> Host {
    let mut host = Host::new();
    host.local = LOCAL;
    host.bonds_ready = host.bonds(false);
    assert!(host.bonds_ready);
    host.ready(b"");
    host.acl_limit = 27;
    host
}
// ------------------------=
// FUNC: authenticated_device_lifecycle
// DESC: Exercises desktop management requests, authenticated key installation and durable forget.
// ------------------=
#[test]
fn authenticated_device_lifecycle() {
    RECORD.with(|r| *r.borrow_mut() = Some(Vec::new()));
    let mut h = restored_host();
    h.reports(&[1, 0, 0, 6, 5, 4, 3, 2, 1, 0, 200]);
    assert_eq!(h.peers[0].addr, PEER);
    h.request(2, 0);
    let connected = [
        62, 19, 1, 0, 23, 0, 0, 0, 6, 5, 4, 3, 2, 1, 24, 0, 0, 0, 200, 0, 0,
    ];
    h.event(&connected, 1);
    for msg in [
        &[2, 1, 0, 13, 16, 0, 0][..],
        &PEER_PUBLIC,
        &CONFIRM,
        &RANDOM,
    ] {
        h.tx_end = 0; // The test peer has consumed the preceding outbound SDU.
        let mut frame = vec![23, 32, (msg.len() + 4) as u8, 0, msg.len() as u8, 0, 6, 0];
        frame.extend_from_slice(msg);
        assert!(h.receive_smp(&frame));
    }
    assert!(h.prompt == Prompt::Number(822720));
    h.request(6, 2);
    assert_eq!(&h.smp_tx[4..h.tx_end], CHECK);
    let mut frame = vec![23, 32, 21, 0, 17, 0, 6, 0];
    frame.extend_from_slice(&PEER_CHECK);
    assert!(h.receive_smp(&frame));
    assert_eq!(h.pending_key, Some(LTK));
    assert!(restored_host().count == 0);
    let encrypted = [8, 4, 0, 23, 0, 1];
    h.event(&encrypted, 3);
    assert!(h.peers[0].encrypted);
    let mut fresh = restored_host();
    assert_eq!(fresh.peers[0].key, Some(LTK));
    fresh.request(3, 4);
    fresh.event(&connected, 5);
    let command = &fresh.commands[fresh.queued - 1];
    assert_eq!(&command.data[..2], &[0x19, 0x20]);
    assert_eq!(&command.data[15..31], &LTK);
    fresh.event(&encrypted, 6);
    assert!(fresh.peers[0].encrypted);
    fresh.request(4, 7);
    fresh.event(&[5, 4, 0, 23, 0, 19], 8);
    assert_eq!(fresh.peers[0].handle, NO_HANDLE);
    fresh.request(5, 9);
    assert!(fresh.prompt == Prompt::Forget);
    fresh.request(6, 10);
    assert_eq!(restored_host().count, 0);
}
