/* Actual freestanding SDXL engine proof. Not installed desktop acceptance. */
#include <stdint.h>
#include <stddef.h>
#define image_parallel_configure infinity_image_parallel_configure
#define image_configure infinity_image_configure
#define image_available infinity_image_available
#define image_prepare infinity_image_prepare
#define image_execute infinity_image_execute
#define image_snapshot infinity_image_snapshot
#define image_cancel infinity_image_cancel
#define image_release infinity_image_release
#define image_abandon infinity_image_abandon
#define image_rgb infinity_image_rgb
#define image_diagnostic infinity_image_diagnostic
#include "../native-image/engine.h"

static uint64_t table[512] __attribute__((aligned(4096)));
static uint64_t started, frequency, current_id;
static unsigned last_stage=99, last_step=99, cancel_loading;
#define MODEL_ADDRESS UINT64_C(0x80000000)
#define ARENA_ADDRESS UINT64_C(0x180000000)
#define ARENA_BYTES UINT64_C(8589934592)
#define MARKER UINT64_C(0x494d4750524f4231)
extern long double image_fp_extend(double) __asm__("infinity_image_private___extenddftf2");
extern double image_fp_trunc(long double) __asm__("infinity_image_private___trunctfdf2");
_Static_assert(sizeof(long double)==16,"ARM probe requires binary128 long double");

// ------------------------=
// FUNC: put
// DESC: Emits exact binary evidence through the disposable machine's UART.
// ------------------=
static void put(uint8_t byte) {
    while (*(volatile uint32_t *)UINT64_C(0x09000018)&32) {}
    *(volatile uint32_t *)UINT64_C(0x09000000)=byte;
}
// ------------------------=
// FUNC: number
// DESC: Writes one explicit little-endian field independent of compiler structure padding.
// ------------------=
static void number(uint64_t value) {for(unsigned i=0;i<8;i++)put((uint8_t)(value>>(i*8)));}
// ------------------------=
// FUNC: record
// DESC: Frames bounded binary state and image records without using diagnostic prose as an oracle.
// ------------------=
static void record(uint64_t kind,uint64_t length) {number(MARKER);number(kind);number(length);}
// ------------------------=
// FUNC: ticks
// DESC: Uses the hardware virtual counter for elapsed native execution and deadline enforcement.
// ------------------=
static uint64_t ticks(void) {uint64_t value;__asm__ volatile("isb\nmrs %0,cntvct_el0":"=r"(value)::"memory");return value;}
// ------------------------=
// FUNC: now
// DESC: Converts the bounded probe interval to nanoseconds without floating-point arithmetic.
// ------------------=
static uint64_t now(void) {uint64_t delta=ticks()-started;return delta/frequency*1000000000+(delta%frequency)*1000000000/frequency+1;}
// ------------------------=
// FUNC: snapshot
// DESC: Saves the actual private engine state, high-water allocation and target timing.
// ------------------=
static void snapshot(unsigned kind,const struct image_snapshot *state) {
    record(kind,64);number(state->id);number(state->stage);number(state->step);number(state->error);
    number(state->peak_bytes);number(state->width);number(state->height);number(now());
    if(kind==2 && state->stage==IMAGE_FAILED) {
        struct image_diagnostic diagnostic;
        if(image_diagnostic(state->id,&diagnostic)) {
            record(6,40);number(diagnostic.id);number(diagnostic.pc);number(diagnostic.file_hash);
            number(diagnostic.line);number(diagnostic.reason);
        }
    }
}
// ------------------------=
// FUNC: clock_ns
// DESC: Observes live progress and injects one test-owned cancellation during real model loading.
// ------------------=
static uint64_t clock_ns(void) {
    struct image_snapshot state;image_snapshot(&state);
    if(state.id==current_id && (state.stage!=last_stage || state.step!=last_step)) {
        last_stage=state.stage;last_step=state.step;snapshot(1,&state);
    }
    if(cancel_loading && state.stage==IMAGE_LOADING && state.peak_bytes>1024*1024) {
        cancel_loading=0;image_cancel(current_id);
    }
    return now();
}
// ------------------------=
// FUNC: finish
// DESC: Powers down only this disposable probe after the binary receipt has been emitted.
// ------------------=
static void finish(void) {
    register uint64_t operation __asm__("x0")=0x84000008;
    __asm__ volatile("hvc #0"::"r"(operation):"memory");
    for(;;)__asm__ volatile("wfe");
}
// ------------------------=
// FUNC: require
// DESC: Reports an exact failing assertion code before stopping, never returning a success receipt.
// ------------------=
static void require(int condition,unsigned code) {if(!condition){record(9,8);number(code);finish();}}
// ------------------------=
// FUNC: fp_contract
// DESC: Checks both individual IEEE conversions and round trips through the real native-to-softfloat register adapters.
// ------------------=
static void fp_contract(void) {
    const uint64_t values[]={0,UINT64_C(0x8000000000000000),UINT64_C(0x3ff0000000000000),UINT64_C(0xbff0000000000000),
        1,UINT64_C(0xfffffffffffff),UINT64_C(0x10000000000000),UINT64_C(0x7fefffffffffffff),UINT64_C(0x400921fb54442d18),
        UINT64_C(0x7ff0000000000000),UINT64_C(0xfff0000000000000),UINT64_C(0x7ff8000000000042)};
    union {double value;uint64_t bits;} sample;
    union {long double value;uint64_t words[2];} extended;
    sample.bits=UINT64_C(0x3ff0000000000000);extended.value=image_fp_extend(sample.value);
    require(extended.words[0]==0 && extended.words[1]==UINT64_C(0x3fff000000000000),80);
    extended.words[0]=0;extended.words[1]=UINT64_C(0xc000000000000000);sample.value=image_fp_trunc(extended.value);
    require(sample.bits==UINT64_C(0xc000000000000000),81);
    for(size_t index=0;index<sizeof(values)/sizeof(values[0]);index++) {
        sample.bits=values[index];extended.value=image_fp_extend(sample.value);sample.value=image_fp_trunc(extended.value);
        if(index==sizeof(values)/sizeof(values[0])-1)require((sample.bits&UINT64_C(0x7ff0000000000000))==UINT64_C(0x7ff0000000000000)
            &&(sample.bits&UINT64_C(0xfffffffffffff))!=0,82);
        else require(sample.bits==values[index],83);
    }
    record(5,8);number(sizeof(values)/sizeof(values[0]));
}
// ------------------------=
// FUNC: fault
// DESC: Captures hardware exception registers and terminates the probe instead of waiting for a stalled engine timeout.
// ------------------=
void fault(void) {
    uint64_t pc,syndrome,address;
    __asm__ volatile("mrs %0,elr_el1\nmrs %1,esr_el1\nmrs %2,far_el1":"=r"(pc),"=r"(syndrome),"=r"(address));
    record(8,24);number(pc);number(syndrome);number(address);require(0,99);
}
#ifndef IMAGE_PROBE_SIZE
#define IMAGE_PROBE_SIZE 1024
#endif
#ifndef IMAGE_PROBE_PROMPT
#define IMAGE_PROBE_PROMPT "A lighthouse on a rocky coast at sunset, watercolor painting"
#endif
// ------------------------=
// FUNC: prepare
// DESC: Starts one real bounded image invocation after its preceding job has been retired.
// ------------------=
static void prepare(uint64_t id,uint64_t duration) {
    static const char prompt[]=IMAGE_PROBE_PROMPT;
    current_id=id;last_stage=99;last_step=99;
    require(image_prepare(id,prompt,sizeof(prompt)-1,42,IMAGE_PROBE_SIZE,IMAGE_PROBE_SIZE,now()+duration)==IMAGE_OK,10+id);
}
// ------------------------=
// FUNC: retired
// DESC: Checks actual terminal state, output suppression and complete private heap erasure before reuse.
// ------------------=
static void retired(uint64_t id,unsigned stage,unsigned error) {
    struct image_snapshot state;image_snapshot(&state);snapshot(2,&state);
    require(state.id==id && state.stage==stage && state.error==error,20+id);
    require(state.peak_bytes<=ARENA_BYTES,30+id);
    if(stage!=IMAGE_READY){size_t length=0;require(image_rgb(id,&length)==NULL,40+id);}
    volatile uint64_t *heap=(volatile uint64_t *)(ARENA_ADDRESS+8*1024*1024);
    size_t used=state.peak_bytes>8*1024*1024?state.peak_bytes-8*1024*1024:0;
    for(size_t index=0;index<used/8;index++)require(heap[index]==0,50+id);
    require(image_release(id),60+id);
}
// ------------------------=
// FUNC: platform_setup
// DESC: Establishes identical cached RAM, MMIO and hardware time for both freestanding image probes.
// ------------------=
static void platform_setup(void) {
    /* Normal cached RAM covers the model and arena; only low MMIO stays device memory. */
    table[0]=1|(1<<10);
    for(unsigned index=1;index<18;index++)table[index]=(uint64_t)index*0x40000000|1|(1<<2)|(3<<8)|(1<<10);
    uint64_t control=25|(1<<8)|(1<<10)|(3<<12)|(1<<23)|(UINT64_C(2)<<32);
    __asm__ volatile("msr mair_el1,%0\nmsr tcr_el1,%1\nmsr ttbr0_el1,%2\ndsb sy\nisb\ntlbi vmalle1\ndsb sy\nisb"
                     ::"r"(UINT64_C(0xff00)),"r"(control),"r"(table):"memory");
    uint64_t sctlr;__asm__ volatile("mrs %0,sctlr_el1":"=r"(sctlr));sctlr|=1|(1<<2)|(1<<12);
    __asm__ volatile("msr sctlr_el1,%0\nisb"::"r"(sctlr):"memory");
    __asm__ volatile("mrs %0,cntfrq_el0":"=r"(frequency));started=ticks();
}

#include "parallel.h"

// ------------------------=
// FUNC: main
// DESC: Exercises native queue rollback, in-engine cancellation, deadline recovery and real four-step RGB generation.
// ------------------=
void main(void) {
    platform_setup();
    fp_contract();
    image_probe_workers();
    require(!image_available(),1);
    require(image_configure((void *)MODEL_ADDRESS,MODEL_BYTES,(void *)ARENA_ADDRESS,ARENA_BYTES,clock_ns)==IMAGE_OK,2);
    require(image_available(),3);
    prepare(1,1000000000);require(image_abandon(1),4);
    prepare(2,30000000000);cancel_loading=1;image_execute();retired(2,IMAGE_CANCELLED,IMAGE_OK);
    prepare(3,100000000);image_execute();retired(3,IMAGE_FAILED,IMAGE_DEADLINE);
    prepare(4,1800000000000);image_execute();
    struct image_snapshot state;image_snapshot(&state);snapshot(2,&state);
    require(state.id==4 && state.stage==IMAGE_READY && state.error==IMAGE_OK && state.step==4,70);
    size_t length=0;const unsigned char *pixels=image_rgb(4,&length);
    require(pixels && length==IMAGE_PROBE_SIZE*IMAGE_PROBE_SIZE*3,71);
    record(3,length);for(size_t index=0;index<length;index++)put(pixels[index]);
    retired(4,IMAGE_READY,IMAGE_OK);
    record(4,8);number(1);finish();
}
// ------------------------=
// FUNC: _start
// DESC: Establishes a private stack and hardware floating-point access before entering this native-only probe.
// ------------------=
__asm__(".section .text.entry,\"ax\"\n.global _start\n_start:\n"
        "msr daifset,#15\nldr x0,=0x47000000\nmov sp,x0\n"
        "adr x0,image_probe_vectors\nmsr vbar_el1,x0\n"
        "mov x0,#0x300000\nmsr cpacr_el1,x0\nisb\nbl main\nb .\n"
        ".balign 2048\nimage_probe_vectors:\n.rept 16\nb fault\n.space 124\n.endr\n");
