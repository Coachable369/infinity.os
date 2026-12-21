//! Controller-scoped bond records, accessible only through the native service.
use super::{
    object::{ObjectError, ObjectId, ObjectType, Space},
    BlockDevice,
};
pub(super) const OWNER: ObjectId = ObjectId(*b"InfinityBT000001");
pub(super) const NAME: &[u8] = b"@bluetooth-bonds";
// ------------------------=
// FUNC: access
// DESC: Reads or atomically replaces protected bond data for exactly one local radio.
// ------------------=
#[cfg(target_os = "none")]
pub(crate) fn access(
    controller: [u8; 6],
    bytes: &mut [u8],
    save: bool,
) -> Result<usize, ObjectError> {
    super::with_store(|store| bond_record(store, controller, bytes, save))
}
// ------------------------=
// FUNC: bond_record
// DESC: Applies one protected controller record operation to the mounted native object store.
// ------------------=
pub(crate) fn bond_record<D: BlockDevice>(
    store: &mut super::object::ObjectStore<D>,
    controller: [u8; 6],
    bytes: &mut [u8],
    save: bool,
) -> Result<usize, ObjectError> {
    let mut path = *b"/system/security/bluetooth/000000000000";
    for (dst, b) in path[27..].chunks_exact_mut(2).zip(controller) {
        dst[0] = b"0123456789abcdef"[(b >> 4) as usize];
        dst[1] = b"0123456789abcdef"[(b & 15) as usize];
    }
    match store.resolve(&path) {
        Ok(id) => {
            store.check_bluetooth_record(id)?;
            if save {
                store.replace_state(id, bytes).map(|_| bytes.len())
            } else {
                store.read_bluetooth_record(id, bytes)
            }
        }
        Err(ObjectError::NamespaceNotFound) if save => store
            .create_owned_attached(
                NAME,
                ObjectType::Metadata,
                Space::System,
                bytes,
                &path,
                OWNER,
            )
            .map(|_| bytes.len()),
        Err(ObjectError::NamespaceNotFound) => Ok(0),
        Err(e) => Err(e),
    }
}
