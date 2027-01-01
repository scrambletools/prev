//! PDFium, loaded from a shared library that comes with prev. It draws the
//! pages and reads their text; prev reads and changes the files itself.
//!
//! PDFium works on one thing at a time in the whole process, so everything
//! here waits its turn. Drawing a page takes turns with other work, so that
//! a slow page does not hold up the rest.

#![allow(unsafe_code)]

mod kept;

use std::collections::{HashMap, HashSet};
use std::ffi::{CString, c_char, c_int, c_uint, c_ulong, c_void};
use std::path::PathBuf;
use std::ptr;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex, OnceLock, PoisonError};
use std::time::{Duration, Instant};

use crate::arabic::is_rtl;
use crate::engine::{Bitmap, Error, Result};
use crate::geometry::PixelRect;
use crate::object::Bytes;

pub(crate) use kept::Kept;

type Handle = *mut c_void;

/// How long drawing goes on while something else waits.
const TURN: Duration = Duration::from_millis(8);

#[repr(C)]
#[derive(Default)]
struct RectF {
    left: f32,
    top: f32,
    right: f32,
    bottom: f32,
}

#[repr(C)]
#[derive(Default)]
struct MatrixF {
    a: f32,
    b: f32,
    c: f32,
    d: f32,
    e: f32,
    f: f32,
}

#[repr(C)]
struct Config {
    version: c_int,
    font_paths: *const *const c_char,
    isolate: Handle,
    slot: c_uint,
}

#[repr(C)]
struct Pause {
    version: c_int,
    need: extern "C" fn(*mut Pause) -> c_int,
    since: Instant,
}

extern "C" fn need_to_pause(pause: *mut Pause) -> c_int {
    // SAFETY: PDFium passes back the structure it was given, which outlives
    // the call it was given to.
    let since = unsafe { (*pause).since };
    c_int::from(WAITING.load(Ordering::Relaxed) > 0 && since.elapsed() > TURN)
}

macro_rules! api {
    ($($name:ident($($arg:ty),*) $(-> $ret:ty)?;)*) => {
        /// PDFium's functions, by their own names.
        #[allow(non_snake_case)]
        struct Api { $($name: unsafe extern "C" fn($($arg),*) $(-> $ret)?,)* }

        impl Api {
            /// SAFETY: `library` must be PDFium, whose functions have these
            /// types.
            unsafe fn of(library: &'static libloading::Library) -> std::result::Result<Self, String> {
                Ok(Self { $($name: unsafe {
                    *library
                        .get(concat!(stringify!($name), "\0").as_bytes())
                        .map_err(|error| error.to_string())?
                },)* })
            }
        }
    };
}

api! {
    FPDF_InitLibraryWithConfig(*const Config);
    FPDF_LoadMemDocument64(*const c_void, usize, *const c_char) -> Handle;
    FPDF_CloseDocument(Handle);
    FPDF_GetPageCount(Handle) -> c_int;
    FPDF_LoadPage(Handle, c_int) -> Handle;
    FPDF_ClosePage(Handle);
    FPDFBitmap_CreateEx(c_int, c_int, c_int, *mut c_void, c_int) -> Handle;
    FPDFBitmap_Destroy(Handle);
    FPDF_RenderPageBitmap_Start(Handle, Handle, c_int, c_int, c_int, c_int, c_int, c_int, *mut Pause) -> c_int;
    FPDF_RenderPage_Continue(Handle, *mut Pause) -> c_int;
    FPDF_RenderPage_Close(Handle);
    FPDFText_LoadPage(Handle) -> Handle;
    FPDFText_ClosePage(Handle);
    FPDFText_CountChars(Handle) -> c_int;
    FPDFText_GetUnicode(Handle, c_int) -> c_uint;
    FPDFText_IsGenerated(Handle, c_int) -> c_int;
    FPDFText_GetFontSize(Handle, c_int) -> f64;
    FPDFText_GetMatrix(Handle, c_int, *mut MatrixF) -> c_int;
    FPDFText_GetCharOrigin(Handle, c_int, *mut f64, *mut f64) -> c_int;
    FPDFText_GetCharBox(Handle, c_int, *mut f64, *mut f64, *mut f64, *mut f64) -> c_int;
    FPDFText_GetLooseCharBox(Handle, c_int, *mut RectF) -> c_int;
    FPDFPage_CountObjects(Handle) -> c_int;
    FPDFPage_GetObject(Handle, c_int) -> Handle;
    FPDFPageObj_GetType(Handle) -> c_int;
    FPDFPageObj_GetMatrix(Handle, *mut MatrixF) -> c_int;
    FPDFPageObj_GetBounds(Handle, *mut f32, *mut f32, *mut f32, *mut f32) -> c_int;
    FPDFPageObj_CountMarks(Handle) -> c_int;
    FPDFPageObj_GetMark(Handle, c_ulong) -> Handle;
    FPDFPageObjMark_GetParamStringValue(Handle, *const c_char, *mut c_void, c_ulong, *mut c_ulong) -> c_int;
    FPDFText_GetTextObject(Handle, c_int) -> Handle;
    FPDFTextObj_GetFont(Handle) -> Handle;
    FPDFFont_GetAscent(Handle, f32, *mut f32) -> c_int;
    FPDFFont_GetDescent(Handle, f32, *mut f32) -> c_int;
    FPDFFont_GetFontData(Handle, *mut u8, usize, *mut usize) -> c_int;
    FPDFPage_Flatten(Handle, c_int) -> c_int;
    FPDFPageObj_SetIsActive(Handle, c_int) -> c_int;
    FPDFPageObj_SetBlendMode(Handle, *const c_char);
    FPDFPageObj_SetMatrix(Handle, *const MatrixF) -> c_int;
    FPDFPageObj_GetFillColor(Handle, *mut c_uint, *mut c_uint, *mut c_uint, *mut c_uint) -> c_int;
    FPDFPageObj_SetFillColor(Handle, c_uint, c_uint, c_uint, c_uint) -> c_int;
    FPDFFormObj_CountObjects(Handle) -> c_int;
    FPDFFormObj_GetObject(Handle, c_ulong) -> Handle;
    FPDFPath_CountSegments(Handle) -> c_int;
    FPDFPath_GetPathSegment(Handle, c_int) -> Handle;
    FPDFPath_GetDrawMode(Handle, *mut c_int, *mut c_int) -> c_int;
    FPDFPath_SetDrawMode(Handle, c_int, c_int) -> c_int;
    FPDFPathSegment_GetPoint(Handle, *mut f32, *mut f32) -> c_int;
    FPDFPathSegment_GetType(Handle) -> c_int;
    FPDFImageObj_GetImagePixelSize(Handle, *mut c_uint, *mut c_uint) -> c_int;
    FPDFImageObj_GetRenderedBitmap(Handle, Handle, Handle) -> Handle;
    FPDFImageObj_SetBitmap(*mut Handle, c_int, Handle, Handle) -> c_int;
    FPDFBitmap_GetWidth(Handle) -> c_int;
    FPDFBitmap_GetHeight(Handle) -> c_int;
    FPDFBitmap_GetStride(Handle) -> c_int;
    FPDFBitmap_GetBuffer(Handle) -> *mut c_void;
}

// Taking turns.

/// How many wait for their turn.
static WAITING: AtomicUsize = AtomicUsize::new(0);

/// Lets one in at a time, in the order they came.
struct Queue {
    /// The next number to give out, and the one whose turn it is.
    numbers: Mutex<(u64, u64)>,
    next: Condvar,
}

static QUEUE: Queue = Queue {
    numbers: Mutex::new((0, 0)),
    next: Condvar::new(),
};

/// Someone's turn, until dropped.
struct Turn;

impl Turn {
    fn wait() -> Self {
        let mut numbers = QUEUE.numbers.lock().unwrap_or_else(PoisonError::into_inner);
        let own = numbers.0;
        numbers.0 += 1;
        if numbers.1 != own {
            WAITING.fetch_add(1, Ordering::Relaxed);
            while numbers.1 != own {
                numbers = QUEUE
                    .next
                    .wait(numbers)
                    .unwrap_or_else(PoisonError::into_inner);
            }
            WAITING.fetch_sub(1, Ordering::Relaxed);
        }
        Turn
    }
}

impl Drop for Turn {
    fn drop(&mut self) {
        let mut numbers = QUEUE.numbers.lock().unwrap_or_else(PoisonError::into_inner);
        numbers.1 += 1;
        drop(numbers);
        QUEUE.next.notify_all();
    }
}

// The library.

#[cfg(windows)]
const FILE: &str = "pdfium.dll";
#[cfg(target_os = "macos")]
const FILE: &str = "libpdfium.dylib";
#[cfg(target_os = "ios")]
const FILE: &str = "pdfium.framework/pdfium";
#[cfg(not(any(windows, target_vendor = "apple")))]
const FILE: &str = "libpdfium.so";

/// The folder with the library, for running prev from its source.
const FOLDER: &str = "PREV_PDFIUM";

/// Where the library may be, likeliest first.
fn places() -> Vec<PathBuf> {
    let mut places = Vec::new();
    if let Some(folder) = std::env::var_os(FOLDER) {
        places.push(PathBuf::from(folder).join(FILE));
    }
    let program = std::env::current_exe().and_then(std::fs::canonicalize);
    if let Some(folder) = program.ok().as_deref().and_then(|program| program.parent()) {
        places.push(folder.join(FILE));
        if cfg!(target_os = "macos") {
            places.push(folder.join("../Frameworks").join(FILE));
        } else if cfg!(target_os = "ios") {
            places.push(folder.join("Frameworks").join(FILE));
        } else if cfg!(unix) {
            places.push(folder.join("../lib/prev").join(FILE));
        }
    }
    places
}

fn api() -> Result<&'static Api> {
    static API: OnceLock<std::result::Result<Api, String>> = OnceLock::new();
    API.get_or_init(load)
        .as_ref()
        .map_err(|error| Error::Engine(format!("PDFium did not load: {error}")))
}

fn load() -> std::result::Result<Api, String> {
    let places = places();
    // Android loads it by name, from inside the app's package.
    let in_package = PathBuf::from(FILE);
    let place = places
        .iter()
        .find(|place| place.exists())
        .or(cfg!(target_os = "android").then_some(&in_package))
        .ok_or_else(|| format!("there is no {FILE} beside prev"))?;
    // SAFETY: the library is the one that comes with prev, and stays loaded.
    let library = unsafe { libloading::Library::new(place) }.map_err(|error| error.to_string())?;
    let api = unsafe { Api::of(Box::leak(Box::new(library))) }?;
    let mut fonts: Vec<*const c_char> = font_folders()
        .into_iter()
        .filter_map(|folder| CString::new(folder.into_os_string().into_encoded_bytes()).ok())
        // PDFium keeps the paths for as long as it runs.
        .map(|folder| folder.into_raw().cast_const())
        .collect();
    let default = fonts.is_empty();
    fonts.push(std::ptr::null());
    let config = Config {
        version: 2,
        font_paths: if default {
            std::ptr::null()
        } else {
            Box::leak(fonts.into_boxed_slice()).as_ptr()
        },
        isolate: std::ptr::null_mut(),
        slot: 0,
    };
    // SAFETY: called once, before anything else.
    unsafe { (api.FPDF_InitLibraryWithConfig)(&config) };
    Ok(api)
}

/// Where fonts are that a PDF names but does not hold. Empty where PDFium
/// asks the system.
fn font_folders() -> Vec<PathBuf> {
    if cfg!(any(windows, target_vendor = "apple")) {
        return Vec::new();
    }
    let mut folders: Vec<PathBuf> = [
        "/usr/share/fonts",
        "/usr/local/share/fonts",
        "/usr/share/X11/fonts",
        // The system's own, seen from inside a Flatpak.
        "/run/host/fonts",
        "/run/host/local-fonts",
        "/run/host/user-fonts",
        "/run/current-system/sw/share/X11/fonts",
        // Android's.
        "/system/fonts",
    ]
    .map(PathBuf::from)
    .into();
    if let Some(home) = std::env::home_dir() {
        folders.push(home.join(".local/share/fonts"));
        folders.push(home.join(".fonts"));
    }
    folders.retain(|folder| folder.is_dir());
    folders
}

/// Whether PDFium can be used, and if not, why.
pub fn check() -> Result<()> {
    let _turn = Turn::wait();
    api().map(drop)
}

/// A file open in PDFium.
pub(crate) struct File {
    raw: Handle,
    pages: usize,
    /// PDFium reads from this for as long as the file is open.
    bytes: Bytes,
    password: Option<String>,
    /// The file opened once more, to change without changing this one.
    copy: OnceLock<Result<Arc<File>>>,
    /// The pages of a copy whose annotations are part of them.
    flattened: Mutex<HashSet<usize>>,
}

// SAFETY: every use of the handle waits for its turn.
unsafe impl Send for File {}
unsafe impl Sync for File {}

impl File {
    pub fn open(bytes: Bytes, password: Option<&str>) -> Result<Arc<Self>> {
        let _turn = Turn::wait();
        let api = api()?;
        // Old files have passwords in Latin-1, new ones in UTF-8.
        let utf8 = password.map(|password| password.as_bytes().to_vec());
        let latin = password.and_then(|password| {
            password
                .chars()
                .map(|character| u8::try_from(u32::from(character)).ok())
                .collect::<Option<Vec<u8>>>()
        });
        let mut raw = std::ptr::null_mut();
        for password in [utf8, latin] {
            let password = password.and_then(|password| CString::new(password).ok());
            // SAFETY: the bytes stay as long as the file is open.
            raw = unsafe {
                (api.FPDF_LoadMemDocument64)(
                    bytes.as_ptr().cast(),
                    bytes.len(),
                    password
                        .as_ref()
                        .map_or(std::ptr::null(), |password| password.as_ptr()),
                )
            };
            if !raw.is_null() || password.is_none() {
                break;
            }
        }
        if raw.is_null() {
            return Err(Error::Open("PDFium cannot read the file".into()));
        }
        // SAFETY: the file was just opened.
        let pages = unsafe { (api.FPDF_GetPageCount)(raw) };
        Ok(Arc::new(Self {
            raw,
            pages: usize::try_from(pages).unwrap_or(0),
            bytes,
            password: password.map(ToOwned::to_owned),
            copy: OnceLock::new(),
            flattened: Mutex::default(),
        }))
    }

    /// The same file, open a second time.
    fn copy(&self) -> Result<Arc<Self>> {
        self.copy
            .get_or_init(|| Self::open(Arc::clone(&self.bytes), self.password.as_deref()))
            .clone()
    }

    pub fn pages(&self) -> usize {
        self.pages
    }
}

impl Drop for File {
    fn drop(&mut self) {
        let _turn = Turn::wait();
        if let Ok(api) = api() {
            // SAFETY: every page holds the file, so all are closed.
            unsafe { (api.FPDF_CloseDocument)(self.raw) }
        }
    }
}

/// A character PDFium found, in the page's own coordinates.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Char {
    pub character: char,
    /// Made up by PDFium, for a gap or the end of a line.
    pub added: bool,
    /// Left, bottom, right and top of the ink.
    pub ink: [f64; 4],
    /// The same of the room the font gives it.
    pub room: [f64; 4],
    pub origin: (f64, f64),
    /// Where the text goes, and how large it is.
    pub direction: (f64, f64),
    pub size: f64,
}

/// What is under a page as it is drawn.
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Ground {
    White,
    Black,
    /// Nothing: the page is see-through.
    Clear,
}

/// A page open in PDFium.
pub(crate) struct Page {
    raw: Handle,
    /// Held while the page is drawn, which PDFium does once at a time.
    drawing: Mutex<()>,
    /// Closed only after the page.
    _file: Arc<File>,
}

// SAFETY: every use of the handle waits for its turn.
unsafe impl Send for Page {}
unsafe impl Sync for Page {}

impl Page {
    pub fn open(file: &Arc<File>, index: usize) -> Result<Self> {
        let _turn = Turn::wait();
        let api = api()?;
        // SAFETY: the file is open.
        let raw = unsafe { (api.FPDF_LoadPage)(file.raw, index as c_int) };
        if raw.is_null() {
            return Err(Error::Engine(format!("page {} does not load", index + 1)));
        }
        Ok(Self {
            raw,
            drawing: Mutex::new(()),
            _file: Arc::clone(file),
        })
    }

    /// Draws `area` of the page as it is at `width` by `height` pixels.
    pub fn draw(
        &self,
        (width, height): (u32, u32),
        area: PixelRect,
        ground: Ground,
        annotations: bool,
    ) -> Result<Bitmap> {
        const ANNOTATIONS: c_int = 0x01;
        const RED_FIRST: c_int = 0x10;
        const LIMIT_IMAGES: c_int = 0x200;
        const WITHOUT_ALPHA: c_int = 3;
        const WITH_ALPHA: c_int = 4;
        const TO_BE_CONTINUED: c_int = 1;
        const DONE: c_int = 2;

        let paper = if ground == Ground::White { 0xff } else { 0 };
        let transparent = ground == Ground::Clear;
        let mut pixels = vec![paper; area.width as usize * area.height as usize * 4];
        let _drawing = self.drawing.lock().unwrap_or_else(PoisonError::into_inner);
        let mut turn = Turn::wait();
        let api = api()?;
        let flags = RED_FIRST | LIMIT_IMAGES | if annotations { ANNOTATIONS } else { 0 };
        let mut pause = Pause {
            version: 1,
            need: need_to_pause,
            since: Instant::now(),
        };
        // SAFETY: the bitmap uses `pixels`, which it fits and which stay
        // until it is destroyed below. The page is open.
        unsafe {
            let bitmap = (api.FPDFBitmap_CreateEx)(
                area.width as c_int,
                area.height as c_int,
                if transparent {
                    WITH_ALPHA
                } else {
                    WITHOUT_ALPHA
                },
                pixels.as_mut_ptr().cast(),
                area.width as c_int * 4,
            );
            if bitmap.is_null() {
                return Err(Error::Engine("not enough memory to draw the page".into()));
            }
            let mut status = (api.FPDF_RenderPageBitmap_Start)(
                bitmap,
                self.raw,
                -area.x,
                -area.y,
                width as c_int,
                height as c_int,
                0,
                flags,
                &mut pause,
            );
            while status == TO_BE_CONTINUED {
                drop(turn);
                turn = Turn::wait();
                pause.since = Instant::now();
                status = (api.FPDF_RenderPage_Continue)(self.raw, &mut pause);
            }
            (api.FPDF_RenderPage_Close)(self.raw);
            (api.FPDFBitmap_Destroy)(bitmap);
            if status != DONE {
                return Err(Error::Engine("the page does not draw".into()));
            }
        }
        drop(turn);
        if !transparent {
            // The fourth byte is unused, not opaque.
            for pixel in pixels.as_chunks_mut::<4>().0 {
                pixel[3] = 0xff;
            }
        }
        Ok(Bitmap {
            width: area.width,
            height: area.height,
            pixels,
        })
    }

    pub fn chars(&self) -> Result<Vec<Char>> {
        let _turn = Turn::wait();
        let api = api()?;
        // SAFETY: the page is open, and the text is closed before it.
        unsafe {
            let text = (api.FPDFText_LoadPage)(self.raw);
            if text.is_null() {
                return Ok(Vec::new());
            }
            let count = (api.FPDFText_CountChars)(text).max(0);
            let mut chars: Vec<Char> = Vec::with_capacity(count as usize);
            let mut first_half = None;
            // The characters a file gives as the actual text of a drawing.
            let mut told: Vec<(usize, Handle)> = Vec::new();
            for index in 0..count {
                let mut code = (api.FPDFText_GetUnicode)(text, index);
                // Where a character takes two units, PDFium counts both.
                if let 0xd800..0xdc00 = code {
                    first_half = Some(code);
                    continue;
                }
                if let (Some(high), 0xdc00..0xe000) = (first_half.take(), code) {
                    code = 0x10000 + ((high - 0xd800) << 10) + (code - 0xdc00);
                }
                // PDFium's own mark for a hyphen that parts a word.
                let character = match code {
                    0x02 => '-',
                    code => char::from_u32(code).unwrap_or('\u{fffd}'),
                };
                let [mut left, mut right, mut bottom, mut top] = [0.0; 4];
                (api.FPDFText_GetCharBox)(
                    text,
                    index,
                    &mut left,
                    &mut right,
                    &mut bottom,
                    &mut top,
                );
                let mut room = RectF::default();
                (api.FPDFText_GetLooseCharBox)(text, index, &mut room);
                let (mut x, mut y) = (0.0, 0.0);
                (api.FPDFText_GetCharOrigin)(text, index, &mut x, &mut y);
                let mut matrix = MatrixF::default();
                (api.FPDFText_GetMatrix)(text, index, &mut matrix);
                let size = (api.FPDFText_GetFontSize)(text, index);
                let along = f64::from(matrix.a).hypot(f64::from(matrix.b));
                let up = f64::from(matrix.c).hypot(f64::from(matrix.d));
                let direction = if along > 0.0 {
                    (f64::from(matrix.a) / along, f64::from(matrix.b) / along)
                } else {
                    (1.0, 0.0)
                };
                let is_told = !character.is_whitespace()
                    && [left, bottom, right, top]
                        .iter()
                        .zip([room.left, room.bottom, room.right, room.top])
                        .all(|(ink, room)| (ink - f64::from(room)).abs() < 1e-3);
                if is_told {
                    told.push((chars.len(), (api.FPDFText_GetTextObject)(text, index)));
                }
                // It does not say so of every space it makes up.
                let is_empty = left == right && room.left == room.right;
                let added = (api.FPDFText_IsGenerated)(text, index) == 1
                    || character.is_whitespace() && is_empty;
                chars.push(Char {
                    character,
                    added,
                    ink: [left, bottom, right, top],
                    room: [
                        f64::from(room.left.min(room.right)),
                        f64::from(room.bottom.min(room.top)),
                        f64::from(room.left.max(room.right)),
                        f64::from(room.bottom.max(room.top)),
                    ],
                    origin: (x, y),
                    direction,
                    size: size * if up > 0.0 { up } else { 1.0 },
                });
            }
            (api.FPDFText_ClosePage)(text);
            if !told.is_empty() {
                self.give_room(api, &mut chars, &told);
            }
            Ok(chars)
        }
    }

    /// PDFium puts the actual text of several drawings where the first of
    /// them is, such as at the dots of an Arabic letter. This puts `told`,
    /// characters with the text object of each, over all of them.
    ///
    /// SAFETY: the page's turn must be held, with the objects on it.
    unsafe fn give_room(&self, api: &Api, chars: &mut [Char], told: &[(usize, Handle)]) {
        // The marked content with an actual text that an object is in.
        let mark = |object: Handle| {
            // SAFETY: the marks are the object's, which counts them.
            unsafe {
                let count = (api.FPDFPageObj_CountMarks)(object).max(0) as c_ulong;
                (0..count).rev().find_map(|index| {
                    let mark = (api.FPDFPageObj_GetMark)(object, index);
                    let mut length = 0;
                    let has = (api.FPDFPageObjMark_GetParamStringValue)(
                        mark,
                        c"ActualText".as_ptr(),
                        ptr::null_mut(),
                        0,
                        &mut length,
                    );
                    (has != 0).then_some(mark)
                })
            }
        };
        // For each, its left and right, and its widest object.
        let mut spans: HashMap<Handle, (f64, f64, f64, Handle)> = HashMap::new();
        // SAFETY: the page is open, and has the objects it counts.
        unsafe {
            for index in 0..(api.FPDFPage_CountObjects)(self.raw) {
                let object = (api.FPDFPage_GetObject)(self.raw, index);
                let Some(mark) = mark(object) else {
                    continue;
                };
                let [mut left, mut bottom, mut right, mut top] = [0.0; 4];
                (api.FPDFPageObj_GetBounds)(object, &mut left, &mut bottom, &mut right, &mut top);
                let (left, right) = (f64::from(left), f64::from(right));
                let span = spans
                    .entry(mark)
                    .or_insert((left, right, right - left, object));
                span.0 = span.0.min(left);
                span.1 = span.1.max(right);
                if right - left > span.2 {
                    (span.2, span.3) = (right - left, object);
                }
            }
        }
        for together in told.chunk_by(|a, b| a.0 + 1 == b.0 && a.1 == b.1) {
            let (first, object) = together[0];
            let last = first + together.len() - 1;
            let across = chars[first].direction.1.abs() < 1e-3;
            if object.is_null() || !across {
                continue;
            }
            let Some((left, right, _, widest)) = mark(object).and_then(|mark| spans.get(&mark))
            else {
                continue;
            };
            let size = chars[first].size;
            let mut matrix = MatrixF::default();
            let (mut ascent, mut descent) = (0.0, 0.0);
            // SAFETY: the object is one of the page's.
            unsafe {
                (api.FPDFPageObj_GetMatrix)(*widest, &mut matrix);
                let font = (api.FPDFTextObj_GetFont)(*widest);
                if !font.is_null() {
                    (api.FPDFFont_GetAscent)(font, size as f32, &mut ascent);
                    (api.FPDFFont_GetDescent)(font, size as f32, &mut descent);
                }
            }
            if ascent <= descent {
                continue;
            }
            let base = f64::from(matrix.f);
            let width = (right - left) / together.len() as f64;
            let leftward = is_rtl(chars[first].character);
            for (place, char) in chars[first..=last].iter_mut().enumerate() {
                let start = match leftward {
                    true => right - width * (place + 1) as f64,
                    false => left + width * place as f64,
                };
                char.origin = (start, base);
                char.room = [
                    start,
                    base + f64::from(descent),
                    start + width,
                    base + f64::from(ascent),
                ];
            }
        }
    }

    /// Where each text the content shows begins, in the page's own
    /// coordinates.
    pub fn text_starts(&self) -> Result<Vec<(f64, f64)>> {
        const TEXT: c_int = 1;
        let _turn = Turn::wait();
        let api = api()?;
        let mut starts = Vec::new();
        // SAFETY: the page is open, and has the objects it counts.
        unsafe {
            for index in 0..(api.FPDFPage_CountObjects)(self.raw) {
                let object = (api.FPDFPage_GetObject)(self.raw, index);
                let mut matrix = MatrixF::default();
                if (api.FPDFPageObj_GetType)(object) == TEXT
                    && (api.FPDFPageObj_GetMatrix)(object, &mut matrix) != 0
                {
                    starts.push((matrix.e.into(), matrix.f.into()));
                }
            }
        }
        Ok(starts)
    }

    /// The file of the font the page's first text is drawn with, which for a standard font is PDFium's own or the system's.
    pub fn font_data(&self) -> Result<Vec<u8>> {
        const TEXT: c_int = 1;
        let _turn = Turn::wait();
        let api = api()?;
        let none = || Error::Engine("the font has no data".into());
        // SAFETY: the page is open, and the buffer has the room it is said to.
        unsafe {
            let object = (0..(api.FPDFPage_CountObjects)(self.raw))
                .map(|index| (api.FPDFPage_GetObject)(self.raw, index))
                .find(|object| (api.FPDFPageObj_GetType)(*object) == TEXT)
                .ok_or_else(none)?;
            let font = (api.FPDFTextObj_GetFont)(object);
            let mut length = 0;
            if (api.FPDFFont_GetFontData)(font, std::ptr::null_mut(), 0, &mut length) == 0 {
                return Err(none());
            }
            let mut data = vec![0; length];
            if (api.FPDFFont_GetFontData)(font, data.as_mut_ptr(), length, &mut length) == 0 {
                return Err(none());
            }
            Ok(data)
        }
    }
}

impl Drop for Page {
    fn drop(&mut self) {
        let _turn = Turn::wait();
        if let Ok(api) = api() {
            // SAFETY: nothing else has the page.
            unsafe { (api.FPDF_ClosePage)(self.raw) }
        }
    }
}
