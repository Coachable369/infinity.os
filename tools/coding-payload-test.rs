//! Behavioral native FAT model-reader checks, independent of a host filesystem bridge.
#![allow(dead_code)]
trait BlockDevice {
    // ------------------------=
    // FUNC: block_count
    // DESC: Returns the fixture device's sector extent.
    // ------------------=
    fn block_count(&self)->u64;
    // ------------------------=
    // FUNC: read_sector
    // DESC: Reads one actual fixture sector.
    // ------------------=
    fn read_sector(&mut self,lba:u64,out:&mut[u8;512])->bool;
    // ------------------------=
    // FUNC: write_sector
    // DESC: Tracks forbidden writes in the read-only acceptance fixture.
    // ------------------=
    fn write_sector(&mut self,lba:u64,input:&[u8;512])->bool;
    // ------------------------=
    // FUNC: flush
    // DESC: Tracks unexpected persistence requests.
    // ------------------=
    fn flush(&mut self)->bool;
    // ------------------------=
    // FUNC: read_blocks
    // DESC: Preserves the production sector fallback for bounded bulk reads.
    // ------------------=
    fn read_blocks(&mut self,lba:u64,out:&mut[u8])->bool {
        if out.len()%512!=0{return false;}
        for (i,bytes) in out.chunks_exact_mut(512).enumerate() {
            if !self.read_sector(lba+i as u64,bytes.try_into().unwrap()){return false;}
        }
        true
    }
}
#[path="../kernel/storage/coding_payload.rs"] mod coding_payload;
