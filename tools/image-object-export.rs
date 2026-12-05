#![allow(dead_code)]
//! Read-only native ObjectStore image evidence from an explicitly stopped private QA disk.
mod storage;
use std::{fs::File,io::{Read,Seek,SeekFrom},path::Path};
use storage::{BlockDevice,object::{self,ObjectStore,ObjectType,Space}};
struct Disk {file:File,sectors:u64}
impl BlockDevice for Disk {
    // ------------------------=
    // FUNC: block_count
    // DESC: Reports the actual private artifact size in native sectors.
    // ------------------=
    fn block_count(&self)->u64 {self.sectors}
    // ------------------------=
    // FUNC: read_sector
    // DESC: Reads only bounded sectors from the installed disk.
    // ------------------=
    fn read_sector(&mut self,lba:u64,out:&mut[u8;512])->bool {lba<self.sectors&&self.file.seek(SeekFrom::Start(lba*512)).is_ok()&&self.file.read_exact(out).is_ok()}
    // ------------------------=
    // FUNC: write_sector
    // DESC: Denies every ObjectStore write during artifact inspection.
    // ------------------=
    fn write_sector(&mut self,_:u64,_:&[u8;512])->bool {false}
    // ------------------------=
    // FUNC: flush
    // DESC: Completes the read-only device contract without mutating the artifact.
    // ------------------=
    fn flush(&mut self)->bool {true}
}
// ------------------------=
// FUNC: hex
// DESC: Encodes public immutable IDs and byte paths without relying on display labels as authority.
// ------------------=
fn hex(bytes:&[u8])->String {use std::fmt::Write;let mut out=String::new();for b in bytes {write!(out,"{b:02x}").unwrap();}out}
// ------------------------=
// FUNC: json
// DESC: Escapes native UTF-8 paths without interpolating untrusted quotes into the receipt.
// ------------------=
fn json(bytes:&[u8])->String {use std::fmt::Write;let mut out=String::from("\"");for c in core::str::from_utf8(bytes).unwrap().chars(){match c {'"'=>out.push_str("\\\""),'\\'=>out.push_str("\\\\"),c if c.is_control()=>write!(out,"\\u{:04x}",c as u32).unwrap(),c=>out.push(c)}}out.push('"');out}
// ------------------------=
// FUNC: u32_at
// DESC: Reads bounded little-endian BMP fields from their binary header.
// ------------------=
fn u32_at(bytes:&[u8],at:usize)->u32 {u32::from_le_bytes(bytes[at..at+4].try_into().unwrap())}
// ------------------------=
// FUNC: run
// DESC: Exports generated BMP pixels and verifies ownership/version/MIME using the production native ObjectStore, with no host writes to the disk.
// ------------------=
fn run() {
    let args:Vec<String>=std::env::args().collect();assert_eq!(args.len(),4);assert_eq!(args[1],"--vm-stopped");
    let root=std::env::current_dir().unwrap().canonicalize().unwrap();assert!(root.join("build-kit.toml").is_file());
    let disk=Path::new(&args[2]).canonicalize().unwrap();let work=disk.parent().unwrap().parent().unwrap();
    assert!(work.parent()==Some(root.join("build").as_path())&&work.file_name().unwrap().to_str().unwrap().starts_with("image-installed-"));
    assert_eq!(disk.file_name().unwrap(),"installed.raw");
    let destination=Path::new(&args[3]);assert_eq!(destination.parent().unwrap().canonicalize().unwrap(),work);std::fs::create_dir(destination).unwrap();
    let file=File::open(&disk).unwrap();let sectors=file.metadata().unwrap().len()/512;let mut device=Disk{file,sectors};
    let mut header=[0;512];assert!(device.read_sector(1,&mut header));assert_eq!(&header[..8],b"EFI PART");
    let table=u64::from_le_bytes(header[72..80].try_into().unwrap());assert_eq!(u32_at(&header,80),128);assert_eq!(u32_at(&header,84),128);
    let mut entries=[0;512];assert!(device.read_sector(table,&mut entries));let container=u64::from_le_bytes(entries[160..168].try_into().unwrap());assert!(container>0);
    let mut store=ObjectStore::mount(device,container).unwrap();let mut images=Vec::new();let mut documents=Vec::new();let mut records=Vec::new();
    for index in 0..4096 {
        let Some((path,id))=store.namespace_entry(index) else{break;};let path=path.to_vec();
        if !path.starts_with(b"/home/")||!path.windows(11).any(|part|part==b"/documents/"){continue;}
        let metadata=store.metadata(id).unwrap();if metadata.kind==ObjectType::NamespaceNode{continue;}
        assert!(metadata.space==Space::Personal);let object=hex(&id.0);let owner=hex(&metadata.owner.0);
        documents.push(format!("{{\"path_hex\":\"{}\",\"object\":\"{object}\",\"owner\":\"{owner}\",\"version\":{},\"bytes\":{}}}",hex(&path),metadata.current_version,metadata.logical_size));
        let name=path.rsplit(|b|*b==b'/').next().unwrap();if !name.starts_with(b"image-")||!name.ends_with(b".bmp"){continue;}
        assert!(metadata.kind==ObjectType::Blob&&metadata.logical_size>54&&metadata.logical_size<=8*1024*1024&&metadata.current_version>0);
        let mut bytes=vec![0;metadata.logical_size as usize];assert_eq!(store.read(id,Some(metadata.current_version),&mut bytes),Ok(bytes.len()));
        assert_eq!(&bytes[..2],b"BM");assert_eq!(u32_at(&bytes,2)as usize,bytes.len());assert_eq!(u32_at(&bytes,10),54);assert_eq!(u32_at(&bytes,14),40);
        assert_eq!(&bytes[26..30],&[1,0,24,0]);assert_eq!(u32_at(&bytes,30),0);
        let(width,height)=(u32_at(&bytes,18),u32_at(&bytes,22));assert!(width>0&&height>0&&width<=1024&&height<=1024);
        let stride=(width as usize*3+3)&!3;assert_eq!(bytes.len(),54+stride*height as usize);
        let relation=store.relationship_nth(id,0).unwrap();assert!(relation.kind==object::RelationshipType::References);
        let mime=store.metadata(relation.target.id).unwrap();assert_eq!(mime.owner.0,metadata.owner.0);assert!(mime.kind==ObjectType::Metadata&&mime.space==Space::Personal);
        let mut media=[0;128];let length=store.read(relation.target.id,None,&mut media).unwrap();assert_eq!(&media[..length],b"image/bmp");
        let mut colors=std::collections::BTreeSet::new();for row in 0..height as usize {for pixel in bytes[54+row*stride..54+row*stride+width as usize*3].chunks_exact(3){colors.insert([pixel[0],pixel[1],pixel[2]]);}}
        std::fs::write(destination.join(format!("{object}.bmp")),&bytes).unwrap();
        images.push(format!("{{\"path\":{},\"object\":\"{object}\",\"owner\":\"{owner}\",\"version\":{},\"bytes\":{},\"width\":{width},\"height\":{height},\"unique_pixels\":{},\"crc32\":{}}}",json(&path),metadata.current_version,bytes.len(),colors.len(),object::crc32(&bytes)));
    }
    for index in 0..4096 {let Some(row)=store.query_nth(object::ObjectQueryRequest{kind:None,space:Some(Space::Personal),include_tombstones:false},index)else{break;};
        if matches!(row.kind,ObjectType::Blob|ObjectType::Metadata){let metadata=store.metadata(row.object.id).unwrap();records.push(format!("{{\"object\":\"{}\",\"owner\":\"{}\",\"version\":{},\"bytes\":{}}}",hex(&row.object.id.0),hex(&metadata.owner.0),metadata.current_version,metadata.logical_size));}}
    images.sort();documents.sort();records.sort();let report=format!("{{\"schema\":1,\"read_only\":true,\"images\":[{}],\"documents\":[{}],\"personal_blob_metadata\":[{}]}}",images.join(","),documents.join(","),records.join(","));
    std::fs::write(destination.join("objects.json"),&report).unwrap();println!("{report}");
}
// ------------------------=
// FUNC: main
// DESC: Bounds large ObjectStore state copies to the same explicit host verification stack used by existing storage harnesses.
// ------------------=
fn main(){std::thread::Builder::new().stack_size(16*1024*1024).spawn(run).unwrap().join().unwrap();}
