//! Tesseract's C interface, `tesseract/capi.h`, as far as prev uses it.
//!
//! The library is built from the source in `tesseract` and `leptonica`,
//! which `update.sh` fetches; see there for what is left out.

// These are only declarations; prev-pdf calls them.
#![allow(unsafe_code, non_snake_case)]

use std::ffi::{c_char, c_float, c_int, c_uchar, c_void};

#[repr(C)]
pub struct Api {
    _private: [u8; 0],
}

#[repr(C)]
pub struct PageIterator {
    _private: [u8; 0],
}

#[repr(C)]
pub struct ResultIterator {
    _private: [u8; 0],
}

#[repr(C)]
pub struct Monitor {
    _private: [u8; 0],
}

unsafe extern "C" {
    // Its BOOL is an int.
    pub fn TessBaseAPICreate() -> *mut Api;
    pub fn TessBaseAPIDelete(api: *mut Api);
    pub fn TessBaseAPIInit2(
        api: *mut Api,
        folder: *const c_char,
        languages: *const c_char,
        mode: c_int,
    ) -> c_int;
    pub fn TessBaseAPISetVariable(
        api: *mut Api,
        name: *const c_char,
        value: *const c_char,
    ) -> c_int;
    pub fn TessBaseAPISetPageSegMode(api: *mut Api, mode: c_int);
    pub fn TessBaseAPISetImage(
        api: *mut Api,
        pixels: *const c_uchar,
        width: c_int,
        height: c_int,
        bytes_per_pixel: c_int,
        bytes_per_line: c_int,
    );
    pub fn TessBaseAPISetSourceResolution(api: *mut Api, dpi: c_int);
    pub fn TessBaseAPIRecognize(api: *mut Api, monitor: *mut Monitor) -> c_int;
    pub fn TessBaseAPIGetIterator(api: *mut Api) -> *mut ResultIterator;
    pub fn TessBaseAPIClear(api: *mut Api);
    pub fn TessDeleteText(text: *const c_char);

    pub fn TessMonitorCreate() -> *mut Monitor;
    pub fn TessMonitorDelete(monitor: *mut Monitor);
    pub fn TessMonitorSetCancelFunc(
        monitor: *mut Monitor,
        cancel: Option<unsafe extern "C" fn(*mut c_void, c_int) -> bool>,
    );
    pub fn TessMonitorSetCancelThis(monitor: *mut Monitor, this: *mut c_void);

    pub fn TessResultIteratorDelete(iterator: *mut ResultIterator);
    pub fn TessResultIteratorNext(iterator: *mut ResultIterator, level: c_int) -> c_int;
    pub fn TessResultIteratorGetUTF8Text(
        iterator: *const ResultIterator,
        level: c_int,
    ) -> *mut c_char;
    pub fn TessResultIteratorConfidence(iterator: *const ResultIterator, level: c_int) -> c_float;
    pub fn TessResultIteratorGetPageIteratorConst(
        iterator: *const ResultIterator,
    ) -> *const PageIterator;
    pub fn TessPageIteratorIsAtBeginningOf(iterator: *const PageIterator, level: c_int) -> c_int;
    pub fn TessPageIteratorBoundingBox(
        iterator: *const PageIterator,
        level: c_int,
        left: *mut c_int,
        top: *mut c_int,
        right: *mut c_int,
        bottom: *mut c_int,
    ) -> c_int;
}
