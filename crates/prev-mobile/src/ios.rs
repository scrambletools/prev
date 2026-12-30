//! Files, links and the safe area, from UIKit.

#![allow(unsafe_code)]

use std::cell::OnceCell;
use std::path::PathBuf;
use std::ptr::NonNull;
use std::sync::OnceLock;

use block2::RcBlock;
use iced::Padding;
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, ProtocolObject};
use objc2::{MainThreadMarker, MainThreadOnly, define_class, msg_send};
use objc2_foundation::{
    NSArray, NSDictionary, NSNotification, NSNotificationCenter, NSObject, NSObjectProtocol,
    NSString, NSURL,
};
use objc2_ui_kit::{
    UIApplication, UIApplicationDelegate, UIApplicationDidFinishLaunchingNotification,
    UIDocumentPickerDelegate, UIDocumentPickerViewController, UIWindow,
};
use objc2_uniform_type_identifiers::UTTypePDF;

static OPEN: OnceLock<Box<dyn Fn(PathBuf) + Send + Sync>> = OnceLock::new();

thread_local! {
    static DELEGATE: OnceCell<Retained<Delegate>> = const { OnceCell::new() };
}

define_class!(
    // SAFETY: NSObject has no rules for its subclasses, and this has no Drop.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "PrevMobileDelegate"]
    struct Delegate;

    unsafe impl NSObjectProtocol for Delegate {}

    unsafe impl UIApplicationDelegate for Delegate {
        #[unsafe(method(application:openURL:options:))]
        fn open_url(
            &self,
            _application: &UIApplication,
            url: &NSURL,
            _options: &NSDictionary<NSString, AnyObject>,
        ) -> bool {
            opened(url)
        }
    }

    unsafe impl UIDocumentPickerDelegate for Delegate {
        #[unsafe(method(documentPicker:didPickDocumentsAtURLs:))]
        fn picked(&self, _picker: &UIDocumentPickerViewController, urls: &NSArray<NSURL>) {
            for url in urls.iter() {
                opened(&url);
            }
        }
    }
);

impl Delegate {
    fn shared(mtm: MainThreadMarker) -> Retained<Self> {
        DELEGATE.with(|delegate| {
            delegate
                // SAFETY: NSObject's plain initializer.
                .get_or_init(|| unsafe { msg_send![Self::alloc(mtm), init] })
                .clone()
        })
    }
}

fn opened(url: &NSURL) -> bool {
    let Some(path) = url.path() else {
        return false;
    };
    if let Some(open) = OPEN.get() {
        open(PathBuf::from(path.to_string()));
    }
    true
}

/// Has files that other apps hand to prev go to `open`. Call it before the app runs.
pub fn start(open: impl Fn(PathBuf) + Send + Sync + 'static) {
    let _ = OPEN.set(Box::new(open));
    let launched = RcBlock::new(|_: NonNull<NSNotification>| {
        let Some(mtm) = MainThreadMarker::new() else {
            return;
        };
        let delegate = Delegate::shared(mtm);
        let delegate = ProtocolObject::from_ref(&*delegate);
        // SAFETY: the delegate lives as long as the app.
        unsafe { UIApplication::sharedApplication(mtm).setDelegate(Some(delegate)) };
    });
    // SAFETY: the block takes the notification it is given, on the main thread that posts it.
    let observer = unsafe {
        NSNotificationCenter::defaultCenter().addObserverForName_object_queue_usingBlock(
            Some(UIApplicationDidFinishLaunchingNotification),
            None,
            None,
            &launched,
        )
    };
    std::mem::forget(observer);
}

fn window(mtm: MainThreadMarker) -> Option<Retained<UIWindow>> {
    #[allow(deprecated)]
    UIApplication::sharedApplication(mtm)
        .windows()
        .firstObject()
}

/// Shows the system's file picker for a PDF, which hands prev a copy.
pub fn pick() {
    let Some(mtm) = MainThreadMarker::new() else {
        return;
    };
    let Some(root) = window(mtm).and_then(|window| window.rootViewController()) else {
        return;
    };
    // SAFETY: a constant of the system's.
    let types = NSArray::from_slice(&[unsafe { UTTypePDF }]);
    let picker = UIDocumentPickerViewController::initForOpeningContentTypes_asCopy(
        UIDocumentPickerViewController::alloc(mtm),
        &types,
        true,
    );
    picker.setDelegate(Some(ProtocolObject::from_ref(&*Delegate::shared(mtm))));
    root.presentViewController_animated_completion(&picker, true, None);
}

pub fn open_url(url: &str) {
    let Some(mtm) = MainThreadMarker::new() else {
        return;
    };
    let Some(url) = NSURL::URLWithString(&NSString::from_str(url)) else {
        return;
    };
    // SAFETY: no options are given.
    unsafe {
        UIApplication::sharedApplication(mtm).openURL_options_completionHandler(
            &url,
            &NSDictionary::new(),
            None,
        );
    }
}

/// The room the notch, the home indicator and rounded corners take.
pub fn insets() -> Padding {
    let Some(window) = MainThreadMarker::new().and_then(window) else {
        return Padding::ZERO;
    };
    let insets = window.safeAreaInsets();
    Padding {
        top: insets.top as f32,
        right: insets.right as f32,
        bottom: insets.bottom as f32,
        left: insets.left as f32,
    }
}
