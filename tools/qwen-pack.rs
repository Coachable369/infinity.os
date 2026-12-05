use sha2::{Digest, Sha256};
use std::{
    fs::{self, File},
    io::{Read, Write},
    path::Path,
};
// ------------------------=
// FUNC: split
// DESC: Streams a large logical payload into FAT-safe shards and returns verified manifest metadata.
// ------------------=
fn split(source: &str, directory: &str, slot: u32) -> (u64, u32, [u8; 32]) {
    fs::create_dir_all(directory).unwrap();
    let mut source = File::open(source).unwrap();
    let mut buffer = vec![0; 1024 * 1024];
    let mut hash = Sha256::new();
    let mut crc = !0u32;
    let mut total = 0u64;
    let mut part = 0;
    loop {
        let path = Path::new(directory).join(format!("P{slot}-{part:03}.BIN"));
        let mut target = None;
        for _ in 0..512 {
            let count = source.read(&mut buffer).unwrap();
            if count == 0 {
                return (total, !crc, hash.finalize().into());
            }
            // read_exact-style filling preserves shard boundaries even after short OS reads.
            let mut count = count;
            while count < buffer.len() {
                let n = source.read(&mut buffer[count..]).unwrap();
                if n == 0 {
                    break;
                }
                count += n;
            }
            if target.is_none() {
                target = Some(File::create(&path).unwrap());
            }
            target
                .as_mut()
                .unwrap()
                .write_all(&buffer[..count])
                .unwrap();
            hash.update(&buffer[..count]);
            for byte in &buffer[..count] {
                crc ^= *byte as u32;
                for _ in 0..8 {
                    crc = (crc >> 1) ^ (0xedb88320 & 0u32.wrapping_sub(crc & 1));
                }
            }
            total += count as u64;
        }
        part += 1;
        assert!(part < 1000);
    }
}
// ------------------------=
// FUNC: main
// DESC: Builds immutable shard manifests without embedding large payloads in executable code.
// ------------------=
fn main() {
    let args: Vec<_> = std::env::args().collect();
    if args[1] == "hermes" {
        let (length, _, digest) = split(&args[2], &args[3], 4);
        assert_eq!(length, 2_019_373_888);
        assert_eq!(
            digest,
            [
                0x91, 0x77, 0x6f, 0xe0, 0xf6, 0xcd, 0x74, 0x83, 0xd9, 0xd5, 0xe0, 0x61, 0x62, 0xfd,
                0xd1, 0xf8, 0xf0, 0x26, 0x2c, 0x15, 0xce, 0xd2, 0x69, 0x79, 0x1b, 0x4d, 0x96, 0xa6,
                0x55, 0xe8, 0xa5, 0xa2
            ]
        );
    } else if args[1] == "bonsai" {
        let (length, _, digest) = split(&args[2], &args[3], 3);
        assert_eq!(length, 7_206_168_928);
        assert_eq!(
            digest,
            [
                0x39, 0x07, 0xdc, 0x16, 0x58, 0xdb, 0x1f, 0x78, 0xa9, 0x82, 0x6b, 0xf8, 0xd5, 0xbc,
                0xb8, 0xdc, 0x65, 0xdb, 0x0d, 0x46, 0x63, 0x88, 0x93, 0x7a, 0xf5, 0x7f, 0x22, 0x94,
                0xfa, 0xe6, 0x2e, 0xc1
            ]
        );
    } else {
        assert_eq!(args[1], "install");
        // Match payload_cache.h and the existing 1536 MiB installed-kernel
        // layout ceiling. Check both inputs before creating any payload output.
        for (path, maximum) in [(&args[2], 32u64 * 1024 * 1024 * 1024),
                                (&args[3], 1536u64 * 1024 * 1024)] {
            let length = fs::metadata(path).unwrap().len();
            assert!(length > 0 && length <= maximum, "installer payload exceeds boot capacity");
        }
        let mut manifest = File::create(&args[5]).unwrap();
        for (slot, name, path) in [(0, "ESP_IMAGE", &args[2]), (1, "KERNEL_IMAGE", &args[3])] {
            let (length, crc, digest) = split(path, &args[4], slot);
            writeln!(manifest,"const {name}: Image = Image {{ bytes: &[], length: {length}, crc: {crc}, slot: {slot}, sha256: {digest:?} }};").unwrap();
        }
    }
}
