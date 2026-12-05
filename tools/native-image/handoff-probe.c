/* Actual private-port lifecycle proof; linker-wrapped inference performs no model computation. */
#include <stdint.h>
#include <stddef.h>
#define image_configure infinity_image_configure
#define image_prepare infinity_image_prepare
#define image_execute infinity_image_execute
#define image_snapshot infinity_image_snapshot
#define image_cancel infinity_image_cancel
#define image_release infinity_image_release
#define image_rgb infinity_image_rgb
#define image_poll_queued infinity_image_poll_queued
#include "engine.h"

extern void *native_malloc(size_t) __asm__("infinity_image_private_malloc");
extern void *native_realloc(void *,size_t) __asm__("infinity_image_private_realloc");
extern void *native_memalign(size_t,size_t) __asm__("infinity_image_private_memalign");
extern void native_free(void *) __asm__("infinity_image_private_free");
extern void native_phase(unsigned,unsigned) __asm__("infinity_image_private_image_phase");
extern void native_fail(int) __asm__("infinity_image_private_image_fail");
static uint64_t table[512] __attribute__((aligned(4096)));
static uint64_t clock_value=1, request_id, phase1_peak;
static unsigned mode, generated, decoded;
static unsigned char *previous_allocation;
static const char *previous_prompt;
static const unsigned char model[24]={'G','G','U','F'};
#define ARENA UINT64_C(0x80000000)
#define ARENA_BYTES UINT64_C(8589934592)
#define MIB UINT64_C(1048576)
#define MAGIC UINT64_C(0x494d4748414e4431)
#if defined(IMAGE_QUEUE_TEST)
#define CASE_COUNT 5
#elif defined(IMAGE_ALLOCATOR_TEST)
#define CASE_COUNT 10
#else
#define CASE_COUNT 8
#endif

// ------------------------=
// FUNC: number
// DESC: Emits exact binary fields without any runtime logging dependency.
// ------------------=
static void number(uint64_t value) {
    for(unsigned i=0;i<8;i++) {
        while(*(volatile uint32_t *)UINT64_C(0x09000018)&32) {}
        *(volatile uint32_t *)UINT64_C(0x09000000)=(uint8_t)(value>>(i*8));
    }
}
// ------------------------=
// FUNC: record
// DESC: Saves fixed-width lifecycle receipts for the host's structured assertions.
// ------------------=
static void record(uint64_t kind,uint64_t a,uint64_t b,uint64_t c,uint64_t d,uint64_t e) {
    number(MAGIC);number(kind);number(a);number(b);number(c);number(d);number(e);
}
// ------------------------=
// FUNC: finish
// DESC: Stops only this disposable test machine after emitting success or a precise failure.
// ------------------=
static void finish(void) {
    register uint64_t operation __asm__("x0")=0x84000008;
    __asm__ volatile("hvc #0"::"r"(operation):"memory");
    for(;;)__asm__ volatile("wfe");
}
// ------------------------=
// FUNC: require
// DESC: Fails immediately on a state, byte-integrity, cleanup or wrapper-interception mismatch.
// ------------------=
static void require(int condition,uint64_t code) {
    if(!condition){record(9,code,mode,generated,decoded,0);finish();}
}
// ------------------------=
// FUNC: now
// DESC: Supplies controlled absolute time to the unchanged production deadline boundary.
// ------------------=
static uint64_t now(void) {return clock_value;}
// ------------------------=
// FUNC: zero
// DESC: Checks actual private memory erasure through volatile reads.
// ------------------=
static int zero(const void *address,size_t bytes) {
    const volatile uint64_t *words=address;
    for(size_t i=0;i<bytes/8;i++)if(words[i])return 0;
    return 1;
}
#ifdef IMAGE_ALLOCATOR_TEST
// ------------------------=
// FUNC: allocation_case
// DESC: Exercises real native full-width malloc, aligned graph buffers, realloc, reuse and bounded failures.
// ------------------=
static void allocation_case(void) {
    const size_t above=UINT64_C(2147483712), graph=UINT64_C(6979321856);
    if(mode==4){native_malloc(SIZE_MAX);require(0,50);}
    if(mode==5){native_malloc(ARENA_BYTES);require(0,51);}
    if(mode==7){native_realloc(NULL,SIZE_MAX);require(0,52);}
    if(mode==8){native_malloc(PTRDIFF_MAX);require(0,67);}
    size_t bytes=mode==0?UINT64_C(2147483584):(mode==2?graph:above);
    unsigned char *witness=native_malloc(256);
    require(witness!=NULL,53);
    for(size_t i=0;i<256;i++)witness[i]=(unsigned char)(i^0x91);
    unsigned char *large=(mode==2 || mode==6)?native_memalign(64,bytes):native_malloc(bytes);
    require(large && (uintptr_t)large>=ARENA+8*MIB && (uintptr_t)large+bytes<=ARENA+ARENA_BYTES,54);
    if(mode==2 || mode==6)require(!((uintptr_t)large&63),55);
    for(size_t i=0;i<256;i++){large[i]=(unsigned char)(i^0x36);large[bytes-256+i]=(unsigned char)(i^0x63);}
    require(large[0]==0x36 && large[bytes-1]==(unsigned char)(255^0x63),56);
    if(mode==3) {
        large[1024*1024*1024-1]=0xb7;
        large=native_realloc(large,1024*1024*1024);require(large!=NULL,57);
        require(large[1024*1024*1024-1]==0xb7,58);
        large=native_realloc(large,above+128);require(large!=NULL,59);
        require(large[1024*1024*1024-1]==0xb7,60);
        for(size_t i=0;i<256;i++)require(large[i]==(unsigned char)(i^0x36),61);
        bytes=above+128;large[bytes-1]=0x4d;require(large[bytes-1]==0x4d,62);
    }
    struct image_snapshot before,after;image_snapshot(&before);
    require(before.peak_bytes>=bytes+8*MIB && before.peak_bytes<=ARENA_BYTES,63);
    native_free(large);
    unsigned char *again=(mode==2 || mode==6)?native_memalign(64,bytes):native_malloc(bytes);
    require(again!=NULL,64);again[0]=0xc3;again[bytes-1]=0x3c;
    image_snapshot(&after);require(after.peak_bytes==before.peak_bytes,65);
    for(size_t i=0;i<256;i++)require(witness[i]==(unsigned char)(i^0x91),66);
    native_free(again);native_free(witness);
}
#endif
// ------------------------=
// FUNC: __wrap_infinity_image_private_image_generate_latent
// DESC: Exercises actual private allocation and cancellation while producing exact test-owned unscaled latent bits.
// ------------------=
int __wrap_infinity_image_private_image_generate_latent(const char *prompt,uint64_t seed,uint32_t width,
                                                       uint32_t height,float *latent,size_t capacity) {
    ++generated;
    previous_prompt=prompt;
    require(prompt && prompt[0]=='h' && seed==42 && width==256 && height==256,10);
    require((uintptr_t)latent==ARENA+3*MIB && capacity==MIB,11);
    native_phase(IMAGE_LOADING,0);
    previous_allocation=native_malloc(MIB);
    require(previous_allocation!=NULL,12);
    for(size_t i=0;i<MIB;i++)previous_allocation[i]=0xa5;
    for(size_t i=0;i<32*32*4;i++)((uint32_t *)latent)[i]=UINT32_C(0x3f800000)+(i&255);
    struct image_snapshot state;image_snapshot(&state);phase1_peak=state.peak_bytes;
    require(phase1_peak>9*MIB,13);
    native_phase(IMAGE_DENOISING,4);
#if !defined(IMAGE_ALLOCATOR_TEST) && !defined(IMAGE_QUEUE_TEST)
    if(mode==1)require(image_cancel(request_id),14);
    if(mode==2)clock_value=1000;
    if(mode==3)return IMAGE_MODEL;
    if(mode==7)native_fail(IMAGE_ENGINE);
#endif
    return IMAGE_OK;
}
// ------------------------=
// FUNC: __wrap_infinity_image_private_image_decode_latent
// DESC: Verifies copied latent, real allocator reset, erased phase-one memory and retained absolute control state.
// ------------------=
int __wrap_infinity_image_private_image_decode_latent(const float *latent,size_t bytes,uint32_t width,
                                                     uint32_t height,unsigned char *rgb,size_t rgb_bytes) {
    ++decoded;
    require(width==256 && height==256 && bytes==32*32*4*sizeof(float) && rgb_bytes==256*256*3,20);
    require((uintptr_t)latent==ARENA+3*MIB && (uintptr_t)rgb==ARENA,21);
    for(size_t i=0;i<32*32*4;i++)require(((const uint32_t *)latent)[i]==UINT32_C(0x3f800000)+(i&255),22);
    unsigned char *current=native_malloc(128*1024);
    require(current==previous_allocation && zero(current,128*1024),23);
    struct image_snapshot state;image_snapshot(&state);
    require(state.id==request_id && state.peak_bytes==phase1_peak,24);
    for(size_t i=0;i<128*1024;i++)current[i]=0x6b;
    native_phase(IMAGE_DECODING,4);
#ifdef IMAGE_ALLOCATOR_TEST
    allocation_case();
#endif
    for(size_t i=0;i<rgb_bytes;i++)rgb[i]=(unsigned char)(i^0x5a);
#if !defined(IMAGE_ALLOCATOR_TEST) && !defined(IMAGE_QUEUE_TEST)
    if(mode==4)return IMAGE_ENGINE;
    if(mode==5)require(image_cancel(request_id),25);
    if(mode==6)clock_value=1000;
#endif
    return IMAGE_OK;
}
// ------------------------=
// FUNC: one_case
// DESC: Reuses the real production port and verifies terminal output, complete latent/heap erasure and clean retirement.
// ------------------=
static void one_case(unsigned selected) {
#ifdef IMAGE_ALLOCATOR_TEST
    static const unsigned stages[]={IMAGE_READY,IMAGE_READY,IMAGE_READY,IMAGE_READY,
        IMAGE_FAILED,IMAGE_FAILED,IMAGE_READY,IMAGE_FAILED,IMAGE_FAILED,IMAGE_READY};
    static const unsigned errors[]={IMAGE_OK,IMAGE_OK,IMAGE_OK,IMAGE_OK,
        IMAGE_MEMORY,IMAGE_MEMORY,IMAGE_OK,IMAGE_MEMORY,IMAGE_MEMORY,IMAGE_OK};
#else
    static const unsigned stages[]={IMAGE_READY,IMAGE_CANCELLED,IMAGE_FAILED,IMAGE_FAILED,
        IMAGE_FAILED,IMAGE_CANCELLED,IMAGE_FAILED,IMAGE_FAILED};
    static const unsigned errors[]={IMAGE_OK,IMAGE_OK,IMAGE_DEADLINE,IMAGE_MODEL,
        IMAGE_ENGINE,IMAGE_OK,IMAGE_DEADLINE,IMAGE_ENGINE};
#endif
    mode=selected;request_id=selected+1;clock_value=1;generated=0;decoded=0;
    require(image_prepare(request_id,"handoff",7,42,256,256,1000)==IMAGE_OK,30);
    image_execute();
    struct image_snapshot state;image_snapshot(&state);
    require(state.id==request_id && state.stage==stages[mode] && state.error==errors[mode],31);
#ifdef IMAGE_ALLOCATOR_TEST
    require(generated==1 && decoded==1,32);
    require(state.peak_bytes>=phase1_peak && state.peak_bytes<=ARENA_BYTES,33);
#else
    require(generated==1 && decoded==(mode==0 || (mode>=4 && mode<=6)),32);
    require(state.peak_bytes==phase1_peak && state.peak_bytes<16*MIB,33);
#endif
    require(zero((void *)(ARENA+3*MIB),MIB),34);
    require(zero((void *)(ARENA+8*MIB),state.peak_bytes-8*MIB),35);
    size_t length=0;const unsigned char *rgb=image_rgb(request_id,&length);
    if(stages[mode]==IMAGE_READY) {
        require(rgb && length==256*256*3,36);
        for(size_t i=0;i<length;i++)require(rgb[i]==(unsigned char)(i^0x5a),37);
    } else require(!rgb && zero((void *)ARENA,4*MIB),38);
    require(image_release(request_id),39);
    require(zero((void *)ARENA,4*MIB),40);
    uint64_t peak=state.peak_bytes;
    image_snapshot(&state);require(state.stage==IMAGE_IDLE,41);
    record(1,mode,stages[mode],errors[mode],peak,decoded);
}
#ifdef IMAGE_QUEUE_TEST
// ------------------------=
// FUNC: queued_case
// DESC: Exercises the production queued settlement at exact cadence/deadline boundaries without requiring a worker for cancellation.
// ------------------=
static void queued_case(unsigned selected) {
    static const unsigned stages[]={IMAGE_READY,IMAGE_CANCELLED,IMAGE_FAILED,IMAGE_CANCELLED,IMAGE_READY};
    static const unsigned errors[]={IMAGE_OK,IMAGE_OK,IMAGE_DEADLINE,IMAGE_OK,IMAGE_OK};
    mode=selected;request_id=100+selected;clock_value=1;generated=0;decoded=0;
    const uint64_t deadline=200000001;
    require(image_prepare(request_id,"handoff",7,42,256,256,deadline)==IMAGE_OK,70);
    require(image_prepare(request_id+1,"replacement",11,42,256,256,deadline)==IMAGE_BUSY,71);
    require(!image_cancel(request_id+1)&&!image_release(request_id+1),72);
    require(image_poll_queued(request_id+1)==2,73);
    struct image_snapshot state;image_snapshot(&state);require(state.id==request_id&&state.stage==IMAGE_QUEUED,74);
    require(image_poll_queued(request_id)==0,75);
    if(selected==0) {
        clock_value=50000000;require(image_poll_queued(request_id)==0,76);
        clock_value=50000001;require(image_poll_queued(request_id)==1,77);
        require(image_poll_queued(request_id)==0,78);
        clock_value=100000000;require(image_poll_queued(request_id)==0,79);
        clock_value=100000001;require(image_poll_queued(request_id)==1,80);
        image_execute();
    } else if(selected==4) {
        clock_value=50000001;require(image_poll_queued(request_id)==1,81);image_execute();
    } else {
        if(selected!=2)require(image_cancel(request_id),82);
        clock_value=selected==1?2:deadline;
        require(image_poll_queued(request_id)==2,83);
        image_execute(); // A late direct call cannot execute a terminal request.
        require(generated==0&&decoded==0,84);
    }
    image_snapshot(&state);require(state.id==request_id&&state.stage==stages[selected]&&state.error==errors[selected],85);
    require(previous_prompt&&zero(previous_prompt,4096)&&previous_prompt[4096]==0,86);
    require(zero((void *)(ARENA+3*MIB),MIB),87);
    if(state.peak_bytes>=8*MIB)require(zero((void *)(ARENA+8*MIB),state.peak_bytes-8*MIB),88);
    if(selected==0||selected==4)require(generated==1&&decoded==1,89);
    else require(state.peak_bytes==0,90);
    uint64_t peak=state.peak_bytes;require(image_release(request_id),91);
    require(zero((void *)ARENA,4*MIB),92);image_snapshot(&state);require(state.id==0&&state.stage==IMAGE_IDLE,93);
    record(1,mode,stages[mode],errors[mode],peak,decoded);
}
#endif
// ------------------------=
// FUNC: fault
// DESC: Records hardware exceptions as failed lifecycle evidence.
// ------------------=
void fault(void) {
    uint64_t pc,syndrome,address;
    __asm__ volatile("mrs %0,elr_el1\nmrs %1,esr_el1\nmrs %2,far_el1":"=r"(pc),"=r"(syndrome),"=r"(address));
    record(8,pc,syndrome,address,mode,0);finish();
}
// ------------------------=
// FUNC: main
// DESC: Establishes normal RAM and executes all real-port handoff and terminal-cleanup cases without loading a model.
// ------------------=
void main(void) {
    table[0]=1|(1<<10);
    for(unsigned i=1;i<12;i++)table[i]=(uint64_t)i*0x40000000|1|(1<<2)|(3<<8)|(1<<10);
    uint64_t tcr=25|(1<<8)|(1<<10)|(3<<12)|(1<<23)|(UINT64_C(2)<<32);
    __asm__ volatile("msr mair_el1,%0\nmsr tcr_el1,%1\nmsr ttbr0_el1,%2\ndsb sy\nisb\ntlbi vmalle1\ndsb sy\nisb"
        ::"r"(UINT64_C(0xff00)),"r"(tcr),"r"(table):"memory");
    uint64_t sctlr;__asm__ volatile("mrs %0,sctlr_el1":"=r"(sctlr));sctlr|=1|(1<<2)|(1<<12);
    __asm__ volatile("msr sctlr_el1,%0\nisb"::"r"(sctlr):"memory");
    require(image_configure(model,sizeof(model),(void *)ARENA,ARENA_BYTES,now)==IMAGE_OK,1);
    for(unsigned i=0;i<CASE_COUNT;i++) {
#ifdef IMAGE_QUEUE_TEST
        queued_case(i);
#else
        one_case(i);
#endif
    }
    record(2,CASE_COUNT,0,0,0,0);finish();
}
// ------------------------=
// FUNC: _start
// DESC: Initializes private stack, exception vectors and floating-point access before the native lifecycle fixture.
// ------------------=
__asm__(".section .text.entry,\"ax\"\n.global _start\n_start:\n"
        "msr daifset,#15\nldr x0,=0x47000000\nmov sp,x0\n"
        "adr x0,image_probe_vectors\nmsr vbar_el1,x0\n"
        "mov x0,#0x300000\nmsr cpacr_el1,x0\nisb\nbl main\nb .\n"
        ".balign 2048\nimage_probe_vectors:\n.rept 16\nb fault\n.space 124\n.endr\n");
