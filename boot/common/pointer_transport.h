#ifndef INFINITY_POINTER_TRANSPORT_H
#define INFINITY_POINTER_TRANSPORT_H
#define INFINITY_EXCLUSIVE_ASYNC_POINTER UINT32_C(0x50545231)

// ------------------------=
// FUNC: infinity_claim_pointer_endpoint
// DESC: Removes the firmware's competing interrupt reader before handing a mouse endpoint to native input; returns -1 on failure, 0 for synchronous input or 1 for asynchronous input.
// ------------------=
static int infinity_claim_pointer_endpoint(EFI_USB_IO_PROTOCOL *usb, uint8_t endpoint,
    uint8_t interval, size_t packet_size, EFI_USB_INTERRUPT_CALLBACK callback, void *context) {
    if (!usb || !usb->async_interrupt_transfer) return -1;
    EFI_STATUS cancelled = usb->async_interrupt_transfer(usb, endpoint, 0, 0, 0, NULL, NULL);
    if (callback && usb->async_interrupt_transfer(usb, endpoint, 1, interval,
            packet_size, callback, context) == EFI_SUCCESS) return 1;
    // A successful cancellation (or an absent transfer) permits the bounded
    // synchronous fallback. Otherwise retain firmware ownership: two readers
    // racing for one endpoint lose press/release pairs.
    if (cancelled == EFI_SUCCESS || cancelled == UINT64_C(0x800000000000000e))
        return usb->sync_interrupt_transfer ? 0 : -1;
    return -1;
}
#endif
