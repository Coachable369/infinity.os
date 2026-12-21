/* ARM firmware bus adapters for native kernel HCI management. */
static EFI_BOOT_SERVICES *bt_boot;
static EFI_HANDLE bt_image;
static EFI_PCI_IO_PROTOCOL *bt_pci;
static EFI_HANDLE bt_pci_handle;
#include "bcm4388_platform.h"
static EFI_HANDLE bt_handle;
static uint8_t bt_endpoint, bt_acl_in, bt_acl_out;

typedef struct InfinityBluetoothHc InfinityBluetoothHc;
typedef EFI_STATUS (EFIAPI *InfinityHciTransfer)(InfinityBluetoothHc *, size_t *, void *, size_t);
struct InfinityBluetoothHc {
    InfinityHciTransfer send_command, receive_event;
    void *async_receive_event;
    InfinityHciTransfer send_acl, receive_acl;
};
static EFI_HANDLE bt_hc_handle;
static EFI_GUID bt_hc_guid={0xb3930571,0xbeba,0x4fc5,{0x92,0x03,0x94,0x27,0x24,0x2e,0x6a,0x43}};

// ------------------------=
// FUNC: bt_probe_pcie
// DESC: Identifies a Broadcom BCM4388 Bluetooth function on the guest PCI bus, including an uninitialized radio.
// ------------------=
static int bt_probe_pcie(void) {
    EFI_GUID guid=pci_io_guid;
    EFI_HANDLE *handles=NULL;
    size_t count=0;
    int found=0;
    if (bt_boot->locate_handle_buffer(EFI_BY_PROTOCOL,&guid,NULL,&count,&handles)!=EFI_SUCCESS) return 0;
    for (size_t i=0; i<count && !found; ++i) {
        EFI_PCI_IO_PROTOCOL *pci=NULL;
        uint32_t cfg[3]={0};
        if (bt_boot->handle_protocol(handles[i],&guid,(void **)&pci)==EFI_SUCCESS && pci && pci->pci.read &&
            pci->pci.read(pci,2,0,3,cfg)==EFI_SUCCESS &&
            cfg[0]==0x5f7214e4 && (cfg[2]>>16)==0x0280) { bt_pci=pci; bt_pci_handle=handles[i]; found=1; }
    }
    bt_boot->free_pool(handles);
    return found;
}

// ------------------------=
// FUNC: bt_bind_hc
// DESC: Binds the firmware-published packet interface regardless of controller attachment bus.
// ------------------=
static int bt_bind_hc(void) {
    EFI_HANDLE *handles=NULL;
    size_t count=0;
    bt_hc_handle=NULL;
    if (bt_boot->locate_handle_buffer(EFI_BY_PROTOCOL,&bt_hc_guid,NULL,&count,&handles)!=EFI_SUCCESS) return 0;
    for (size_t i=0; i<count && !bt_hc_handle; ++i) {
        InfinityBluetoothHc *hc=NULL;
        if (bt_boot->handle_protocol(handles[i],&bt_hc_guid,(void **)&hc)==EFI_SUCCESS && hc &&
            hc->send_command && hc->receive_event && hc->send_acl && hc->receive_acl) bt_hc_handle=handles[i];
    }
    bt_boot->free_pool(handles);
    return bt_hc_handle!=NULL;
}
// ------------------------=
// FUNC: bt_exchange
// DESC: Binds a USB Bluetooth control interface and transfers bounded HCI commands or interrupt events.
// ------------------=
static int64_t EFIAPI bt_exchange(uint32_t operation, uint8_t *data, size_t length) {
    EFI_GUID guid={0x2b2f68d6,0x0cd2,0x44cf,{0x8e,0x8b,0xbb,0xa2,0x0b,0x1b,0x5b,0x75}};
    EFI_USB_IO_PROTOCOL *usb=NULL;
    if (!bt_boot) return -1;
    if (operation>=10 && operation<=14) return bcm_platform(operation,data,length);
    if (operation==0) {
        EFI_HANDLE *handles=NULL;
        size_t count=0;
        bt_handle=NULL;
        if (bt_bind_hc()) return 0;
        if (bt_boot->locate_handle_buffer(EFI_BY_PROTOCOL,&guid,NULL,&count,&handles)!=EFI_SUCCESS) return bt_probe_pcie() ? -2 : -1;
        for (size_t i=0;i<count && !bt_handle;i++) {
            EFI_USB_INTERFACE_DESCRIPTOR intf;
            if (bt_boot->handle_protocol(handles[i],&guid,(void **)&usb)!=EFI_SUCCESS || !usb ||
                !usb->control_transfer || !usb->sync_interrupt_transfer ||
                usb->get_interface_descriptor(usb,&intf)!=EFI_SUCCESS || intf.interface_number!=0 ||
                intf.interface_class!=0xe0 || intf.interface_subclass!=1 || intf.interface_protocol!=1) continue;
            bt_endpoint=bt_acl_in=bt_acl_out=0;
            for (uint8_t j=0;j<intf.num_endpoints;j++) {
                EFI_USB_ENDPOINT_DESCRIPTOR ep;
                if (usb->get_endpoint_descriptor(usb,j,&ep)!=EFI_SUCCESS) continue;
                if ((ep.attributes&3)==3 && (ep.endpoint_address&0x80)) bt_endpoint=ep.endpoint_address;
                if ((ep.attributes&3)==2) {
                    if (ep.endpoint_address&0x80) bt_acl_in=ep.endpoint_address;
                    else bt_acl_out=ep.endpoint_address;
                }
            }
            if (bt_endpoint) bt_handle=handles[i];
        }
        bt_boot->free_pool(handles);
        return bt_handle ? 0 : (bt_probe_pcie() ? -2 : -1);
    }
    if (bt_hc_handle && data && length && length<=1028 && operation>=1 && operation<=4) {
        InfinityBluetoothHc *hc=NULL;
        if (bt_boot->handle_protocol(bt_hc_handle,&bt_hc_guid,(void **)&hc)!=EFI_SUCCESS || !hc) return -1;
        InfinityHciTransfer fn=operation==1 ? hc->send_command : operation==2 ? hc->receive_event :
            operation==3 ? hc->send_acl : hc->receive_acl;
        int sending=(operation==1 || operation==3);
        size_t transferred=length;
        EFI_STATUS status=fn(hc,&transferred,data,sending ? 10 : 1);
        if (!sending && status==0x8000000000000012ULL) return 0;
        if (status!=EFI_SUCCESS || transferred>length || (sending && transferred!=length)) return -1;
        return operation==1 ? 0 : (int64_t)transferred;
    }
    if (!bt_handle || !data || bt_boot->handle_protocol(bt_handle,&guid,(void **)&usb)!=EFI_SUCCESS || !usb) return -1;
    uint32_t result=0;
    if (operation==1 && length>=3 && length<=258 && data[2]==length-3) {
        EFI_USB_DEVICE_REQUEST req={0x20,0,0,0,(uint16_t)length};
        return usb->control_transfer(usb,&req,1,10,data,length,&result)==EFI_SUCCESS && !result ? 0 : -1;
    }
    if ((operation==3 || operation==4) && usb->bulk_transfer && bt_acl_in && bt_acl_out && length>=4 && length<=1028) {
        typedef EFI_STATUS (EFIAPI *Bulk)(EFI_USB_IO_PROTOCOL *,uint8_t,void *,size_t *,size_t,uint32_t *);
        size_t requested=length;
        EFI_STATUS status=((Bulk)usb->bulk_transfer)(usb,operation==3 ? bt_acl_out : bt_acl_in,data,&length,operation==3 ? 10 : 1,&result);
        if (operation==4 && status==0x8000000000000012ULL) return 0;
        if (status!=EFI_SUCCESS || result || length>requested) return -1;
        if (operation==3 && length!=requested) return -1;
        return (int64_t)length;
    }
    if (operation==2 && length==257) {
        typedef EFI_STATUS (EFIAPI *Read)(EFI_USB_IO_PROTOCOL *,uint8_t,void *,size_t *,size_t,uint32_t *);
        EFI_STATUS status=((Read)usb->sync_interrupt_transfer)(usb,bt_endpoint,data,&length,1,&result);
        if (status==0x8000000000000012ULL) return 0;
        return status==EFI_SUCCESS && !result && length<=257 ? (int64_t)length : -1;
    }
    return -1;
}
