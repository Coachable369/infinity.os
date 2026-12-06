/* Image-owned fork/join boundary. Never shares speech runtime state. */
#include "engine.h"
#include <stdatomic.h>
#include <setjmp.h>
#define CONTROL __attribute__((section(".image_control")))
static image_parallel_fn dispatch CONTROL;
struct escape_slot {atomic_uint claimed;atomic_uint_fast64_t cpu;atomic_uintptr_t escape;};
static struct escape_slot escapes[16] CONTROL;
struct invocation {void (*task)(void *,unsigned);void *context;unsigned count;atomic_uint next,error;};
// ------------------------=
// FUNC: cpu_identity
// DESC: Identifies a pinned native CPU without TLS, allocation or operating-system calls.
// ------------------=
static uint64_t cpu_identity(void) {
#if defined(__aarch64__)
    uint64_t value;__asm__ volatile("mrs %0,mpidr_el1":"=r"(value));return value;
#else
    unsigned a=1,b,c,d;__asm__ volatile("cpuid":"+a"(a),"=b"(b),"=c"(c),"=d"(d));return b>>24;
#endif
}
// ------------------------=
// FUNC: image_parallel_configure
// DESC: Installs the native image-only joining callback before any image execution starts.
// ------------------=
void image_parallel_configure(image_parallel_fn callback) {dispatch=callback;}
// ------------------------=
// FUNC: image_parallel_escape
// DESC: Contains a failed math callback on its own stack; the owner propagates failure only after every helper has joined.
// ------------------=
void image_parallel_escape(int code) {
    uint64_t cpu=cpu_identity();
    for(unsigned i=0;i<16;i++)if(atomic_load_explicit(&escapes[i].claimed,memory_order_acquire)==2 && atomic_load_explicit(&escapes[i].cpu,memory_order_relaxed)==cpu)
        longjmp(*(jmp_buf *)atomic_load_explicit(&escapes[i].escape,memory_order_relaxed),code+1);
}
// ------------------------=
// FUNC: run_tasks
// DESC: Drains disjoint graph task indices using a per-CPU recovery frame, without allocation or cross-CPU unwinding.
// ------------------=
static void run_tasks(void *opaque) {
    struct invocation *job=opaque;unsigned slot=16;
    for(unsigned i=0;i<16;i++){unsigned expected=0;if(atomic_compare_exchange_strong(&escapes[i].claimed,&expected,1)){slot=i;break;}}
    if(slot==16){atomic_store(&job->error,IMAGE_ENGINE+1);return;}
    jmp_buf escape;atomic_store(&escapes[slot].cpu,cpu_identity());atomic_store(&escapes[slot].escape,(uintptr_t)&escape);
    int failure=setjmp(escape);
    if(!failure) {
        atomic_store_explicit(&escapes[slot].claimed,2,memory_order_release);
        unsigned index;
        while(!atomic_load(&job->error) && (index=atomic_fetch_add(&job->next,1))<job->count)job->task(job->context,index);
    } else atomic_store(&job->error,(unsigned)failure);
    atomic_store_explicit(&escapes[slot].claimed,0,memory_order_release);
}
// ------------------------=
// FUNC: image_parallel_run
// DESC: Executes a bounded graph phase and joins all callbacks before exposing failure or freeing shared tensors.
// ------------------=
void image_parallel_run(void (*task)(void *,unsigned),void *context,unsigned count) {
    if(count<1 || count>8)image_fail(IMAGE_ENGINE);
    struct invocation job={task,context,count,ATOMIC_VAR_INIT(0),ATOMIC_VAR_INIT(0)};
    if(dispatch && count>1)dispatch(run_tasks,&job);else run_tasks(&job);
    unsigned error=atomic_load(&job.error);if(error)image_fail((int)error-1);
}
