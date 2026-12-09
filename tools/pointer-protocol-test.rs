#![allow(dead_code)]

#[path = "../kernel/drivers/input/pointer.rs"]
mod pointer;
#[path = "../kernel/ui/input_batch.rs"]
mod input_batch;
#[path = "../kernel/drivers/input/buffer.rs"]
mod buffer;

use pointer::{
    decode_ps2_packet, decode_usb_absolute_pointer, decode_usb_boot_mouse, PointerButtonArbiter,
    PointerCapabilities, BUTTON_BACK, BUTTON_FORWARD, BUTTON_LEFT, BUTTON_MIDDLE, BUTTON_RIGHT,
    FEATURE_ABSOLUTE, FEATURE_BUTTONS_EXTENDED, FEATURE_RELATIVE, TRANSPORT_PS2,
    TRANSPORT_USB_HID_ABSOLUTE, TRANSPORT_USB_HID_RELATIVE,
};

// ------------------------=
// FUNC: ps2_bounded_drain_preserves_packet_order
// DESC: Exercises production byte assembly and FIFO drains across partial packets, keyboard interleaving, click edges, and scene/cursor flushes.
// ------------------=
fn ps2_bounded_drain_preserves_packet_order() {
    use input_batch::{Presentation, PresentationBatch};
    for device in [0, 3, 4] {
        let mut queue = buffer::Buffer::new();
        // A stray mouse byte cannot consume the keyboard byte following it.
        assert!(queue.push(buffer::Byte { status: 0x21, value: 0 }));
        for (status, value) in [(0x21, 0x09), (1, 0x1e), (0x21, 3), (0x21, 0)] {
            assert!(queue.push(buffer::Byte { status, value }));
        }
        if device != 0 { assert!(queue.push(buffer::Byte { status: 0x21, value: 0 })); }
        for value in [0x08, 2, 0] {
            assert!(queue.push(buffer::Byte { status: 0x21, value }));
        }
        if device != 0 { assert!(queue.push(buffer::Byte { status: 0x21, value: 1 })); }
        let mut mouse = pointer::Ps2PacketStream::new(device);
        let mut gate = PresentationBatch::new();
        let mut ordered = Vec::new();
        let mut edges = Vec::new();
        let mut x = 0;
        let owner = gate.enter();
        // First drain ends before any mouse packet is complete.
        assert_eq!(input_batch::drain(4, || queue.pop(), |byte| {
            if byte.status & 0x20 == 0 { ordered.push((0, byte.value as i32)); }
            else { assert_eq!(mouse.push(byte.value), None); }
        }), 4);
        assert_eq!(ordered, [(0, 0x1e)]);
        assert_eq!(gate.leave(owner), Presentation::None);
        let owner = gate.enter();
        let count = input_batch::drain(128, || queue.pop(), |byte| {
            let Some(event) = mouse.push(byte.value) else { return; };
            x += event.delta_x as i32;
            ordered.push((1, x));
            edges.push((x, event.buttons, event.wheel_y));
            assert!(!gate.request_cursor(x, 0));
            if event.wheel_y != 0 { assert!(!gate.request()); }
        });
        assert_eq!(count, if device == 0 { 4 } else { 6 });
        assert_eq!(ordered, [(0, 0x1e), (1, 3), (1, 5)]);
        assert_eq!(edges, [(3, BUTTON_LEFT, 0), (5, 0, if device == 0 { 0 } else { 1 })]);
        assert_eq!(gate.leave(owner), if device == 0 { Presentation::Cursor { x: 5, y: 0 } } else { Presentation::Scene });
        assert_eq!(queue.pop(), None);
        // Both press and release are visible to actions before service work,
        // even though a burst presents only its final cursor/scene once.
        assert_eq!(edges.last().unwrap().1, 0);
    }
}

// ------------------------=
// FUNC: tablet_edges_survive_burst
// DESC: Verifies a drained tablet burst preserves down/up coordinates and wheel events without replaying stale motion.
// ------------------=
fn tablet_edges_survive_burst() {
    use pointer::{AbsolutePointerBatch, AbsolutePointerEvent};
    let mut batch = AbsolutePointerBatch::new(0);
    let mut delivered = Vec::new();
    for (x, buttons, wheel_y) in [
        (1, 0, 0),
        (2, 0, 0),
        (3, 1, 0),
        (4, 1, 0),
        (5, 1, 0),
        (6, 0, 0),
        (7, 0, 1),
        (8, 0, 1),
        (9, 0, 0),
        (10, 0, 0),
    ] {
        for event in batch
            .push(AbsolutePointerEvent {
                x,
                y: 100,
                buttons,
                wheel_x: 0,
                wheel_y,
            })
            .into_iter()
            .flatten()
        {
            delivered.push((event.x, event.buttons, event.wheel_y));
        }
    }
    if let Some(event) = batch.finish() {
        delivered.push((event.x, event.buttons, event.wheel_y));
    }
    assert_eq!(
        delivered,
        vec![
            (2, 0, 0),
            (3, 1, 0),
            (5, 1, 0),
            (6, 0, 0),
            (7, 0, 1),
            (8, 0, 1),
            (10, 0, 0)
        ]
    );
    assert_eq!(batch.finish(), None);
}

// ------------------------=
// FUNC: composite_button_capture
// DESC: Verifies motion-only reports cannot release a drag owned by another pointer transport.
// ------------------=
fn composite_button_capture() {
    // Model one shared firmware/raw endpoint: a firmware read consumes a report,
    // even when its button mask is ignored. Only the selected reader may drain it.
    let mut owned=PointerButtonArbiter::new();
    assert!(owned.poll_firmware_absolute());
    owned.set_usb_absolute(0,0);
    let mut presses=0;let mut previous=0;
    let mut reports=std::collections::VecDeque::from([BUTTON_LEFT,0,BUTTON_LEFT,0,BUTTON_LEFT,0]);
    while !reports.is_empty() {
        if owned.poll_firmware_absolute(){reports.pop_front();}
        if let Some(buttons)=reports.pop_front(){
            owned.set_usb_absolute(0,buttons);
            presses+=usize::from(owned.combined()&BUTTON_LEFT!=0 && previous&BUTTON_LEFT==0);
            previous=owned.combined();
        }
    }
    assert_eq!(presses,3);assert_eq!(previous,0);

    let mut buttons = PointerButtonArbiter::new();
    assert!(!buttons.poll_absolute_usb(true));
    assert!(buttons.poll_absolute_usb(false));

    buttons.set_usb(0, BUTTON_LEFT);
    assert_eq!(buttons.combined(), BUTTON_LEFT);

    // VirtualBox commonly sends absolute movement with no button bits while
    // raw USB HID owns the actual press. The move must preserve capture.
    buttons.set_firmware_absolute(0);
    assert_eq!(buttons.combined(), BUTTON_LEFT);

    // An idle interrupt endpoint emits no report at all. Leaving the source
    // untouched must preserve the held state until a real release arrives.
    assert_eq!(buttons.combined(), BUTTON_LEFT);

    buttons.set_usb(0, 0);
    assert_eq!(buttons.combined(), 0);

    // The absolute protocol and a reporting USB tablet mirror one device.
    // Firmware may miss a release or replay an old press after the raw edge.
    buttons.set_firmware_absolute(BUTTON_LEFT);
    buttons.set_usb_absolute(0, BUTTON_LEFT);
    // Firmware motion must not starve the now-authoritative raw button stream.
    for held in [0, BUTTON_LEFT, 0, BUTTON_LEFT, 0] {
        buttons.set_firmware_absolute(0);
        if buttons.poll_absolute_usb(true) {
            buttons.set_usb_absolute(0, held);
        }
        assert_eq!(buttons.combined(), held);
    }
    buttons.set_usb_absolute(0, 0);
    assert_eq!(buttons.combined(), 0);
    buttons.set_firmware_absolute(BUTTON_LEFT);
    assert_eq!(buttons.combined(), 0);
    buttons.set_usb_absolute(0, BUTTON_RIGHT);
    assert_eq!(buttons.combined(), BUTTON_RIGHT);
    buttons.set_usb(1, BUTTON_LEFT);
    buttons.set_usb_absolute(0, 0);
    assert_eq!(buttons.combined(), BUTTON_LEFT);
    buttons.set_usb(1, 0);
    assert_eq!(buttons.combined(), 0);

    // Releasing one of two held sources must not release the composite device.
    buttons.set_firmware_relative(BUTTON_LEFT);
    buttons.set_asynchronous_usb(BUTTON_LEFT);
    buttons.set_firmware_relative(0);
    assert_eq!(buttons.combined(), BUTTON_LEFT);
    buttons.set_asynchronous_usb(0);
    assert_eq!(buttons.combined(), 0);
    buttons.set_firmware_relative(BUTTON_LEFT);
    assert_eq!(buttons.combined(), 0);

    let mut relative = PointerButtonArbiter::new();
    relative.clear_asynchronous_usb();
    relative.set_firmware_relative(BUTTON_LEFT);
    assert_eq!(relative.combined(), BUTTON_LEFT);
    relative.set_usb_relative(0, BUTTON_LEFT);
    relative.set_usb_relative(0, 0);
    relative.set_firmware_relative(BUTTON_LEFT);
    assert_eq!(relative.combined(), 0);
    relative.set_usb_relative(1, BUTTON_RIGHT);
    relative.set_usb_relative(0, BUTTON_LEFT);
    relative.set_usb_relative(0, 0);
    assert_eq!(relative.combined(), BUTTON_RIGHT);
    assert_eq!(
        relative.sources(),
        [0, 0, 0, 0, BUTTON_RIGHT, 0, 0, 0, 0, 0, 0]
    );
}

// ------------------------=
// FUNC: absolute_pointer_edges
// DESC: Verifies stationary buttonless firmware notifications cannot fabricate wizard activations.
// ------------------=
fn absolute_pointer_edges() {
    assert!(!pointer::absolute_pointer_state_changed(
        420, 830, 0, 420, 830, 0
    ));
    assert!(pointer::absolute_pointer_state_changed(
        420, 830, 0, 421, 830, 0
    ));
    assert!(pointer::absolute_pointer_state_changed(
        420, 830, 0, 420, 830, BUTTON_LEFT
    ));
    assert!(pointer::absolute_pointer_state_changed(
        420, 830, BUTTON_LEFT, 420, 830, 0
    ));
    assert!(pointer::absolute_pointer_state_changed(
        420, 830, 0, 420, 830, BUTTON_RIGHT
    ));
    assert!(pointer::absolute_pointer_state_changed(
        420, 830, BUTTON_RIGHT, 420, 830, 0
    ));
}

// ------------------------=
// FUNC: ps2_protocols
// DESC: Verifies standard, wheel, and five-button PS/2 packet decoding.
// ------------------=
fn ps2_protocols() {
    let standard = decode_ps2_packet(&[0x0b, 5, 0xfd], 0).expect("standard PS/2 packet");
    assert_eq!(standard.delta_x, 5);
    assert_eq!(standard.delta_y, 3);
    assert_eq!(standard.buttons, BUTTON_LEFT | BUTTON_RIGHT);
    assert!(standard.left_button());
    assert!(standard.right_button());

    let wheel = decode_ps2_packet(&[0x0c, 0xff, 2, 0x01], 3).expect("wheel packet");
    assert_eq!(wheel.delta_x, -1);
    assert_eq!(wheel.delta_y, -2);
    assert_eq!(wheel.buttons, BUTTON_MIDDLE);
    assert_eq!(wheel.wheel_y, 1);

    let explorer = decode_ps2_packet(&[0x08, 0, 0, 0x3f], 4).expect("Explorer packet");
    assert_eq!(explorer.buttons, BUTTON_BACK | BUTTON_FORWARD);
    assert_eq!(explorer.wheel_y, -1);
    // IntelliMouse uses the whole signed byte, Explorer a signed nibble.
    assert_eq!(decode_ps2_packet(&[0x08, 0, 0, 32], 3).unwrap().wheel_y, 32);
    assert_eq!(decode_ps2_packet(&[0x08, 0, 0, 0xe0], 3).unwrap().wheel_y, -32);
    let ps2_down = decode_ps2_packet(&[0x08, 0, 0, 1], 4).unwrap();
    let usb_down = decode_usb_boot_mouse(&[0, 0, 0, 0xff]).unwrap();
    assert_eq!(ps2_down.wheel_y, usb_down.wheel_y);

    assert!(decode_ps2_packet(&[0x48, 1, 1], 0).is_none());
}

// ------------------------=
// FUNC: usb_hid_protocols
// DESC: Verifies common relative USB mouse and absolute virtual-tablet report decoding.
// ------------------=
fn usb_hid_protocols() {
    let relative = decode_usb_boot_mouse(&[0x15, 0xf8, 7, 0xff, 2]).expect("USB mouse");
    assert_eq!(relative.delta_x, -8);
    assert_eq!(relative.delta_y, 7);
    assert_eq!(
        relative.buttons,
        BUTTON_LEFT | BUTTON_MIDDLE | BUTTON_FORWARD
    );
    assert_eq!(relative.wheel_y, 1);
    assert_eq!(relative.wheel_x, 2);

    let absolute =
        decode_usb_absolute_pointer(&[0x03, 0xff, 1, 0, 0xff, 0x7f, 0, 0x40]).expect("USB tablet");
    assert_eq!(absolute.x, 1000);
    assert!((499..=501).contains(&absolute.y));
    assert_eq!(absolute.buttons, BUTTON_LEFT | BUTTON_RIGHT);
    assert!(absolute.left_button());
    assert!(absolute.right_button());
    assert_eq!(absolute.wheel_y, 1);
    assert_eq!(absolute.wheel_x, 1);
}

// ------------------------=
// FUNC: discovery_metadata
// DESC: Verifies transport capability names remain deterministic for the device registry.
// ------------------=
fn discovery_metadata() {
    let ps2 = PointerCapabilities {
        transports: TRANSPORT_PS2,
        features: FEATURE_RELATIVE | FEATURE_BUTTONS_EXTENDED,
        interface_count: 1,
    };
    assert!(ps2.available());
    assert_eq!(ps2.driver_name(), "ps2-explorer-mouse");

    let tablet = PointerCapabilities {
        transports: TRANSPORT_USB_HID_ABSOLUTE,
        features: FEATURE_ABSOLUTE,
        interface_count: 1,
    };
    assert_eq!(tablet.driver_name(), "usb-hid-absolute-pointer");

    let composite = PointerCapabilities {
        transports: TRANSPORT_USB_HID_RELATIVE | TRANSPORT_USB_HID_ABSOLUTE,
        features: FEATURE_RELATIVE | FEATURE_ABSOLUTE,
        interface_count: 2,
    };
    assert_eq!(composite.driver_name(), "composite-pointer");
}

// ------------------------=
// FUNC: main
// DESC: Runs the host-side pointer protocol and discovery regression suite.
// ------------------=
fn main() {
    for idle in [0, 1, 63, 64, 65, u32::MAX] {
        assert!(!pointer::async_pointer_needs_legacy_fallback(pointer::EXCLUSIVE_ASYNC_POINTER, idle));
        assert_eq!(pointer::async_pointer_needs_legacy_fallback(0, idle), idle == 64);
    }
    ps2_bounded_drain_preserves_packet_order();
    tablet_edges_survive_burst();
    ps2_protocols();
    usb_hid_protocols();
    discovery_metadata();
    composite_button_capture();
    absolute_pointer_edges();
    println!(
        "PASS pointer protocols: PS/2, wheel, five-button, USB HID relative, USB HID absolute"
    );
}
