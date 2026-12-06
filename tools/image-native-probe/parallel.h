/* Disposable proof adapter: production tensors and runtime use native APs. */
#include <stdatomic.h>
#ifndef IMAGE_PROBE_THREADS
#define IMAGE_PROBE_THREADS 1
#endif
extern void image_ap_start(void);
static atomic_uint ap_ready,ap_epoch,ap_done;
static void (*ap_task)(void *);
static void *ap_context;
// ------------------------=
// FUNC: image_ap_main
// DESC: Reuses the primary translation table and services joined proof callbacks on a private CPU stack.
// ------------------=
void image_ap_main(void) {
    uint64_t tcr=25|(1<<8)|(1<<10)|(3<<12)|(1<<23)|(UINT64_C(2)<<32),sctlr;
    __asm__ volatile("msr mair_el1,%0\nmsr tcr_el1,%1\nmsr ttbr0_el1,%2\ndsb sy\nisb\ntlbi vmalle1\ndsb sy\nisb"
        ::"r"(UINT64_C(0xff00)),"r"(tcr),"r"(table):"memory");
    __asm__ volatile("mrs %0,sctlr_el1":"=r"(sctlr));sctlr=(sctlr|1|(1<<2)|(1<<12))&~UINT64_C(2);
    __asm__ volatile("msr sctlr_el1,%0\nisb"::"r"(sctlr):"memory");
    atomic_fetch_add_explicit(&ap_ready,1,memory_order_release);unsigned epoch=0;
    for(;;){unsigned next=atomic_load_explicit(&ap_epoch,memory_order_acquire);
        if(next==epoch){__asm__ volatile("yield");continue;}
        epoch=next;ap_task(ap_context);atomic_fetch_add_explicit(&ap_done,1,memory_order_release);
    }
}
// ------------------------=
// FUNC: image_probe_parallel
// DESC: Joins the same bounded callback contract as the installed image-only worker adapter.
// ------------------=
static size_t image_probe_parallel(void (*task)(void *),void *context) {
    ap_task=task;ap_context=context;atomic_store(&ap_done,0);
    atomic_fetch_add_explicit(&ap_epoch,1,memory_order_release);task(context);
    while(atomic_load_explicit(&ap_done,memory_order_acquire)<IMAGE_PROBE_THREADS-1)__asm__ volatile("yield");
    return IMAGE_PROBE_THREADS-1;
}
// ------------------------=
// FUNC: image_probe_workers
// DESC: Starts explicitly requested disposable APs and refuses partial cohort admission.
// ------------------=
static void image_probe_workers(void) {
    for(unsigned cpu=1;cpu<IMAGE_PROBE_THREADS;cpu++) {
        register uint64_t x0 __asm__("x0")=0xc4000003,x1 __asm__("x1")=cpu;
        register uint64_t x2 __asm__("x2")=(uintptr_t)image_ap_start,x3 __asm__("x3")=cpu;
        __asm__ volatile("hvc #0":"+r"(x0):"r"(x1),"r"(x2),"r"(x3):"memory");require(x0==0,90);
    }
    uint64_t end=now()+5000000000;
    while(atomic_load_explicit(&ap_ready,memory_order_acquire)<IMAGE_PROBE_THREADS-1)require(now()<end,91);
    infinity_image_parallel_configure(image_probe_parallel);
}
// ------------------------=
// FUNC: image_ap_start
// DESC: Gives every proof AP a separate aligned stack and enables its native floating point state.
// ------------------=
__asm__(".text\n.global image_ap_start\nimage_ap_start:\n"
    "msr daifset,#15\nlsl x0,x0,#20\nldr x1,=0x46000000\nadd x0,x0,x1\nmov sp,x0\n"
    "adr x0,image_probe_vectors\nmsr vbar_el1,x0\nmov x0,#0x300000\nmsr cpacr_el1,x0\nisb\nbl image_ap_main\nb .\n");
