use infinity_bluetooth::bcm4388::{control_context, enqueue, Boot, Error, Mapping, Registers};
#[derive(Default)]
struct Controller {
    boot: u32,
    runtime: u32,
    writes: Vec<(u8, u32, u32)>,
}
impl Registers for Controller {
    // ------------------------=
    // FUNC: read
    // DESC: Supplies independent device bootstage and RTI status registers.
    // ------------------=
    fn read(&mut self, bar: u8, offset: u32) -> Result<u32, Error> {
        match (bar, offset) {
            (2, 0x400454) => Ok(self.boot),
            (2, 0x40045c) => Ok(self.runtime),
            _ => Err(Error::Transport),
        }
    }
    // ------------------------=
    // FUNC: write
    // DESC: Records posted configuration and doorbell transactions.
    // ------------------=
    fn write(&mut self, bar: u8, offset: u32, value: u32) -> Result<(), Error> {
        self.writes.push((bar, offset, value));
        Ok(())
    }
}
// ------------------------=
// FUNC: region
// DESC: Describes a mapped test allocation in the device address space.
// ------------------=
fn region(iova: u64, bytes: usize) -> Mapping {
    Mapping { iova, bytes }
}
// ------------------------=
// FUNC: firmware_boot
// DESC: Exercises firmware submission, slow acknowledgements, timeout and context activation.
// ------------------=
#[test]
fn firmware_boot() {
    let mut dev = Controller::default();
    let ctx = region(0x3000, 104);
    assert_eq!(
        Boot::load(&mut dev, region(0xffff_fdff, 2), 2),
        Err(Error::Mapping)
    );
    assert!(dev.writes.is_empty());
    let mut state = Boot::load(&mut dev, region(0x8000, 4096), 1000).unwrap();
    assert_eq!(
        &dev.writes[3..],
        &[
            (2, 0x400478, 0x8000),
            (2, 0x40047c, 0),
            (2, 0x400480, 1000),
            (0, 0x140, 0)
        ]
    );
    assert!(!state.advance(&mut dev, ctx, false).unwrap());
    let mut expired = state;
    assert_eq!(expired.advance(&mut dev, ctx, true), Err(Error::Timeout));
    assert_eq!(expired, Boot::Failed);
    dev.boot = 2;
    assert!(!state.advance(&mut dev, ctx, false).unwrap());
    assert_eq!(dev.writes.last(), Some(&(0, 0x144, 1)));
    dev.runtime = 1;
    assert!(!state.advance(&mut dev, ctx, false).unwrap());
    assert_eq!(
        &dev.writes[dev.writes.len() - 3..],
        &[(2, 0x40048c, 0x3000), (2, 0x400450, 0), (0, 0x144, 2)]
    );
    dev.runtime = 2;
    assert!(state.advance(&mut dev, ctx, false).unwrap());
}
// ------------------------=
// FUNC: ring_buffers
// DESC: Checks exact DMA context offsets and wrapped transfer descriptors for both payload modes.
// ------------------=
#[test]
fn ring_buffers() {
    let c = control_context(
        region(0x1000, 60),
        region(0x2000, 32),
        region(0x4000, 128 * 68),
        region(0x8000, 512),
    )
    .unwrap();
    for (at, value) in [
        (8, 0x2000u64),
        (16, 0x1000),
        (24, 0x102a),
        (32, 0x100c),
        (40, 0x1018),
        (52, 0x8000),
        (60, 0x4000),
    ] {
        assert_eq!(&c[at..at + 8], &value.to_le_bytes());
    }
    assert_eq!(c[81], 13);
    let mut ring = [0; 60];
    let mut mapped = [0; 8];
    assert_eq!(
        enqueue(&mut ring[40..60], 3, 4, 2, 1, 0x103, &[1, 2, 3], None),
        Ok(0)
    );
    assert_eq!(&ring[40..44], &[2, 3, 0, 0]);
    assert_eq!(&ring[56..59], &[1, 2, 3]);
    let before = ring;
    assert_eq!(
        enqueue(&mut ring[..20], 3, 4, 0, 1, 7, &[1], None),
        Err(Error::Full)
    );
    assert_eq!(ring, before);
    assert_eq!(
        enqueue(
            &mut ring[20..40],
            3,
            4,
            1,
            0,
            0x104,
            b"hello",
            Some((region(0x4000, 8), &mut mapped))
        ),
        Ok(2)
    );
    assert_eq!(&mapped[..5], b"hello");
    assert_eq!(ring[20], 1);
    assert_eq!(&ring[24..32], &0x4000u64.to_le_bytes());
}
// ------------------------=
// FUNC: receive_buffers
// DESC: Checks inline events, mapped ACL ownership, length bounds and completion routing.
// ------------------=
#[test]
fn receive_buffers() {
    use infinity_bluetooth::bcm4388::{completion, Completion};
    let mut entry = [0u8; 24];
    entry[2] = 2;
    entry[6] = 3;
    entry[16..19].copy_from_slice(&[14, 1, 0]);
    assert_eq!(
        completion(2, &entry, 4, &[], 0),
        Ok(Completion::Event(&[14, 1, 0]))
    );
    entry[6] = 9;
    assert_eq!(completion(2, &entry, 4, &[], 0), Err(Error::Ring));
    entry[0] = 1;
    entry[2] = 6;
    entry[4] = 1;
    entry[5] = 4;
    entry[6] = 3;
    assert_eq!(
        completion(2, &entry, 4, b"...abc", 3),
        Ok(Completion::Acl(b"abc"))
    );
    assert_eq!(completion(2, &entry, 5, b"...abc", 3), Err(Error::Ring));
    assert_eq!(completion(2, &entry, 4, b"...ab", 3), Err(Error::Mapping));
    assert_eq!(completion(1, &entry, 4, b"...abc", 3), Err(Error::Ring));
}
