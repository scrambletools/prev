use std::path::{Path, PathBuf};

use block2::RcBlock;
use dispatch2::DispatchQueue;
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::{MainThreadMarker, MainThreadOnly};
use objc2_core_foundation::{CGPoint, CGRect, CGSize};
use objc2_foundation::{NSArray, NSError, NSString, NSURL};
use objc2_ui_kit::{
    UIActivityViewController, UIApplication, UIPopoverArrowDirection, UIPrintInfo,
    UIPrintInfoOutputType, UIPrintInteractionController, UITraitEnvironment, UIUserInterfaceIdiom,
    UIViewController,
};

/// Runs `show` with what the app shows in front.
fn in_front(show: impl FnOnce(&UIViewController, MainThreadMarker) + Send + 'static) {
    DispatchQueue::main().exec_async(move || {
        let Some(main) = MainThreadMarker::new() else {
            return;
        };
        #[allow(deprecated)]
        let windows = UIApplication::sharedApplication(main).windows();
        let front = windows
            .iter()
            .find_map(|window| window.rootViewController());
        if let Some(front) = front {
            show(&front, main);
        }
    });
}

/// The middle of the screen, where an iPad shows what has no button to come from.
fn middle(front: &UIViewController) -> CGRect {
    let size = front
        .view()
        .map_or(CGSize::new(0.0, 0.0), |view| view.bounds().size);
    let middle = CGPoint::new(size.width / 2.0, size.height / 2.0);
    CGRect::new(middle, CGSize::new(1.0, 1.0))
}

fn address(path: &str) -> Retained<NSURL> {
    NSURL::fileURLWithPath(&NSString::from_str(path))
}

pub fn share(path: &Path, _: &str) -> Result<(), String> {
    let path = path.to_string_lossy().into_owned();
    in_front(move |front, main| {
        let file: Retained<AnyObject> = Retained::into_super(Retained::into_super(address(&path)));
        // SAFETY: an address of a file is among what it takes.
        let sheet = unsafe {
            UIActivityViewController::initWithActivityItems_applicationActivities(
                UIActivityViewController::alloc(main),
                &NSArray::from_retained_slice(&[file]),
                None,
            )
        };
        if let (Some(popover), Some(view)) = (sheet.popoverPresentationController(), front.view()) {
            popover.setSourceView(Some(&view));
            popover.setSourceRect(middle(front));
            popover.setPermittedArrowDirections(UIPopoverArrowDirection::empty());
        }
        front.presentViewController_animated_completion(&sheet, true, None);
    });
    Ok(())
}

pub fn print(path: &Path, title: &str) -> Result<(), String> {
    let (path, title) = (path.to_string_lossy().into_owned(), title.to_owned());
    in_front(move |front, main| {
        let about = UIPrintInfo::printInfo(main);
        about.setJobName(&NSString::from_str(&title));
        about.setOutputType(UIPrintInfoOutputType::General);
        let printer = UIPrintInteractionController::sharedPrintController(main);
        printer.setPrintInfo(Some(&about));
        // SAFETY: an address of a PDF is among what it takes.
        unsafe { printer.setPrintingItem(Some(&address(&path))) };
        let done = RcBlock::new(
            |_: std::ptr::NonNull<UIPrintInteractionController>,
             _: objc2::runtime::Bool,
             error: *mut NSError| {
                // SAFETY: the error, if there is one, lasts through the call.
                if let Some(error) = unsafe { error.as_ref() } {
                    eprintln!("prev: printing: {}", error.localizedDescription());
                }
            },
        );
        // SAFETY: a plain getter.
        let idiom = unsafe { front.traitCollection().userInterfaceIdiom() };
        let tablet = idiom == UIUserInterfaceIdiom::Pad;
        // SAFETY: the block holds nothing.
        unsafe {
            match front.view().filter(|_| tablet) {
                Some(view) => printer.presentFromRect_inView_animated_completionHandler(
                    middle(front),
                    &view,
                    true,
                    RcBlock::as_ptr(&done),
                ),
                None => {
                    printer.presentAnimated_completionHandler(true, RcBlock::as_ptr(&done));
                    false
                }
            };
        }
    });
    Ok(())
}

pub fn keep_several(_: &[(PathBuf, &str)]) -> Result<bool, String> {
    Ok(false)
}
