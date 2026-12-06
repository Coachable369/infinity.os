//! Versioned SPSC handoff for button edges; motion remains on the existing path.
use core::sync::atomic::{AtomicU32,AtomicU8,Ordering};
pub const MAGIC:u32=0x50455131;
#[repr(C)]
pub struct Queue {write:AtomicU32,read:AtomicU32,overflow:AtomicU32,latest:AtomicU8,padding:[u8;3],buttons:[u8;64]}
impl Queue {
    // ------------------------=
    // FUNC: pop
    // DESC: Consumes one published button transition; after bounded overflow resynchronizes the final state to avoid stuck buttons.
    // ------------------=
    /// Safety: one native consumer, with a producer obeying the versioned SPSC publication contract.
    pub unsafe fn pop(queue:*const Self)->Option<u8> {
        let write=(*queue).write.load(Ordering::Acquire);let read=(*queue).read.load(Ordering::Relaxed);
        if write!=read {
            let buttons=core::ptr::read_volatile(core::ptr::addr_of!((*queue).buttons).cast::<u8>().add(read as usize%64));
            (*queue).read.store(read.wrapping_add(1),Ordering::Release);Some(buttons)
        } else if (*queue).overflow.swap(0,Ordering::AcqRel)!=0 {Some((*queue).latest.load(Ordering::Acquire))}else{None}
    }
}
const _:()=assert!(core::mem::size_of::<Queue>()==80);
