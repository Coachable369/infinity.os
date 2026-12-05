use sha2::{Digest, Sha256};
use std::{
    io::Read,
    process::{Command, Stdio},
};
// ------------------------=
// FUNC: assert_absent
// DESC: Rejects unexpected payload files without buffering obsolete multi-gigabyte model shards.
// ------------------=
fn assert_absent(image: &str, name: &str) {
    let status = Command::new("mtype")
        .args(["-i", image, &format!("::/EFI/INFINITY/PAYLOAD/{name}")])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .unwrap();
    assert!(!status.success(), "unexpected payload: {name}");
}
// ------------------------=
// FUNC: main
// DESC: Verifies extracted EFI and pinned Bonsai bytes; no secondary flag accepts Hermes-only media.
// ------------------=
fn main() {
    let image = std::env::args()
        .nth(1)
        .expect("ESP image, or disk.raw@@1048576");
    let options: Vec<_> = std::env::args().skip(2).collect();
    assert!(options.is_empty() || options == ["--bonsai"], "expected only --bonsai");
    let bonsai = !options.is_empty();
    let mut loaders = 0;
    for (arch, name, machine) in [("aarch64", "BOOTAA64.EFI", 0xaa64u16),
                                  ("x86_64", "BOOTX64.EFI", 0x8664u16)] {
        let boot = Command::new("mtype")
            .args(["-i", &image, &format!("::/EFI/BOOT/{name}")])
            .output().unwrap();
        if !boot.status.success() { continue; }
        loaders += 1;
        assert_eq!(boot.stdout, std::fs::read(format!("build/{arch}/{name}")).unwrap());
        let pe = u32::from_le_bytes(boot.stdout[60..64].try_into().unwrap()) as usize;
        assert_eq!(&boot.stdout[pe..pe + 4], b"PE\0\0");
        assert_eq!(u16::from_le_bytes(boot.stdout[pe + 4..pe + 6].try_into().unwrap()), machine);
    }
    assert_eq!(loaders, 1);
    let mut buffer = [0u8; 65536];
    for part in 0..10 {
        assert_absent(&image, &format!("P2-{part:03}.BIN"));
    }
    if bonsai {
        let mut digest = Sha256::new();
        let mut total = 0u64;
        for part in 0..14 {
            let path = format!("::/EFI/INFINITY/PAYLOAD/P3-{part:03}.BIN");
            let mut child = Command::new("mtype")
                .args(["-i", &image, &path])
                .stdout(Stdio::piped())
                .spawn()
                .unwrap();
            let mut output = child.stdout.take().unwrap();
            let mut length = 0;
            loop {
                let count = output.read(&mut buffer).unwrap();
                if count == 0 {
                    break;
                }
                length += count as u64;
                digest.update(&buffer[..count]);
            }
            assert!(child.wait().unwrap().success());
            assert_eq!(length, if part < 13 { 536_870_912 } else { 226_847_072 });
            total += length;
        }
        assert_eq!(total, 7_206_168_928);
        assert_eq!(
            digest.finalize().as_slice(),
            [
                0x39, 0x07, 0xdc, 0x16, 0x58, 0xdb, 0x1f, 0x78, 0xa9, 0x82, 0x6b, 0xf8, 0xd5, 0xbc,
                0xb8, 0xdc, 0x65, 0xdb, 0x0d, 0x46, 0x63, 0x88, 0x93, 0x7a, 0xf5, 0x7f, 0x22, 0x94,
                0xfa, 0xe6, 0x2e, 0xc1
            ]
        );
        assert_absent(&image, "P3-014.BIN");
        assert_absent(&image, "MINISTRAL-LICENSE.txt");
        for (name, source) in [
            ("BONSAI-LICENSE.txt", "docs/licenses/Bonsai-Apache-2.0.txt"),
            ("BONSAI-NOTICE.txt", "docs/licenses/Bonsai-NOTICE.txt"),
            ("UNICODE-TOKENIZER-LICENSE.txt", "docs/licenses/Unicode-Tokenizer-LICENSE.txt"),
        ] {
            let license = Command::new("mtype")
                .args(["-i", &image, &format!("::/EFI/INFINITY/PAYLOAD/{name}")])
                .output()
                .unwrap();
            assert!(license.status.success());
            assert_eq!(license.stdout, std::fs::read(source).unwrap());
        }
    } else {
        assert_absent(&image, "P3-000.BIN");
    }
}
