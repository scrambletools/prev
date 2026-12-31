//! Redraws in step with the screen, at the full rate it has.

use std::cell::Cell;

use objc2::encode::{Encode, Encoding};
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, NSObject};
use objc2::{
    class, declare_class, msg_send, msg_send_id, mutability, sel, ClassType, DeclaredClass,
};
use objc2_foundation::{NSArray, MainThreadMarker, NSObjectProtocol, NSRunLoop, NSRunLoopCommonModes};

use super::app_state::{self, EventWrapper};
use super::window::WinitUIWindow;
use crate::event::{Event, WindowEvent};
use crate::window::WindowId as RootWindowId;

#[repr(C)]
struct FrameRateRange {
    minimum: f32,
    maximum: f32,
    preferred: f32,
}

unsafe impl Encode for FrameRateRange {
    const ENCODING: Encoding =
        Encoding::Struct("CAFrameRateRange", &[f32::ENCODING, f32::ENCODING, f32::ENCODING]);
}

pub(crate) struct State {
    window: Retained<WinitUIWindow>,
    wanted: Cell<bool>,
}

declare_class!(
    struct Target;

    unsafe impl ClassType for Target {
        type Super = NSObject;
        type Mutability = mutability::MainThreadOnly;
        const NAME: &'static str = "WinitFrameClockTarget";
    }

    impl DeclaredClass for Target {
        type Ivars = State;
    }

    unsafe impl Target {
        #[method(tick:)]
        fn tick(&self, link: &AnyObject) {
            let state = self.ivars();
            if !state.wanted.replace(false) {
                let _: () = unsafe { msg_send![link, setPaused: true] };
                return;
            }
            allow_three_drawables(&state.window);
            app_state::handle_nonuser_event(
                MainThreadMarker::new().unwrap(),
                EventWrapper::StaticEvent(Event::WindowEvent {
                    window_id: RootWindowId(state.window.id()),
                    event: WindowEvent::RedrawRequested,
                }),
            );
        }
    }

    unsafe impl NSObjectProtocol for Target {}
);

/// iced allows two, one of which the screen shows, so a frame often had to wait for the other.
fn allow_three_drawables(window: &WinitUIWindow) {
    let Some(controller) = window.rootViewController() else {
        return;
    };
    unsafe {
        let view: Option<Retained<AnyObject>> = msg_send_id![&controller, view];
        let Some(view) = view else { return };
        let layer: Retained<AnyObject> = msg_send_id![&view, layer];
        let layers: Option<Retained<NSArray<NSObject>>> = msg_send_id![&layer, sublayers];
        for layer in layers.iter().flatten() {
            if !layer.isKindOfClass(class!(CAMetalLayer)) {
                continue;
            }
            let count: usize = msg_send![layer, maximumDrawableCount];
            if count < 3 {
                let _: () = msg_send![layer, setMaximumDrawableCount: 3usize];
            }
        }
    }
}

pub(crate) struct FrameClock {
    link: Retained<AnyObject>,
    target: Retained<Target>,
}

impl FrameClock {
    pub(crate) fn new(mtm: MainThreadMarker, window: Retained<WinitUIWindow>) -> Self {
        let target = mtm.alloc().set_ivars(State { window, wanted: Cell::new(false) });
        let target: Retained<Target> = unsafe { msg_send_id![super(target), init] };
        let rate = FrameRateRange { minimum: 80.0, maximum: 120.0, preferred: 120.0 };
        let link: Retained<AnyObject> = unsafe {
            msg_send_id![
                class!(CADisplayLink),
                displayLinkWithTarget: &*target,
                selector: sel!(tick:)
            ]
        };
        unsafe {
            let _: () = msg_send![&link, setPreferredFrameRateRange: rate];
            let _: () = msg_send![&link, setPaused: true];
            let _: () = msg_send![
                &link,
                addToRunLoop: &*NSRunLoop::mainRunLoop(),
                forMode: NSRunLoopCommonModes
            ];
        }
        Self { link, target }
    }

    pub(crate) fn request(&self) {
        if !self.target.ivars().wanted.replace(true) {
            let _: () = unsafe { msg_send![&self.link, setPaused: false] };
        }
    }
}

impl Drop for FrameClock {
    fn drop(&mut self) {
        let _: () = unsafe { msg_send![&self.link, invalidate] };
    }
}
