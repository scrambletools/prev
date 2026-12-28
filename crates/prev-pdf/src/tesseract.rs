//! Tesseract, which `prev-tesseract` builds, through its C interface.

// Tesseract is a C++ library. Every call goes through
// `Reader`, which owns its handles, and holds `IN_USE` while it runs.
#![allow(unsafe_code)]

use std::ffi::{CStr, CString, c_int, c_void};
use std::path::{Path, PathBuf};
use std::ptr;
use std::sync::{Mutex, MutexGuard, PoisonError};

use prev_tesseract::{
    Api, PageIterator, ResultIterator, TessBaseAPIClear, TessBaseAPICreate, TessBaseAPIDelete,
    TessBaseAPIGetIterator, TessBaseAPIInit2, TessBaseAPIRecognize, TessBaseAPISetImage,
    TessBaseAPISetPageSegMode, TessBaseAPISetSourceResolution, TessBaseAPISetVariable,
    TessDeleteText, TessMonitorCreate, TessMonitorDelete, TessMonitorSetCancelFunc,
    TessMonitorSetCancelThis, TessPageIteratorBoundingBox, TessPageIteratorIsAtBeginningOf,
    TessResultIteratorConfidence, TessResultIteratorDelete, TessResultIteratorGetPageIteratorConst,
    TessResultIteratorGetUTF8Text, TessResultIteratorNext,
};

use crate::engine::{Error, Result};
use crate::geometry::Rect;
use crate::recognize::{ReadLine, ReadWord};
use crate::worker::Ticket;

/// Words Tesseract is less sure of, in percent, are mostly specks and
/// pictures taken for letters.
const LEAST_CONFIDENCE: f32 = 25.0;

const TEXT_LINE: c_int = 2;
const WORD: c_int = 3;
const SYMBOL: c_int = 4;
const LSTM_ONLY: c_int = 1;
/// Finds the page's columns and blocks, without turning the page.
const AUTOMATIC_LAYOUT: c_int = 3;

/// Held around every call: some of what Tesseract keeps is for the whole
/// program.
static IN_USE: Mutex<()> = Mutex::new(());

fn library() -> MutexGuard<'static, ()> {
    IN_USE.lock().unwrap_or_else(PoisonError::into_inner)
}

/// A page in gray, one byte per pixel without gaps between rows.
pub(crate) struct GrayImage {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u8>,
    pub dpi: u32,
}

/// Tesseract with its languages loaded.
pub(crate) struct Reader {
    api: *mut Api,
}

impl Reader {
    /// Loads `languages`, Tesseract's names for them, from their files in
    /// `folder`.
    pub(crate) fn new(folder: &Path, languages: &[String]) -> Result<Self> {
        let unusable = || Error::Engine("the languages to recognize cannot be loaded".into());
        // Tesseract leaves out languages it cannot load, and reads the
        // text as another.
        let missing = languages
            .iter()
            .any(|language| !language_file(folder, language).is_file());
        if languages.is_empty() || missing {
            return Err(unusable());
        }
        let folder = c_path(folder).ok_or_else(unusable)?;
        let languages = CString::new(languages.join("+")).map_err(|_| unusable())?;
        let _library = library();
        let _names = Utf8Paths::new();
        // SAFETY: the strings outlive the calls, and the handle is
        // deleted once, by `Drop`.
        unsafe {
            let api = TessBaseAPICreate();
            if api.is_null() {
                return Err(unusable());
            }
            if TessBaseAPIInit2(api, folder.as_ptr(), languages.as_ptr(), LSTM_ONLY) != 0 {
                TessBaseAPIDelete(api);
                return Err(unusable());
            }
            // It reports odd pages on standard error.
            let nowhere = if cfg!(windows) { c"NUL" } else { c"/dev/null" };
            TessBaseAPISetVariable(api, c"debug_file".as_ptr(), nowhere.as_ptr());
            TessBaseAPISetPageSegMode(api, AUTOMATIC_LAYOUT);
            Ok(Self { api })
        }
    }

    /// The lines of text in `image`, in reading order and in its pixels.
    /// Cancelling `ticket` stops it.
    pub(crate) fn read(&mut self, image: &GrayImage, ticket: &Ticket) -> Result<Vec<ReadLine>> {
        let (width, height) = (image.width as usize, image.height as usize);
        if width == 0 || height == 0 || image.pixels.len() != width * height {
            return Err(Error::Engine("the page has no picture to read".into()));
        }
        let _library = library();
        // SAFETY: the image has the size given and Tesseract copies it;
        // the ticket outlives the recognition that asks it.
        unsafe {
            TessBaseAPISetImage(
                self.api,
                image.pixels.as_ptr(),
                image.width as c_int,
                image.height as c_int,
                1,
                image.width as c_int,
            );
            TessBaseAPISetSourceResolution(self.api, image.dpi as c_int);
            let monitor = TessMonitorCreate();
            TessMonitorSetCancelFunc(monitor, Some(is_cancelled));
            TessMonitorSetCancelThis(monitor, ptr::from_ref(ticket).cast_mut().cast());
            let status = TessBaseAPIRecognize(self.api, monitor);
            TessMonitorDelete(monitor);
            let lines = if ticket.is_cancelled() {
                Err(Error::Closed)
            } else if status != 0 {
                Err(Error::Engine("the page's text could not be read".into()))
            } else {
                Ok(self.lines())
            };
            TessBaseAPIClear(self.api);
            lines
        }
    }

    /// What was just recognized. Call with `IN_USE` held.
    unsafe fn lines(&self) -> Vec<ReadLine> {
        let mut lines: Vec<ReadLine> = Vec::new();
        // SAFETY: the iterator is used and deleted here, before anything
        // changes the results it reads, and its page iterator is the same
        // object.
        unsafe {
            let iterator = TessBaseAPIGetIterator(self.api);
            if iterator.is_null() {
                return lines;
            }
            let page = TessResultIteratorGetPageIteratorConst(iterator);
            let mut sure = false;
            loop {
                if TessPageIteratorIsAtBeginningOf(page, TEXT_LINE) != 0 || lines.is_empty() {
                    lines.push(ReadLine {
                        bounds: bounds(page, TEXT_LINE).unwrap_or_default(),
                        words: Vec::new(),
                    });
                }
                if TessPageIteratorIsAtBeginningOf(page, WORD) != 0 {
                    let bounds = bounds(page, WORD).filter(|_| {
                        TessResultIteratorConfidence(iterator, WORD) >= LEAST_CONFIDENCE
                    });
                    sure = bounds.is_some();
                    if let (Some(line), Some(bounds)) = (lines.last_mut(), bounds) {
                        line.words.push(ReadWord {
                            bounds,
                            letters: Vec::new(),
                        });
                    }
                }
                if sure
                    && let Some(text) = symbol(iterator)
                    && let Some(bounds) = bounds(page, SYMBOL)
                    && let Some(word) = lines.last_mut().and_then(|line| line.words.last_mut())
                {
                    word.letters.push((text, bounds));
                }
                if TessResultIteratorNext(iterator, SYMBOL) == 0 {
                    break;
                }
            }
            TessResultIteratorDelete(iterator);
        }
        lines
    }
}

impl Drop for Reader {
    fn drop(&mut self) {
        let _library = library();
        // SAFETY: made by `new` and not used after this; null is ignored.
        unsafe { TessBaseAPIDelete(self.api) }
    }
}

/// The file Tesseract reads `language` from in `folder`.
pub fn language_file(folder: &Path, language: &str) -> PathBuf {
    folder.join(format!("{language}.traineddata"))
}

unsafe extern "C" fn is_cancelled(ticket: *mut c_void, _words: c_int) -> bool {
    // SAFETY: `read` passes its ticket, which outlives the recognition.
    unsafe { &*ticket.cast::<Ticket>() }.is_cancelled()
}

unsafe fn symbol(iterator: *const ResultIterator) -> Option<String> {
    // SAFETY: the caller's iterator is valid; the text is a string of its
    // own, freed as Tesseract asks.
    unsafe {
        let text = TessResultIteratorGetUTF8Text(iterator, SYMBOL);
        if text.is_null() {
            return None;
        }
        let read = CStr::from_ptr(text).to_string_lossy().into_owned();
        TessDeleteText(text);
        (!read.trim().is_empty()).then_some(read)
    }
}

unsafe fn bounds(page: *const PageIterator, level: c_int) -> Option<Rect> {
    let (mut left, mut top, mut right, mut bottom) = (0, 0, 0, 0);
    // SAFETY: the caller's iterator is valid, and the numbers are ours.
    let found = unsafe {
        TessPageIteratorBoundingBox(page, level, &mut left, &mut top, &mut right, &mut bottom)
    };
    (found != 0).then(|| Rect::new(left as f32, top as f32, right as f32, bottom as f32))
}

#[cfg(unix)]
fn c_path(path: &Path) -> Option<CString> {
    use std::os::unix::ffi::OsStrExt;
    CString::new(path.as_os_str().as_bytes()).ok()
}

#[cfg(not(unix))]
fn c_path(path: &Path) -> Option<CString> {
    CString::new(path.to_str()?).ok()
}

/// While it lives, this thread's C file functions take UTF-8 names on
/// Windows, where they otherwise take the system's code page, which lacks
/// letters a user's folder may have. Elsewhere it does nothing.
struct Utf8Paths {
    #[cfg(windows)]
    before: (c_int, Option<CString>),
}

#[cfg(not(windows))]
impl Utf8Paths {
    fn new() -> Self {
        Self {}
    }
}

#[cfg(windows)]
mod locale {
    use std::ffi::{c_char, c_int};

    pub const CHARACTERS: c_int = 2;
    pub const PER_THREAD: c_int = 1;

    unsafe extern "C" {
        pub fn setlocale(category: c_int, locale: *const c_char) -> *mut c_char;
        pub fn _configthreadlocale(kind: c_int) -> c_int;
    }
}

#[cfg(windows)]
impl Utf8Paths {
    fn new() -> Self {
        // SAFETY: C runtime calls that change only this thread's locale;
        // the name returned is copied before the next call.
        unsafe {
            let kind = locale::_configthreadlocale(locale::PER_THREAD);
            let name = locale::setlocale(locale::CHARACTERS, ptr::null());
            let name = (!name.is_null()).then(|| CStr::from_ptr(name).to_owned());
            locale::setlocale(locale::CHARACTERS, c".UTF-8".as_ptr());
            Self {
                before: (kind, name),
            }
        }
    }
}

#[cfg(windows)]
impl Drop for Utf8Paths {
    fn drop(&mut self) {
        let (kind, name) = &self.before;
        // SAFETY: as in `new`.
        unsafe {
            if let Some(name) = name {
                locale::setlocale(locale::CHARACTERS, name.as_ptr());
            }
            locale::_configthreadlocale(*kind);
        }
    }
}
