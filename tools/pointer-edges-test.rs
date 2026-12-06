#[path="../kernel/drivers/input/pointer_edges.rs"] mod pointer_edges;
unsafe extern "C" {fn edge_fixture(start:u32)->*const pointer_edges::Queue;fn edge_push(buttons:u8);}
// ------------------------=
// FUNC: main
// DESC: Passes real C firmware reports through the Rust consumer, verifying rapid clicks, held motion, multiple buttons, wraparound and overflow recovery.
// ------------------=
fn main(){unsafe{
    for start in [0,u32::MAX-3] {
        let queue=edge_fixture(start);
        for buttons in [1,0,2,3,1,0] {for _ in 0..1000 {edge_push(buttons);}}
        for expected in [1,0,2,3,1,0] {assert_eq!(pointer_edges::Queue::pop(queue),Some(expected));}
        assert_eq!(pointer_edges::Queue::pop(queue),None);
    }
    let queue=edge_fixture(0);
    for _ in 0..100 {edge_push(1);edge_push(0);}
    for index in 0..64 {assert_eq!(pointer_edges::Queue::pop(queue),Some(1-index%2));}
    assert_eq!(pointer_edges::Queue::pop(queue),Some(0));assert_eq!(pointer_edges::Queue::pop(queue),None);
    edge_push(1);edge_push(0);assert_eq!(pointer_edges::Queue::pop(queue),Some(1));assert_eq!(pointer_edges::Queue::pop(queue),Some(0));
}}
