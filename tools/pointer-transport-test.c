#include <assert.h>
#include <stddef.h>
#include <stdint.h>
#define EFI_SUCCESS 0
#define BUSY UINT64_C(0x8000000000000002)
#define FAILURE UINT64_C(0x8000000000000007)
#define ABSENT UINT64_C(0x800000000000000e)
typedef uint64_t EFI_STATUS;
typedef struct EFI_USB_IO_PROTOCOL EFI_USB_IO_PROTOCOL;
typedef EFI_STATUS (*EFI_USB_INTERRUPT_CALLBACK)(void *, size_t, void *, uint32_t);
struct EFI_USB_IO_PROTOCOL {
    EFI_STATUS (*async_interrupt_transfer)(EFI_USB_IO_PROTOCOL *,uint8_t,uint8_t,size_t,size_t,EFI_USB_INTERRUPT_CALLBACK,void *);
    void *sync_interrupt_transfer;
};
#include "../boot/common/pointer_transport.h"
#include "../boot/common/pointer_edges.h"
static int owner, calls, deny_cancel, deny_start;
static EFI_USB_INTERRUPT_CALLBACK reader;
static void *reader_context;
static InfinityPointerEdges edges;

// ------------------------=
// FUNC: receive
// DESC: Routes actual report transitions into the shared production firmware queue.
// ------------------=
static EFI_STATUS receive(void *data,size_t length,void *context,uint32_t status) {
    assert(length==3 && status==0);
    infinity_pointer_edge(context,*(uint8_t *)data);
    return EFI_SUCCESS;
}
// ------------------------=
// FUNC: transfer
// DESC: Models UEFI's single interrupt reader per endpoint, including takeover failure and unsupported asynchronous delivery.
// ------------------=
static EFI_STATUS transfer(EFI_USB_IO_PROTOCOL *usb,uint8_t endpoint,uint8_t start,size_t interval,size_t size,EFI_USB_INTERRUPT_CALLBACK callback,void *context) {
    (void)usb; assert(endpoint==0x81); ++calls;
    if (!start) {
        assert(interval==0 && size==0 && callback==NULL && context==NULL);
        if (deny_cancel) return FAILURE;
        if (!owner) return ABSENT;
        owner=0;reader=NULL;return EFI_SUCCESS;
    }
    assert(interval==10 && size==8 && callback!=NULL);
    if(owner) return BUSY;
    if(deny_start) return FAILURE;
    owner=2;reader=callback;reader_context=context;return EFI_SUCCESS;
}
// ------------------------=
// FUNC: main
// DESC: Verifies exclusive ownership, preserved clicks, synchronous tablets, absent transfers and fail-safe firmware fallback.
// ------------------=
int main(void) {
    EFI_USB_IO_PROTOCOL usb={transfer,(void *)(uintptr_t)1};
    owner=1;
    assert(transfer(&usb,0x81,1,10,8,receive,&edges)==BUSY);
    calls=0;
    assert(infinity_claim_pointer_endpoint(&usb,0x81,10,8,receive,&edges)==1);
    assert(calls==2 && owner==2);
    for(int i=0;i<6;++i){uint8_t report[3]={(uint8_t)(1-i%2),0,0};reader(report,3,reader_context,0);}
    assert(edges.write==6);
    for(int i=0;i<6;++i) assert(edges.buttons[i]==1-i%2);
    owner=1;calls=0;
    assert(infinity_claim_pointer_endpoint(&usb,0x81,10,8,NULL,&edges)==0);
    assert(calls==1 && owner==0);
    assert(infinity_claim_pointer_endpoint(&usb,0x81,10,8,NULL,&edges)==0);
    owner=1;deny_start=1;
    assert(infinity_claim_pointer_endpoint(&usb,0x81,10,8,receive,&edges)==0 && owner==0);
    owner=1;deny_cancel=1;
    assert(infinity_claim_pointer_endpoint(&usb,0x81,10,8,receive,&edges)==-1 && owner==1);
    assert(infinity_claim_pointer_endpoint(&usb,0x81,10,8,NULL,&edges)==-1 && owner==1);
    usb.async_interrupt_transfer=NULL;
    assert(infinity_claim_pointer_endpoint(&usb,0x81,10,8,receive,&edges)==-1);
    return 0;
}
