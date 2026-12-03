//! Real native Python validation alongside an independently running process.
use super::super::{cpu,emit,finish,execution::SecurityIdentity,native_compiler_task::Task,
    native_job_files::File,native_memory::{KernelAccessMap,NativeMemory,PageTable},native_process::State,
    native_python_validation::Validator,IMAGE};
use super::python_workflow;

static mut VALIDATOR:Validator=Validator::new();
static mut PARENT_OUTPUT:[u8;4096]=[0;4096];
static mut PARENT_ERRORS:[u8;4096]=[0;4096];
const PARENT:&[u8]=b"import sys,time\nwhile True:\n    sys.stdout.buffer.write(bytes([165]))\n    sys.stdout.flush()\n    time.sleep(0)\n";
const VALID:&[u8]=b"import math\ndef square(value):\n    return value*value\nraise SystemExit(99)\n";
const INVALID:&[u8]=b"if True\n    pass\n";

// ------------------------=
// FUNC: pulse
// DESC: Advances the unchanged parent and counts actual user-mode binary heartbeat bytes without interpreting diagnostic text.
// ------------------=
unsafe fn pulse(parent:&mut Task,memory:&mut NativeMemory,total:&mut u64){
    let output=&mut *(&raw mut PARENT_OUTPUT);let errors=&mut *(&raw mut PARENT_ERRORS);
    assert_eq!(parent.poll(cpu::clock_ns().unwrap_or(0),true,memory,b"",
        &[File{path:b"/parent.py",bytes:PARENT}],output,errors),State::Runnable);
    let (count,diagnostics,truncated)=parent.result_lengths(b"",output,errors).unwrap();
    assert_eq!(diagnostics,0);assert!(!truncated);assert!(output[..count].iter().all(|byte|*byte==165));
    *total+=count as u64;parent.drain_output();
}

// ------------------------=
// FUNC: heartbeat
// DESC: Requires the same parent to execute another observable user-mode step within a bounded number of native slices.
// ------------------=
unsafe fn heartbeat(parent:&mut Task,memory:&mut NativeMemory,total:&mut u64){
    let before=*total;
    for _ in 0..100000 {pulse(parent,memory,total);if *total>before{return;}}
    panic!("parent stopped producing native heartbeats");
}

// ------------------------=
// FUNC: run
// DESC: Exercises the production private validator with zero-exit nonexecution, syntax failure and cancellation while a different native process remains responsive.
// ------------------=
pub unsafe fn run(memory:&mut NativeMemory,kernel:KernelAccessMap,controller:cpu::Controller)->!{
    let initial=memory.available_pages();
    let validator=&mut *(&raw mut VALIDATOR);
    let mut tables=cpu::Tables::new(memory,70).unwrap();
    for operation in [0x1140,0x1150,0x1280,0x12c0,0x1240,0x1260,0x120d,0x1213,0x1217,0x1218,0x1233,0x1235] {
        assert_eq!(validator.dispatch(&mut tables,operation,[0;6]),Some(-13));
    }
    assert_eq!(validator.dispatch(&mut tables,0x120b,[0,2,0,0,0,0]),Some(-13));
    tables.release(memory).unwrap();
    assert_eq!(memory.available_pages(),initial);
    let mut parent=Task::start(IMAGE,&[b"/system/python",b"/parent.py"],SecurityIdentity([1;16]),
        71,1,memory,kernel,controller,u64::MAX).unwrap();
    parent.set_launch_secret([0x51;32]);let mut pulses=0;
    heartbeat(&mut parent,memory,&mut pulses);
    assert_eq!(parent.execution_id(),Some(71));
    for value in [0x5059434f4e433031,1,3,initial as u64] {emit(value);}
    for stage in 0..3u32 {
        assert!(validator.reset());
        validator.filesystem.mount_readonly(b"/candidate.py",if stage==1{INVALID}else{VALID}).unwrap();
        let id=72+stage;let before=pulses;
        validator.start(IMAGE,&[b"/system/python",b"-c",python_workflow::VALIDATE_GENERATED_APPLICATION,b"/candidate.py"],
            SecurityIdentity([1;16]),id,memory,kernel,controller,u64::MAX,[0x61;32]).unwrap();
        assert!(validator.running());assert!(!validator.reset());assert!(memory.resident_bytes(id)>0);
        if stage==2 {
            assert!(validator.poll(cpu::clock_ns().unwrap_or(0),true,memory).is_none());
            heartbeat(&mut parent,memory,&mut pulses);validator.cancel();
        }
        let mut completion=None;
        for _ in 0..1000000 {
            pulse(&mut parent,memory,&mut pulses);
            if let Some(result)=validator.poll(cpu::clock_ns().unwrap_or(0),true,memory){completion=Some(result);break;}
        }
        let result=completion.expect("validator exceeded bounded slice count");
        let expected=match stage {0=>State::Exited(0),1=>State::Exited(65),_=>State::Cancelled};
        assert_eq!(result.result,expected);assert!(result.reclaimed);assert!(!result.truncated);
        assert!(result.resident_before>0);assert_eq!(result.resident_after,0);
        assert_eq!(memory.resident_bytes(id),0);assert!(!validator.running());
        assert!(validator.poll(cpu::clock_ns().unwrap_or(0),true,memory).is_none());
        if stage<2 {assert_eq!(result.execution,id);}
        assert_eq!(validator.errors().is_empty(),stage!=1);
        let during=pulses;assert!(during>before);
        heartbeat(&mut parent,memory,&mut pulses);
        assert_eq!(parent.execution_id(),Some(71));assert!(memory.resident_bytes(71)>0);
        let exit=match result.result {State::Exited(code)=>code as u64,State::Cancelled=>u64::MAX,_=>unreachable!()};
        for value in [stage as u64,id as u64,result.execution as u64,exit,before,during,pulses,
            result.resident_before,result.resident_after,memory.resident_bytes(71),u64::from(result.reclaimed)] {emit(value);}
    }
    parent.cancel();
    assert_eq!(parent.poll(cpu::clock_ns().unwrap_or(0),true,memory,b"",&[],
        &mut *(&raw mut PARENT_OUTPUT),&mut *(&raw mut PARENT_ERRORS)),State::Cancelled);
    parent.release(memory).unwrap();assert_eq!(memory.available_pages(),initial);
    for value in [0x5059434f4e43454e,memory.available_pages() as u64,initial as u64] {emit(value);}
    finish()
}
