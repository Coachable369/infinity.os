/* Retained-firmware USB transport for standard Bluetooth HCI controllers. */
static EFI_BOOT_SERVICES *bt_boot;
static EFI_HANDLE bt_handle;
static uint8_t bt_endpoint, bt_acl_in, bt_acl_out;

// ------------------------=
// FUNC: bt_exchange
// DESC: Binds a USB Bluetooth control interface and transfers bounded HCI commands or interrupt events.
// ------------------=
static int64_t EFIAPI bt_exchange(uint32_t operation, uint8_t *data, size_t length) {
    EFI_GUID guid={0x2b2f68d6,0x0cd2,0x44cf,{0x8e,0x8b,0xbb,0xa2,0x0b,0x1b,0x5b,0x75}};
    EFI_USB_IO_PROTOCOL *usb=NULL;
    if (!bt_boot) return -1;
    if (operation==0) {
        EFI_HANDLE *handles=NULL;
        size_t count=0;
        bt_handle=NULL;
        if (bt_boot->locate_handle_buffer(EFI_BY_PROTOCOL,&guid,NULL,&count,&handles)!=EFI_SUCCESS) return -1;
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
        return bt_handle ? 0 : -1;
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
