//! BCM4388 PCIe firmware handoff and converged IPC ring ABI.
//! Register and descriptor layout reference: Linux drivers/bluetooth/hci_bcm4377.c.
//! The platform owns coherent mappings and must retain them until reset or quiescence.

/// Device addresses supplied by the platform DMA mapper. Never substitute CPU pointers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Mapping {
    pub iova: u64,
    pub bytes: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    Mapping,
    ControllerState,
    Ring,
    Full,
    Transport,
    Timeout,
}

impl Mapping {
    // ------------------------=
    // FUNC: physical_window
    // DESC: Validates the complete byte range against the controller's 32-bit DMA aperture.
    // ------------------=
    fn physical_window(self, required: usize) -> Result<u32, Error> {
        if required == 0
            || required > self.bytes
            || self.iova >= 0xffff_fe00
            || required as u64 > 0xffff_fe00 - self.iova
        {
            return Err(Error::Mapping);
        }
        Ok(self.iova as u32)
    }
}

/// Register operations on enabled PCI BARs. Writes must preserve PCI ordering.
pub trait Registers {
    // ------------------------=
    // FUNC: read
    // DESC: Reads a little-endian 32-bit register on the specified BAR.
    // ------------------=
    fn read(&mut self, bar: u8, offset: u32) -> Result<u32, Error>;
    // ------------------------=
    // FUNC: write
    // DESC: Writes a little-endian 32-bit register on the specified BAR.
    // ------------------=
    fn write(&mut self, bar: u8, offset: u32, value: u32) -> Result<(), Error>;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Boot {
    Firmware,
    Runtime,
    Context,
    Ready,
    Failed,
}

impl Boot {
    // ------------------------=
    // FUNC: load
    // DESC: Gives a reset controller a mapped board-specific firmware image and rings its boot doorbell.
    // ------------------=
    pub fn load(io: &mut impl Registers, firmware: Mapping, length: usize) -> Result<Self, Error> {
        let address = firmware.physical_window(length)?;
        if io.read(2, 0x400454)? != 0 || io.read(2, 0x40045c)? != 0 {
            return Err(Error::ControllerState);
        }
        for (bar, offset, value) in [
            (0, 0x590, 0),
            (0, 0x594, 0),
            (0, 0x598, 0xffff_fe00),
            (2, 0x400478, address),
            (2, 0x40047c, 0),
            (2, 0x400480, length as u32),
            (0, 0x140, 0),
        ] {
            io.write(bar, offset, value)?;
        }
        Ok(Self::Firmware)
    }

    // ------------------------=
    // FUNC: advance
    // DESC: Advances at most one acknowledged boot transition without blocking desktop input.
    // ------------------=
    pub fn advance(
        &mut self,
        io: &mut impl Registers,
        context: Mapping,
        expired: bool,
    ) -> Result<bool, Error> {
        if *self == Self::Ready {
            return Ok(true);
        }
        let stage = core::mem::replace(self, Self::Failed);
        if expired {
            return Err(Error::Timeout);
        }
        *self = match stage {
            Self::Firmware => match io.read(2, 0x400454)? {
                0 | 1 => stage,
                2 => {
                    io.write(0, 0x144, 1)?;
                    Self::Runtime
                }
                _ => return Err(Error::ControllerState),
            },
            Self::Runtime => match io.read(2, 0x40045c)? {
                0 => stage,
                1 => {
                    let address = context.physical_window(0x68)?;
                    for (bar, offset, value) in [
                        (2, 0x400494, 0),
                        (2, 0x400498, 0),
                        (2, 0x40049c, 0xffff_fe00),
                        (2, 0x40048c, address),
                        (2, 0x400450, 0),
                        (0, 0x144, 2),
                    ] {
                        io.write(bar, offset, value)?;
                    }
                    Self::Context
                }
                _ => return Err(Error::ControllerState),
            },
            Self::Context => match io.read(2, 0x40045c)? {
                1 => stage,
                2 => Self::Ready,
                _ => return Err(Error::ControllerState),
            },
            _ => return Err(Error::ControllerState),
        };
        Ok(*self == Self::Ready)
    }
}

// ------------------------=
// FUNC: control_context
// DESC: Builds the initial DMA context linking the shared indices, control rings and peripheral info.
// ------------------=
pub fn control_context(
    indices: Mapping,
    peripheral: Mapping,
    transfers: Mapping,
    completions: Mapping,
) -> Result<[u8; 104], Error> {
    let indices = indices.physical_window(60)? as u64;
    let peripheral = peripheral.physical_window(32)? as u64;
    let transfers = transfers.physical_window(128 * (16 + 52))? as u64;
    let completions = completions.physical_window(32 * 16)? as u64;
    let mut c = [0; 104];
    c[..8].copy_from_slice(&[1, 0, 104, 0, 2, 0, 0, 0]);
    for (offset, address) in [
        (8, peripheral),
        (16, indices),
        (24, indices + 42),
        (32, indices + 12),
        (40, indices + 24),
        (52, completions),
        (60, transfers),
    ] {
        c[offset..offset + 8].copy_from_slice(&address.to_le_bytes());
    }
    c[48..52].copy_from_slice(&[6, 0, 9, 0]);
    c[68..76].copy_from_slice(&[128, 0, 32, 0, 0, 0, 255, 255]);
    c[81] = 13;
    Ok(c)
}

/// Returns the next producer index and prepares the descriptor before publishing it to hardware.
// ------------------------=
// FUNC: enqueue
// DESC: Writes inline or pre-mapped transfer data while reserving one slot to distinguish full from empty.
// ------------------=
pub fn enqueue(
    slot: &mut [u8],
    entries: u16,
    footer: usize,
    head: u16,
    tail: u16,
    msg_id: u16,
    payload: &[u8],
    mapped: Option<(Mapping, &mut [u8])>,
) -> Result<u16, Error> {
    if entries < 2
        || head >= entries
        || tail >= entries
        || footer > 1020
        || footer % 4 != 0
        || slot.len() != 16 + footer
        || payload.is_empty()
        || payload.len() > u16::MAX as usize
    {
        return Err(Error::Ring);
    }
    let next = (head + 1) % entries;
    if next == tail {
        return Err(Error::Full);
    }

    let address = if payload.len() > footer {
        let (mapping, buffer) = mapped.ok_or(Error::Mapping)?;
        let address = mapping.physical_window(payload.len())?;
        buffer
            .get_mut(..payload.len())
            .ok_or(Error::Mapping)?
            .copy_from_slice(payload);
        Some(address)
    } else {
        None
    };
    slot.fill(0);
    slot[1..3].copy_from_slice(&(payload.len() as u16).to_le_bytes());
    slot[12..14].copy_from_slice(&msg_id.to_le_bytes());
    if let Some(address) = address {
        slot[0] = 1;
        slot[4..12].copy_from_slice(&(address as u64).to_le_bytes());
    } else {
        slot[0] = 2;
        slot[16..16 + payload.len()].copy_from_slice(payload);
    }
    Ok(next)
}

/// A decoded, bounded view of one HCI/ACL completion. The caller owns tail publication.
#[derive(Debug, PartialEq, Eq)]
pub enum Completion<'a> {
    Ack { transfer: u16, token: u16 },
    Event(&'a [u8]),
    Acl(&'a [u8]),
}
// ------------------------=
// FUNC: completion
// DESC: Routes the device entry to its permitted ring and validates mapped buffer generation and extent.
// ------------------=
pub fn completion<'a>(
    queue: u16,
    slot: &'a [u8],
    generation: u8,
    pool: &'a [u8],
    stride: usize,
) -> Result<Completion<'a>, Error> {
    if slot.len() < 16 {
        return Err(Error::Ring);
    }
    let transfer = u16::from_le_bytes([slot[2], slot[3]]);
    let token = u16::from_le_bytes([slot[4], slot[5]]);
    let len = u32::from_le_bytes(slot[6..10].try_into().unwrap()) as usize;
    let id = (token & 255) as usize;
    match (queue, transfer) {
        (0, 0) | (1, 1) | (1, 5) if token >> 8 == generation as u16 && id < 128 => {
            Ok(Completion::Ack { transfer, token })
        }
        (2, 6) if slot[0] & 1 != 0 => {
            if token >> 8 != generation as u16 || id >= 128 || len > stride {
                return Err(Error::Ring);
            }
            let offset = id.checked_mul(stride).ok_or(Error::Mapping)?;
            let end = offset.checked_add(len).ok_or(Error::Mapping)?;
            Ok(Completion::Acl(
                pool.get(offset..end).ok_or(Error::Mapping)?,
            ))
        }
        (2, 2) | (2, 6) => {
            let p = slot
                .get(16..)
                .and_then(|p| p.get(..len))
                .ok_or(Error::Ring)?;
            Ok(if transfer == 2 {
                Completion::Event(p)
            } else {
                Completion::Acl(p)
            })
        }
        _ => Err(Error::Ring),
    }
}
