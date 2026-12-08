//! Read-only, sequential access to the two pinned coding-model payload slots.
//! Uses the mounted native disk; no host filesystem, firmware file lifetime, or writes.
use super::BlockDevice;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error { Bounds, Format, Io, Missing }
#[derive(Clone, Copy)]
struct Volume { first:u64, sectors:u64, fat:u64, fat_sectors:u64, data:u64, cluster_sectors:u64, clusters:u64 }
pub struct Reader {
    volume:Volume, directory:u32, slot:u8, length:u64, offset:u64,
    cluster:u32, within:u64, file_remaining:u64,
    fat_sector:u64, fat_cache:[u8;512],
}
// ------------------------=
// FUNC: word
// DESC: Reads a bounded FAT header word.
// ------------------=
fn word(bytes:&[u8],at:usize)->u64 {u16::from_le_bytes(bytes[at..at+2].try_into().unwrap()) as u64}
// ------------------------=
// FUNC: dword
// DESC: Reads a bounded FAT header double word.
// ------------------=
fn dword(bytes:&[u8],at:usize)->u64 {u32::from_le_bytes(bytes[at..at+4].try_into().unwrap()) as u64}
impl Volume {
    // ------------------------=
    // FUNC: sector
    // DESC: Restricts every model-loader read to its validated ESP extent.
    // ------------------=
    fn sector<D:BlockDevice>(&self,disk:&mut D,relative:u64,out:&mut[u8;512])->Result<(),Error> {
        if relative>=self.sectors{return Err(Error::Bounds);}
        if !disk.read_sector(self.first+relative,out){return Err(Error::Io);} Ok(())
    }
    // ------------------------=
    // FUNC: cluster
    // DESC: Validates a FAT32 data cluster before computing its sector address.
    // ------------------=
    fn cluster(&self,value:u32)->Result<u64,Error> {
        let index=u64::from(value).checked_sub(2).ok_or(Error::Bounds)?;
        if index>=self.clusters{return Err(Error::Bounds);} Ok(self.data+index*self.cluster_sectors)
    }
    // ------------------------=
    // FUNC: next
    // DESC: Reads one bounded FAT link and rejects free, reserved and bad clusters.
    // ------------------=
    fn next<D:BlockDevice>(&self,disk:&mut D,cluster:u32)->Result<u32,Error> {
        self.cluster(cluster)?;let index=u64::from(cluster)*4;
        if index/512>=self.fat_sectors{return Err(Error::Bounds);}
        let mut sector=[0;512];self.sector(disk,self.fat+index/512,&mut sector)?;
        let next=(dword(&sector,(index%512)as usize)&0x0fffffff)as u32;
        if next>=0x0ffffff8{return Ok(0);} self.cluster(next)?;Ok(next)
    }
    // ------------------------=
    // FUNC: find
    // DESC: Resolves one exact short-name component with a finite directory-chain budget.
    // ------------------=
    fn find<D:BlockDevice>(&self,disk:&mut D,start:u32,name:&[u8;11],directory:bool)->Result<(u32,u64),Error> {
        let mut cluster=start;let mut sector=[0;512];
        for _ in 0..256 {
            let base=self.cluster(cluster)?;
            for at in 0..self.cluster_sectors {
                self.sector(disk,base+at,&mut sector)?;
                for entry in sector.chunks_exact(32) {
                    if entry[0]==0{return Err(Error::Missing);}
                    if entry[0]==0xe5 || entry[11]&8!=0 || &entry[..11]!=name {continue;}
                    if (entry[11]&16!=0)!=directory{return Err(Error::Format);}
                    let found=(word(entry,26)|(word(entry,20)<<16))as u32;
                    self.cluster(found)?;return Ok((found,dword(entry,28)));
                }
            }
            cluster=self.next(disk,cluster)?;if cluster==0{return Err(Error::Missing);}
        }
        Err(Error::Bounds)
    }
}
impl Reader {
    // ------------------------=
    // FUNC: open
    // DESC: Opens only Bonsai P3 or Qwen P6 from a validated mounted ESP, rejecting malformed geometry and shard lengths.
    // ------------------=
    pub fn open<D:BlockDevice>(disk:&mut D,first:u64,bytes:u64,slot:u8,length:u64)->Result<Self,Error> {
        if !matches!((slot,length),(3,7_206_168_928)|(6,4_683_073_536))
            || bytes%512!=0 || bytes==0 || bytes>32*1024*1024*1024
            || first.checked_add(bytes/512).is_none_or(|end|end>disk.block_count()) {return Err(Error::Bounds);}
        let mut header=[0;512];if !disk.read_sector(first,&mut header){return Err(Error::Io);}
        let cluster_sectors=u64::from(header[13]);let fat=word(&header,14);
        let fats=u64::from(header[16]);let fat_sectors=dword(&header,36);let sectors=dword(&header,32);
        if word(&header,11)!=512 || header[510..]!=[0x55,0xaa] || word(&header,17)!=0
            || word(&header,22)!=0 || word(&header,42)!=0 || word(&header,40)&0x80!=0
            || !cluster_sectors.is_power_of_two() || cluster_sectors>128 || fat==0
            || !(1..=2).contains(&fats) || fat_sectors==0 || sectors>bytes/512 {return Err(Error::Format);}
        let data=fat+fats*fat_sectors;if data>=sectors{return Err(Error::Bounds);}
        let clusters=(sectors-data)/cluster_sectors;
        if clusters<65525 || clusters+2>fat_sectors*128{return Err(Error::Format);}
        let volume=Volume{first,sectors,fat,fat_sectors,data,cluster_sectors,clusters};
        let (efi,_)=volume.find(disk,dword(&header,44)as u32,b"EFI        ",true)?;
        let (infinity,_)=volume.find(disk,efi,b"INFINITY   ",true)?;
        let (directory,_)=volume.find(disk,infinity,b"PAYLOAD    ",true)?;
        let mut result=Self{volume,directory,slot,length,offset:0,cluster:0,within:0,file_remaining:0,fat_sector:u64::MAX,fat_cache:[0;512]};
        result.open_shard(disk)?;Ok(result)
    }
    // ------------------------=
    // FUNC: open_shard
    // DESC: Resolves the next bounded 512 MiB shard and verifies its exact pinned-length contribution.
    // ------------------=
    fn open_shard<D:BlockDevice>(&mut self,disk:&mut D)->Result<(),Error> {
        let part=self.offset/536_870_912;if part>999 || self.offset>=self.length{return Err(Error::Bounds);}
        let mut name=*b"P0-000  BIN";name[1]=b'0'+self.slot;
        name[3]=b'0'+(part/100)as u8;name[4]=b'0'+(part/10%10)as u8;name[5]=b'0'+(part%10)as u8;
        let (cluster,size)=self.volume.find(disk,self.directory,&name,false)?;
        if size!=(self.length-self.offset).min(536_870_912){return Err(Error::Format);}
        self.cluster=cluster;self.within=0;self.file_remaining=size;Ok(())
    }
    // ------------------------=
    // FUNC: read
    // DESC: Reads at most 64 KiB sequentially, respecting noncontiguous FAT chains and exact model/shard endpoints without writing storage.
    // ------------------=
    pub fn read<D:BlockDevice>(&mut self,disk:&mut D,out:&mut[u8])->Result<(),Error> {
        if out.is_empty() || out.len()>65536 || self.offset.checked_add(out.len()as u64).is_none_or(|end|end>self.length){return Err(Error::Bounds);}
        let mut done=0;
        while done<out.len() {
            if self.file_remaining==0 {self.open_shard(disk)?;}
            let cluster_bytes=self.volume.cluster_sectors*512;
            if self.within==cluster_bytes {
                let index=u64::from(self.cluster)*4;let relative=self.volume.fat+index/512;
                if index/512>=self.volume.fat_sectors{return Err(Error::Bounds);}
                if relative!=self.fat_sector {self.volume.sector(disk,relative,&mut self.fat_cache)?;self.fat_sector=relative;}
                self.cluster=(dword(&self.fat_cache,(index%512)as usize)&0x0fffffff)as u32;
                self.volume.cluster(self.cluster)?;self.within=0;
            }
            let relative=self.volume.cluster(self.cluster)?+self.within/512;
            let count=(out.len()-done).min((cluster_bytes-self.within)as usize).min(self.file_remaining as usize);
            let aligned=count/512*512;
            if self.within%512==0 && aligned!=0 {
                if relative.checked_add((aligned/512)as u64).is_none_or(|end|end>self.volume.sectors)
                    || !disk.read_blocks(self.volume.first+relative,&mut out[done..done+aligned]){return Err(Error::Io);}
                self.within+=aligned as u64;self.offset+=aligned as u64;self.file_remaining-=aligned as u64;done+=aligned;
            } else {
                let mut sector=[0;512];self.volume.sector(disk,relative,&mut sector)?;
                let start=(self.within%512)as usize;let count=count.min(512-start);
                out[done..done+count].copy_from_slice(&sector[start..start+count]);
                self.within+=count as u64;self.offset+=count as u64;self.file_remaining-=count as u64;done+=count;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;
    struct Disk { sectors:BTreeMap<u64,[u8;512]>,writes:usize }
    impl BlockDevice for Disk {
        // ------------------------=
        // FUNC: block_count
        // DESC: Exposes a sparse deterministic FAT fixture's bounded capacity.
        // ------------------=
        fn block_count(&self)->u64 {2_002_048}
        // ------------------------=
        // FUNC: read_sector
        // DESC: Reads only explicitly populated fixture sectors.
        // ------------------=
        fn read_sector(&mut self,lba:u64,out:&mut[u8;512])->bool {self.sectors.get(&lba).is_some_and(|data|{*out=*data;true})}
        // ------------------------=
        // FUNC: write_sector
        // DESC: Records unexpected writes as failures.
        // ------------------=
        fn write_sector(&mut self,_:u64,_:&[u8;512])->bool {self.writes+=1;false}
        // ------------------------=
        // FUNC: flush
        // DESC: Refuses unnecessary model-reader storage mutation.
        // ------------------=
        fn flush(&mut self)->bool {self.writes+=1;false}
    }
    // ------------------------=
    // FUNC: entry
    // DESC: Constructs one short-name FAT entry with an explicit cluster and length.
    // ------------------=
    fn entry(name:&[u8;11],cluster:u32,length:u32,directory:bool)->[u8;512] {
        let mut sector=[0;512];sector[..11].copy_from_slice(name);sector[11]=if directory {16}else{32};
        sector[20..22].copy_from_slice(&((cluster>>16)as u16).to_le_bytes());sector[26..28].copy_from_slice(&(cluster as u16).to_le_bytes());
        sector[28..32].copy_from_slice(&length.to_le_bytes());sector
    }
    // ------------------------=
    // FUNC: fixture
    // DESC: Builds a sparse valid FAT32 volume with a deliberately fragmented first coding shard.
    // ------------------=
    fn fixture()->Disk {
        let mut disk=Disk{sectors:BTreeMap::new(),writes:0};let mut boot=[0;512];
        boot[11..13].copy_from_slice(&512u16.to_le_bytes());boot[13]=1;boot[14..16].copy_from_slice(&32u16.to_le_bytes());boot[16]=1;
        boot[32..36].copy_from_slice(&2_000_000u32.to_le_bytes());boot[36..40].copy_from_slice(&16384u32.to_le_bytes());
        boot[44..48].copy_from_slice(&2u32.to_le_bytes());boot[510..].copy_from_slice(&[0x55,0xaa]);disk.sectors.insert(2048,boot);
        let base=2048+32+16384;
        disk.sectors.insert(base,entry(b"EFI        ",3,0,true));
        disk.sectors.insert(base+1,entry(b"INFINITY   ",4,0,true));
        disk.sectors.insert(base+2,entry(b"PAYLOAD    ",5,0,true));
        disk.sectors.insert(base+3,entry(b"P6-000  BIN",10,536_870_912,false));
        disk.sectors.insert(base+8,[0x31;512]);disk.sectors.insert(base+18,[0x73;512]);
        let mut fat=[0;512];fat[40..44].copy_from_slice(&20u32.to_le_bytes());fat[80..84].copy_from_slice(&0x0fffffffu32.to_le_bytes());disk.sectors.insert(2080,fat);disk
    }
    // ------------------------=
    // FUNC: fragmented_native_model_reads_are_bounded_and_read_only
    // DESC: Exercises actual FAT path resolution, partial reads, fragmented chains and failed chain continuation without writes.
    // ------------------=
    #[test]
    fn fragmented_native_model_reads_are_bounded_and_read_only() {
        let mut disk=fixture();let mut reader=Reader::open(&mut disk,2048,2_000_000*512,6,4_683_073_536).unwrap();
        let mut first=[0;511];reader.read(&mut disk,&mut first).unwrap();assert_eq!(first,[0x31;511]);
        let mut next=[0;513];reader.read(&mut disk,&mut next).unwrap();assert_eq!(next[0],0x31);assert_eq!(&next[1..],&[0x73;512]);
        assert_eq!(reader.offset,1024);assert_eq!(reader.read(&mut disk,&mut[0;1]),Err(Error::Bounds));assert_eq!(disk.writes,0);
    }
    // ------------------------=
    // FUNC: malformed_model_shards_fail_before_delivery
    // DESC: Rejects unapproved slots, incorrect shard lengths, missing files and oversized reads.
    // ------------------=
    #[test]
    fn malformed_model_shards_fail_before_delivery() {
        let mut disk=fixture();assert!(matches!(Reader::open(&mut disk,2048,2_000_000*512,5,4_683_073_536),Err(Error::Bounds)));
        let mut reader=Reader::open(&mut disk,2048,2_000_000*512,6,4_683_073_536).unwrap();
        assert_eq!(reader.read(&mut disk,&mut[0;65537]),Err(Error::Bounds));assert_eq!(reader.offset,0);
        disk.sectors.get_mut(&(2048+32+16384+3)).unwrap()[28..32].copy_from_slice(&1024u32.to_le_bytes());
        assert!(matches!(Reader::open(&mut disk,2048,2_000_000*512,6,4_683_073_536),Err(Error::Format)));
        assert_eq!(disk.writes,0);
    }
}
