/* Disposable native startup adapter; no installed OS services are replaced. */
#include <stdint.h>
#include <stddef.h>
static uint64_t table[512] __attribute__((aligned(4096)));
static void (*worker)(void *);
// ------------------------=
// FUNC: probe_main
// DESC: Enters the freestanding Rust production-engine probe.
// ------------------=
extern void probe_main(void);
// ------------------------=
// FUNC: probe_ap_start
// DESC: Establishes the private AP stack before entering the worker callback.
// ------------------=
extern void probe_ap_start(void);
// ------------------------=
// FUNC: probe_word
// DESC: Emits exact little-endian binary evidence over the disposable UART.
// ------------------=
void probe_word(uint64_t value){for(unsigned i=0;i<8;i++){while(*(volatile uint32_t*)0x09000018&32){} *(volatile uint32_t*)0x09000000=(uint8_t)(value>>(i*8));}}
// ------------------------=
// FUNC: probe_finish
// DESC: Powers off this private probe through PSCI.
// ------------------=
void probe_finish(void){register uint64_t x0 __asm__("x0")=0x84000008;__asm__ volatile("hvc #0"::"r"(x0):"memory");for(;;)__asm__ volatile("wfe");}
// ------------------------=
// FUNC: probe_fault
// DESC: Records native exception registers before terminating the probe.
// ------------------=
void probe_fault(void){uint64_t esr,elr;__asm__ volatile("mrs %0,esr_el1\nmrs %1,elr_el1":"=r"(esr),"=r"(elr));probe_word(0x424f4e5341493031);probe_word(9);probe_word(2);probe_word(esr);probe_word(elr);probe_finish();}
// ------------------------=
// FUNC: setup
// DESC: Enables cached normal RAM and device MMIO identically on every disposable CPU.
// ------------------=
static void setup(void){uint64_t control=25|(1<<8)|(1<<10)|(3<<12)|(1<<23)|(UINT64_C(2)<<32),sctlr;
__asm__ volatile("msr mair_el1,%0\nmsr tcr_el1,%1\nmsr ttbr0_el1,%2\ndsb sy\nisb\ntlbi vmalle1\ndsb sy\nisb"::"r"(UINT64_C(0xff00)),"r"(control),"r"(table):"memory");
__asm__ volatile("mrs %0,sctlr_el1":"=r"(sctlr));sctlr=sctlr|1|2|(1<<2)|(1<<12);__asm__ volatile("msr sctlr_el1,%0\nisb"::"r"(sctlr):"memory");}
// ------------------------=
// FUNC: probe_ap_main
// DESC: Enters the unmodified production worker callback on a private native CPU stack.
// ------------------=
void probe_ap_main(uint64_t cpu){setup();worker((void*)(uintptr_t)cpu);probe_fault();}
// ------------------------=
// FUNC: start
// DESC: Admits exactly six matrix workers through the production bridge callback contract.
// ------------------=
static uint64_t start(void(*entry)(void*),uint64_t max){if(max<6)probe_fault();worker=entry;__asm__ volatile("dmb ish":::"memory");for(uint64_t cpu=1;cpu<=6;cpu++){
register uint64_t x0 __asm__("x0")=0xc4000003,x1 __asm__("x1")=cpu,x2 __asm__("x2")=(uintptr_t)probe_ap_start,x3 __asm__("x3")=cpu;
__asm__ volatile("hvc #0":"+r"(x0):"r"(x1),"r"(x2),"r"(x3):"memory");if(x0)probe_fault();}return 6;}
// ------------------------=
// FUNC: probe_bridge
// DESC: Exposes only the test-owned startup adapter expected by native worker initialization.
// ------------------=
uint64_t probe_bridge(void){static struct{uint64_t version;void*start;}bridge={1,start};return(uintptr_t)&bridge;}
// ------------------------=
// FUNC: boot
// DESC: Initializes shared translation entries before entering the native Rust probe.
// ------------------=
void boot(void){table[0]=1|(1<<10);for(unsigned i=1;i<18;i++)table[i]=(uint64_t)i*0x40000000|1|(1<<2)|(3<<8)|(1<<10);setup();probe_main();probe_finish();}
// ------------------------=
// FUNC: memcmp
// DESC: Compares exact byte sequences for native model metadata parsing.
// ------------------=
int memcmp(const void*a,const void*b,size_t n){for(size_t i=0;i<n;i++){int d=((const unsigned char*)a)[i]-((const unsigned char*)b)[i];if(d)return d;}return 0;}
// ------------------------=
// FUNC: bcmp
// DESC: Provides core's byte-equality ABI through the same bounded implementation.
// ------------------=
int bcmp(const void*a,const void*b,size_t n){return memcmp(a,b,n);}
// ------------------------=
// FUNC: _start / probe_ap_start
// DESC: Establishes independent native stacks, FP access and fault vectors before C startup.
// ------------------=
__asm__(".section .text.entry,\"ax\"\n.global _start\n_start:\nmsr daifset,#15\nldr x0,=0x47000000\nmov sp,x0\nadr x0,probe_vectors\nmsr vbar_el1,x0\nmov x0,#0x300000\nmsr cpacr_el1,x0\nisb\nbl boot\nb .\n.balign 2048\nprobe_vectors:\n.rept 16\nb probe_fault\n.space 124\n.endr\n.text\n.global probe_ap_start\nprobe_ap_start:\nmsr daifset,#15\nmov x19,x0\nlsl x1,x0,#20\nldr x2,=0x46000000\nadd x1,x1,x2\nmov sp,x1\nadr x0,probe_vectors\nmsr vbar_el1,x0\nmov x0,#0x300000\nmsr cpacr_el1,x0\nisb\nmov x0,x19\nbl probe_ap_main\nb .\n");
