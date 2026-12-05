/* Runs actual production ARM dot kernels against the previous strict code generation. */
#include <stdint.h>
#include <stddef.h>
#include "ggml-quants.h"

typedef void (*Dot)(int, float *, size_t, const void *, size_t, const void *, size_t, int);
extern void old_ggml_vec_dot_f32(int,float *,size_t,const void *,size_t,const void *,size_t,int);
extern void old_ggml_vec_dot_f16(int,float *,size_t,const void *,size_t,const void *,size_t,int);
extern void old_ggml_vec_dot_q4_0_q8_0(int,float *,size_t,const void *,size_t,const void *,size_t,int);
extern void new_infinity_image_private_ggml_vec_dot_f32(int,float *,size_t,const void *,size_t,const void *,size_t,int);
extern void new_infinity_image_private_ggml_vec_dot_f16(int,float *,size_t,const void *,size_t,const void *,size_t,int);
extern void new_infinity_image_private_ggml_vec_dot_q4_0_q8_0(int,float *,size_t,const void *,size_t,const void *,size_t,int);
extern int new_infinity_image_private_image_cpu_supported(void);
static unsigned char left[8192] __attribute__((aligned(64))), right[8192] __attribute__((aligned(64)));
static uint64_t table[512] __attribute__((aligned(4096)));
static uint64_t frequency, cases;
static volatile float sink;
#define MAGIC UINT64_C(0x494d474d41544831)

// ------------------------=
// FUNC: number
// DESC: Writes one exact binary evidence field through the disposable guest UART.
// ------------------=
static void number(uint64_t value) {
    for (unsigned i=0;i<8;++i) {
        while (*(volatile uint32_t *)UINT64_C(0x09000018)&32) {}
        *(volatile uint32_t *)UINT64_C(0x09000000)=(uint8_t)(value>>(i*8));
    }
}
// ------------------------=
// FUNC: record
// DESC: Emits fixed-width typed numeric or timing results without treating prose as evidence.
// ------------------=
static void record(uint64_t kind,uint64_t format,uint64_t n,uint64_t offset,
                   uint64_t old_time,uint64_t new_time,uint64_t a,uint64_t b) {
    number(MAGIC);number(kind);number(format);number(n);number(offset);
    number(old_time);number(new_time);number(a);number(b);
}
// ------------------------=
// FUNC: finish
// DESC: Powers down only the private math guest after success or a precise failure record.
// ------------------=
static void finish(void) {
    register uint64_t operation __asm__("x0")=0x84000008;
    __asm__ volatile("hvc #0"::"r"(operation):"memory");
    for (;;) __asm__ volatile("wfe");
}
// ------------------------=
// FUNC: require
// DESC: Stops immediately on a numeric, memory-policy or hardware contract failure.
// ------------------=
static void require(int condition,uint64_t code) {
    if (!condition) {record(9,code,0,0,0,0,0,0);finish();}
}
// ------------------------=
// FUNC: old_image_assert
// DESC: Converts an actual baseline GGML assertion into a failed binary receipt.
// ------------------=
void old_image_assert(const char *file,unsigned line) {(void)file;require(0,10000+line);}
// ------------------------=
// FUNC: ticks
// DESC: Reads the physical guest execution counter with compiler and instruction ordering.
// ------------------=
static uint64_t ticks(void) {
    uint64_t value;__asm__ volatile("isb\nmrs %0,cntvct_el0":"=r"(value)::"memory");return value;
}
// ------------------------=
// FUNC: half
// DESC: Encodes exactly representable test values independently of either GGML implementation.
// ------------------=
static uint16_t half(float value) {
    union {__fp16 value;uint16_t bits;} result;result.value=(__fp16)value;return result.bits;
}
// ------------------------=
// FUNC: bits
// DESC: Preserves the returned floating-point bits for strict old/new comparison.
// ------------------=
static uint32_t bits(float value) {union {float value;uint32_t bits;} result={.value=value};return result.bits;}
// ------------------------=
// FUNC: elapsed
// DESC: Measures a bounded series of real external kernel calls without optimizing away their outputs.
// ------------------=
static uint64_t elapsed(Dot dot,int n,const void *x,const void *y) {
    float result;uint64_t start=ticks();
    for (unsigned i=0;i<8192;++i) {dot(n,&result,0,x,0,y,0,1);sink=result;}
    uint64_t delta=ticks()-start;return delta/frequency*1000000000+(delta%frequency)*1000000000/frequency;
}
// ------------------------=
// FUNC: compare
// DESC: Checks real F32, F16 and Q4 kernels against independent exact-value dot products at aligned and non-vector-aligned addresses.
// ------------------=
static void compare(unsigned format,int n,unsigned offset) {
    static Dot before[]={old_ggml_vec_dot_f32,old_ggml_vec_dot_f16,old_ggml_vec_dot_q4_0_q8_0};
    static Dot after[]={new_infinity_image_private_ggml_vec_dot_f32,new_infinity_image_private_ggml_vec_dot_f16,
                       new_infinity_image_private_ggml_vec_dot_q4_0_q8_0};
    unsigned alignment=format?2:4;
    unsigned char *x=left+offset*alignment,*y=right+offset*3*alignment;
    require((uintptr_t)x%alignment==0 && (uintptr_t)y%alignment==0,1);
    if (offset) require((uintptr_t)x%16 && (uintptr_t)y%16,2);
    double reference=0;
    if (format<2) {
        for (int i=0;i<n;++i) {
            float a=((i*7+3)%31-15)/16.0f,b=((i*11+5)%37-18)/32.0f;
            if (!format) {((float *)x)[i]=a;((float *)y)[i]=b;}
            else {((uint16_t *)x)[i]=half(a);((uint16_t *)y)[i]=half(b);}
            reference+=(double)a*b;
        }
    } else {
        block_q4_0 *qx=(void *)x;block_q8_0 *qy=(void *)y;
        for (int block=0;block<n/32;++block) {
            float sx=(block%3+1)/32.0f,sy=(block%5+1)/64.0f;
            qx[block].d=half(sx);qy[block].d=half(sy);
            for (int i=0;i<32;++i) qy[block].qs[i]=(int8_t)((block*13+i*7)%251-125);
            for (int i=0;i<16;++i) {
                unsigned lo=(block*5+i*3)%16,hi=(block*7+i*11)%16;
                qx[block].qs[i]=(uint8_t)(lo|(hi<<4));
                reference+=(double)((int)lo-8)*sx*qy[block].qs[i]*sy;
                reference+=(double)((int)hi-8)*sx*qy[block].qs[i+16]*sy;
            }
        }
    }
    float old_value,new_value;
    before[format](n,&old_value,0,x,0,y,0,1);after[format](n,&new_value,0,x,0,y,0,1);
    require(bits(old_value)==bits(new_value),10+format);
    double error=(double)new_value-reference;if(error<0)error=-error;
    require(error<0.00001,20+format);
    record(1,format,n,offset,0,0,bits(old_value),bits(new_value));++cases;
    if(n==1024) {
        for (unsigned round=0;round<3;++round) {
            uint64_t old_time,new_time;
            if(round&1){new_time=elapsed(after[format],n,x,y);old_time=elapsed(before[format],n,x,y);}
            else {old_time=elapsed(before[format],n,x,y);new_time=elapsed(after[format],n,x,y);}
            record(2,format,n,offset,old_time,new_time,round,8192);
        }
    }
}
// ------------------------=
// FUNC: fault
// DESC: Saves a genuine guest hardware fault instead of allowing a misleading timeout.
// ------------------=
void fault(void) {
    uint64_t pc,syndrome,address;
    __asm__ volatile("mrs %0,elr_el1\nmrs %1,esr_el1\nmrs %2,far_el1":"=r"(pc),"=r"(syndrome),"=r"(address));
    record(9,99,pc,syndrome,address,0,0,0);finish();
}
// ------------------------=
// FUNC: main
// DESC: Establishes normal cached RAM, verifies the real CPU guard, and measures unchanged production arithmetic.
// ------------------=
void main(void) {
    table[0]=1|(1<<10);table[1]=UINT64_C(0x40000000)|1|(1<<2)|(3<<8)|(1<<10);
    uint64_t control=25|(1<<8)|(1<<10)|(3<<12)|(1<<23)|(UINT64_C(2)<<32),sctlr;
    __asm__ volatile("msr mair_el1,%0\nmsr tcr_el1,%1\nmsr ttbr0_el1,%2\ndsb sy\nisb\ntlbi vmalle1\ndsb sy\nisb"
                     ::"r"(UINT64_C(0xff00)),"r"(control),"r"(table):"memory");
    __asm__ volatile("mrs %0,sctlr_el1":"=r"(sctlr));sctlr=(sctlr|1|(1<<2)|(1<<12))&~UINT64_C(2);
    __asm__ volatile("msr sctlr_el1,%0\nisb"::"r"(sctlr):"memory");
    require(new_infinity_image_private_image_cpu_supported(),3);
    __asm__ volatile("mrs %0,cntfrq_el0":"=r"(frequency));
    static const int lengths[]={1,15,16,63,64,127,512,1024};
    for(unsigned offset=0;offset<2;++offset)
        for(unsigned format=0;format<3;++format)
            for(unsigned i=0;i<sizeof(lengths)/sizeof(lengths[0]);++i)
                if(format<2 || lengths[i]%64==0)compare(format,lengths[i],offset);
    record(3,cases,0,0,0,0,0,0);finish();
}
// ------------------------=
// FUNC: _start
// DESC: Starts a disposable native-only math guest with independent stack and exception vectors.
// ------------------=
__asm__(".section .text.entry,\"ax\"\n.global _start\n_start:\n"
        "msr daifset,#15\nldr x0,=0x47000000\nmov sp,x0\n"
        "adr x0,math_vectors\nmsr vbar_el1,x0\nmov x0,#0x300000\nmsr cpacr_el1,x0\nisb\nbl main\nb .\n"
        ".balign 2048\nmath_vectors:\n.rept 16\nb fault\n.space 124\n.endr\n");
