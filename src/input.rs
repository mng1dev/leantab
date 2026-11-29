use crate::controller::{self, Modifiers};
use core_foundation::runloop::{CFRunLoop, CFRunLoopSource, kCFRunLoopCommonModes};
use core_graphics::event::CGEventFlags;
use core_graphics::event::{
    CGEvent, CGEventTap, CGEventTapLocation, CGEventTapOptions, CGEventTapPlacement, CGEventType,
    CallbackResult, EventField,
};
use foreign_types_shared::ForeignType;
use objc2_application_services::{AXIsProcessTrustedWithOptions, kAXTrustedCheckOptionPrompt};
use objc2_core_foundation::{CFBoolean, CFDictionary, CFString, kCFBooleanTrue};
use std::cell::RefCell;
use std::os::raw::c_ulong;
use std::panic::{AssertUnwindSafe, catch_unwind};

struct EventTapState {
    tap: CGEventTap<'static>,
    _source: CFRunLoopSource,
}

thread_local! {
    static EVENT_TAP: RefCell<Option<EventTapState>> = const { RefCell::new(None) };
}

pub fn request_accessibility_permission() -> bool {
    let key: &CFString = unsafe { kAXTrustedCheckOptionPrompt };
    let value: &CFBoolean = unsafe { kCFBooleanTrue }.expect("kCFBooleanTrue is available");
    let options = CFDictionary::from_slices(&[key], &[value]);
    unsafe { AXIsProcessTrustedWithOptions(Some(options.as_opaque())) }
}

pub fn install() -> Result<(), String> {
    let events = vec![
        CGEventType::KeyDown,
        CGEventType::FlagsChanged,
        CGEventType::LeftMouseDown,
        CGEventType::RightMouseDown,
        CGEventType::OtherMouseDown,
    ];
    let tap = unsafe {
        CGEventTap::new_unchecked(
            CGEventTapLocation::HID,
            CGEventTapPlacement::HeadInsertEventTap,
            CGEventTapOptions::Default,
            events,
            event_callback,
        )
    }
    .map_err(|()| {
        "could not create the keyboard event tap. Enable LeanTab under System Settings → \
         Privacy & Security → Accessibility and Input Monitoring, then restart it."
            .to_string()
    })?;
    let source = tap
        .mach_port()
        .create_runloop_source(0)
        .map_err(|()| "could not create the event tap run-loop source".to_string())?;
    CFRunLoop::get_current().add_source(&source, unsafe { kCFRunLoopCommonModes });
    tap.enable();
    EVENT_TAP.with(|slot| {
        *slot.borrow_mut() = Some(EventTapState {
            tap,
            _source: source,
        });
    });
    Ok(())
}

fn event_callback(
    _proxy: core_graphics::event::CGEventTapProxy,
    event_type: CGEventType,
    event: &CGEvent,
) -> CallbackResult {
    match event_type {
        CGEventType::TapDisabledByTimeout | CGEventType::TapDisabledByUserInput => {
            EVENT_TAP.with(|slot| {
                if let Some(state) = slot.borrow().as_ref() {
                    state.tap.enable();
                }
            });
            controller::event_tap_disabled();
            return CallbackResult::Keep;
        }
        CGEventType::LeftMouseDown | CGEventType::RightMouseDown | CGEventType::OtherMouseDown => {
            controller::pointer_down();
            return CallbackResult::Keep;
        }
        CGEventType::FlagsChanged => {
            let command_down = event.get_flags().contains(CGEventFlags::CGEventFlagCommand);
            let _ = catch_unwind(AssertUnwindSafe(|| {
                controller::modifiers_changed(command_down);
            }));
            return CallbackResult::Keep;
        }
        CGEventType::KeyDown => {}
        _ => return CallbackResult::Keep,
    }

    let flags = event.get_flags();
    let modifiers = Modifiers {
        command: flags.contains(CGEventFlags::CGEventFlagCommand),
        shift: flags.contains(CGEventFlags::CGEventFlagShift),
        control: flags.contains(CGEventFlags::CGEventFlagControl),
        option: flags.contains(CGEventFlags::CGEventFlagAlternate),
    };
    let key_code = event.get_integer_value_field(EventField::KEYBOARD_EVENT_KEYCODE) as u16;
    let text = event_text(event);
    let handled = catch_unwind(AssertUnwindSafe(|| {
        controller::key_down(key_code, modifiers, text)
    }))
    .unwrap_or(false);

    if handled {
        CallbackResult::Drop
    } else {
        CallbackResult::Keep
    }
}

fn event_text(event: &CGEvent) -> String {
    let mut buffer = [0_u16; 32];
    let mut length: c_ulong = 0;
    unsafe {
        CGEventKeyboardGetUnicodeString(
            event.as_ptr(),
            buffer.len() as c_ulong,
            &mut length,
            buffer.as_mut_ptr(),
        );
    }
    String::from_utf16_lossy(&buffer[..(length as usize).min(buffer.len())])
}

#[link(name = "CoreGraphics", kind = "framework")]
unsafe extern "C" {
    fn CGEventKeyboardGetUnicodeString(
        event: core_graphics::sys::CGEventRef,
        maximum_string_length: c_ulong,
        actual_string_length: *mut c_ulong,
        unicode_string: *mut u16,
    );
}
