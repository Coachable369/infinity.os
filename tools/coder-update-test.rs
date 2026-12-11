#![allow(dead_code)]
//! Actual Qwen response framing through the production Python update prompt.
#[path="../kernel/runtime/ai/image_service.rs"] pub mod image_service;
mod runtime {pub mod ai {pub use crate::image_service;}}
#[path="../kernel/ui/mod.rs"] mod ui;
#[path="../kernel/runtime/ai/qwen/mod.rs"] mod qwen;
#[path="../kernel/runtime/native_python_library_catalog.rs"] mod catalog;
// ------------------------=
// FUNC: main
// DESC: Replays a persisted native source through Qwen and the production streaming parser, retaining the exact response for failed acceptance.
// ------------------=
fn main() {
    let args:Vec<_>=std::env::args().collect();assert!((3..=4).contains(&args.len()));
    let source=std::fs::read(&args[1]).unwrap();let destination=std::path::Path::new(&args[2]);
    assert!(destination.starts_with("builds/validation/"));std::fs::create_dir(destination).unwrap();
    let request=args.get(3).map_or(b"Update the application. Implement a UI.".as_slice(),|v|v.as_bytes());
    let mut panel=ui::app_assistant::Panel::new();
    assert!(panel.queue_contextual_update(request,1,&source,ui::app_assistant::editor_compile_intent::SourceLanguage::Python,1,([1;16],2)));
    let mut prompt=[0;6144];let length=panel.update_prompt(&source,&mut prompt[..5632]).unwrap();
    let mut directory=[0;512];let info=catalog::format_context(Some(&catalog::Catalog::new()),&mut directory).unwrap();
    let length=ui::app_assistant::python_generation_context::append_directory(&mut prompt,length,request,&directory[..info.length]).unwrap();
    std::fs::write(destination.join("prompt.txt"),&prompt[..length]).unwrap();
    let bytes=Box::leak(std::fs::read("model-cache/qwen2.5-coder-7b-instruct-q4_k_m.gguf").unwrap().into_boxed_slice());
    let arena=Box::leak(vec![0u128;1600*1024*1024/16].into_boxed_slice());
    let arena=unsafe{core::slice::from_raw_parts_mut(arena.as_mut_ptr().cast::<u8>(),arena.len()*16)};
    let mut service=qwen::service::Service::load_coder(bytes,arena).unwrap();
    let workers:Vec<_>=(0..6).map(|i|std::thread::spawn(move||unsafe{qwen::workers::run_host_worker(i)})).collect();
    while qwen::workers::online()!=6 {std::thread::yield_now();}
    service.submit_with_kind(&prompt[..length],qwen::service::SubmissionKind::ApplicationSource).unwrap();
    panel.reset_delivery();panel.generation=ui::app_assistant::GenerationStatus::Running;
    let start=std::time::Instant::now();let mut malformed=false;
    while service.busy() {
        assert!(start.elapsed().as_secs()<600);
        if service.poll().unwrap() {
            let output=service.output();panel.stage_generated_source(output);
            if panel.generation==ui::app_assistant::GenerationStatus::Failed {malformed=true;break;}
            if panel.completed_generation_output_length(output).is_some(){break;}
        }
    }
    std::fs::write(destination.join("output.txt"),service.output()).unwrap();
    let complete=panel.completed_generation_output_length(service.output()).is_some() || !service.busy();
    let accepted=!malformed && panel.accept_generated(service.output(),true,complete);
    if accepted {
        std::fs::write(destination.join("proposal.txt"),&panel.argument[..panel.argument_len]).unwrap();
        panel.resolve_local_edit(&source).expect("Unique revision-bound source edit");
        std::fs::write(destination.join("candidate.py"),&panel.argument[..panel.argument_len]).unwrap();
    }
    unsafe{qwen::workers::stop_host_workers();}for worker in workers{worker.join().unwrap();}
    println!("accepted={accepted} malformed={malformed} seconds={}",start.elapsed().as_secs_f64());
    assert!(accepted,"Native response framing failed; exact response retained");
    assert_ne!(&panel.argument[..panel.argument_len],source.as_slice());
}
