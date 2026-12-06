//! Independent OpenCV fixture comparison; no host inference dependency in the guest.
use infinity_face_core::{self as face,inference::{Model,Execution},vision::{Face,Point}};
// ------------------------=
// FUNC: floats
// DESC: Reads fixture tensors as explicit little-endian floats.
// ------------------=
fn floats(path:&str)->Vec<f32>{std::fs::read(path).unwrap().chunks_exact(4).map(|b|f32::from_le_bytes(b.try_into().unwrap())).collect()}
// ------------------------=
// FUNC: cosine
// DESC: Measures the actual model vectors independently of the enrollment policy comparator.
// ------------------=
fn cosine(a:&[f32],b:&[f32])->f64 {
    let dot:f64=a.iter().zip(b).map(|(&a,&b)|a as f64*b as f64).sum();
    dot/(a.iter().map(|&x|(x as f64).powi(2)).sum::<f64>()*b.iter().map(|&x|(x as f64).powi(2)).sum::<f64>()).sqrt()
}
// ------------------------=
// FUNC: main
// DESC: Compares native alignment and SFace outputs to pinned OpenCV images and tests accepted/rejected identity pairs.
// ------------------=
fn main(){
    let root="builds/validation/face-reference";
    let bytes=std::fs::read("build/face/models/sface.iface").unwrap();let model=Model::parse(&bytes).unwrap();
    let mut vectors=Vec::new();let mut crops=Vec::new();
    for name in ["david1","david2","100032540_1"] {
        let rgb=std::fs::read(format!("{root}/{name}.rgb")).unwrap();let data=floats(&format!("{root}/{name}.face.f32"));
        let shape=Face{x:data[0],y:data[1],width:data[2],height:data[3],score:data[14],landmarks:core::array::from_fn(|i|Point{x:data[4+i*2],y:data[5+i*2]})};
        let mut arena=vec![0.;model.arena_len];let mut run=Execution::new(model,&mut arena).unwrap();let mut crop=vec![0;112*112];
        face::vision::align(&rgb,&shape,run.input().unwrap(),&mut crop).unwrap();
        while !run.step(4096).unwrap(){}
        let mut embedding=[0.;128];run.output(0,&mut embedding).unwrap();
        let reference=floats(&format!("{root}/{name}.ref.f32"));let agreement=cosine(&embedding,&reference);
        println!("{name} native/OpenCV cosine={agreement:.6}");assert!(agreement>0.98);
        vectors.push(embedding);crops.push(crop);
    }
    let threshold=f64::from(face::SFACE_POLICY.cosine);
    assert!(cosine(&vectors[0],&vectors[1])>=threshold);
    assert!(cosine(&vectors[0],&vectors[2])<threshold);
    assert!(cosine(&vectors[1],&vectors[2])<threshold);
    println!("same={} different={} / {}",cosine(&vectors[0],&vectors[1]),cosine(&vectors[0],&vectors[2]),cosine(&vectors[1],&vectors[2]));
    for (i,v) in vectors.iter().enumerate(){std::fs::write(format!("{root}/native-{i}.f32"),v.iter().flat_map(|x|x.to_le_bytes()).collect::<Vec<_>>()).unwrap();}
}
