//! Files, links and the safe area, from UIKit.

#![allow(unsafe_code)]

use std::cell::OnceCell;
use std::path::{Path, PathBuf};
use std::ptr::NonNull;
use std::sync::OnceLock;

use block2::RcBlock;
use iced::Padding;
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, ProtocolObject};
use objc2::{MainThreadMarker, MainThreadOnly, Message, define_class, extern_class, msg_send};
use objc2_foundation::{
    NSArray, NSDictionary, NSError, NSNotification, NSNotificationCenter, NSObject,
    NSObjectProtocol, NSString, NSURL,
};
use objc2_photos_ui::{PHPickerConfiguration, PHPickerFilter, PHPickerResult};
use objc2_ui_kit::{
    UIApplication, UIApplicationDelegate, UIApplicationDidFinishLaunchingNotification,
    UIDocumentPickerDelegate, UIDocumentPickerViewController, UIResponder, UIViewController,
    UIWindow,
};
use objc2_uniform_type_identifiers::{UTType, UTTypeImage, UTTypePDF, UTTypeText};
use prev::filetype;

static OPEN: OnceLock<Box<dyn Fn(PathBuf) + Send + Sync>> = OnceLock::new();

thread_local! {
    static DELEGATE: OnceCell<Retained<Delegate>> = const { OnceCell::new() };
}

extern_class!(
    #[unsafe(super(UIViewController, UIResponder, NSObject))]
    #[thread_kind = MainThreadOnly]
    struct PHPickerViewController;
);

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

    impl Delegate {
        #[unsafe(method(picker:didFinishPicking:))]
        fn picked_photo(&self, picker: &PHPickerViewController, photos: &NSArray<PHPickerResult>) {
            picker.dismissViewControllerAnimated_completion(true, None);
            let Some(photo) = photos.firstObject() else {
                return;
            };
            let copied = RcBlock::new(|url: *mut NSURL, _: *mut NSError| {
                // SAFETY: the file, if there is one, is there until this returns.
                if let Some(path) = unsafe { url.as_ref() }.and_then(NSURL::path) {
                    copied(Path::new(&path.to_string()));
                }
            });
            // SAFETY: the block only copies the file, which any thread may.
            unsafe {
                photo
                    .itemProvider()
                    .loadFileRepresentationForTypeIdentifier_completionHandler(
                        &NSString::from_str("public.image"),
                        &copied,
                    );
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

fn copied(photo: &Path) {
    let Some(copy) = photo
        .file_name()
        .map(|name| std::env::temp_dir().join(name))
    else {
        return;
    };
    if std::fs::copy(photo, &copy).is_ok()
        && let Some(open) = OPEN.get()
    {
        open(copy);
    }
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

fn present(mtm: MainThreadMarker, picker: &UIViewController) {
    if let Some(root) = window(mtm).and_then(|window| window.rootViewController()) {
        root.presentViewController_animated_completion(picker, true, None);
    }
}

/// Shows the system's file picker for what prev opens, which hands prev a copy.
pub fn pick() {
    let Some(mtm) = MainThreadMarker::new() else {
        return;
    };
    let named = filetype::EXTENSIONS
        .iter()
        .chain(filetype::MARKDOWN_EXTENSIONS)
        .chain(filetype::TEXT_EXTENSIONS)
        .filter_map(|extension| UTType::typeWithFilenameExtension(&NSString::from_str(extension)));
    // SAFETY: constants of the system's.
    let mut types = unsafe { [UTTypePDF, UTTypeImage, UTTypeText] }
        .map(|kind| kind.retain())
        .to_vec();
    types.extend(named);
    let types = NSArray::from_retained_slice(&types);
    let picker = UIDocumentPickerViewController::initForOpeningContentTypes_asCopy(
        UIDocumentPickerViewController::alloc(mtm),
        &types,
        true,
    );
    picker.setDelegate(Some(ProtocolObject::from_ref(&*Delegate::shared(mtm))));
    present(mtm, &picker);
}

/// Shows the system's photo picker, which gives prev only the photo picked.
pub fn pick_photo() {
    let Some(mtm) = MainThreadMarker::new() else {
        return;
    };
    // SAFETY: plain setters and the initializer the class documents; the delegate lives as long as the app.
    unsafe {
        let configuration = PHPickerConfiguration::new();
        configuration.setFilter(Some(&PHPickerFilter::imagesFilter()));
        let picker: Retained<PHPickerViewController> = msg_send![
            PHPickerViewController::alloc(mtm),
            initWithConfiguration: &*configuration
        ];
        let _: () = msg_send![&picker, setDelegate: &*Delegate::shared(mtm)];
        present(mtm, &picker);
    }
}

/// iced's own clipboard copies here.
pub fn copy(_text: &str) {}

/// Only Android has a Back button.
pub fn leave() {}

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

pub fn font_folders() -> Vec<PathBuf> {
    let system = std::env::var_os("SIMULATOR_ROOT").unwrap_or_else(|| "/".into());
    vec![Path::new(&system).join("System/Library/Fonts")]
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
