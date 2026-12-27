//! Text recognition (OCR) for scanned pages: a thread that reads pages one
//! at a time, those wanted soonest first, and puts their text where the
//! page's display finds it. The document itself is never changed.

use std::collections::BinaryHeap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex, PoisonError, RwLock};
use std::time::Duration;

use futures_channel::oneshot;

use crate::engine::{PageDisplay, Result, page_pixels};
use crate::geometry::{PixelRect, Rect};
use crate::tesseract::{GrayImage, Reader};
use crate::text::{TextChar, TextLayout, TextLine};
use crate::worker::Ticket;

pub use crate::tesseract::language_file;

/// The resolution Tesseract's languages are trained for.
const DPI: f32 = 300.0;
/// The most pixels a page is read at; larger ones, such as posters, are
/// read at a lower resolution.
const MOST_PIXELS: f32 = 30_000_000.0;
/// How long the languages stay in memory with nothing to read.
const IDLE: Duration = Duration::from_secs(20);

/// Text recognized in a page, shared with the page's displays, which show
/// it as soon as it is there.
#[derive(Debug, Clone, Default)]
pub struct Recognized(Arc<RwLock<Option<Arc<TextLayout>>>>);

impl Recognized {
    pub fn text(&self) -> Option<Arc<TextLayout>> {
        self.0
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    pub fn set(&self, text: TextLayout) {
        *self.0.write().unwrap_or_else(PoisonError::into_inner) = Some(Arc::new(text));
    }
}

/// A page without text of its own, to recognize text in.
#[derive(Clone)]
pub struct Scan {
    /// The page without its annotations.
    pub page: Arc<dyn PageDisplay>,
    /// Where the text goes.
    pub recognized: Recognized,
}

impl std::fmt::Debug for Scan {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("Scan")
    }
}

/// The languages to read, and where their files are.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Languages {
    pub folder: PathBuf,
    /// Tesseract's names for them, such as `eng`; the first is tried first.
    pub names: Vec<String>,
}

struct Page {
    priority: u32,
    sequence: u64,
    scan: Scan,
    languages: Languages,
    ticket: Ticket,
    /// Answered with whether any text was found.
    done: oneshot::Sender<Result<bool>>,
}

impl Page {
    fn order(&self) -> std::cmp::Reverse<(u32, u64)> {
        std::cmp::Reverse((self.priority, self.sequence))
    }
}

impl PartialEq for Page {
    fn eq(&self, other: &Self) -> bool {
        self.order() == other.order()
    }
}

impl Eq for Page {}

impl PartialOrd for Page {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Page {
    /// Lowest priority value first, then oldest first.
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.order().cmp(&other.order())
    }
}

#[derive(Default)]
struct Queue {
    pages: BinaryHeap<Page>,
    closed: bool,
}

#[derive(Default)]
struct Shared {
    queue: Mutex<Queue>,
    changed: Condvar,
    sequence: AtomicU64,
}

/// The thread that reads pages, shared by all documents. It ends once the
/// recognizer is dropped.
pub struct Recognizer {
    shared: Arc<Shared>,
}

impl Default for Recognizer {
    fn default() -> Self {
        Self::new()
    }
}

impl Recognizer {
    pub fn new() -> Self {
        let shared = Arc::new(Shared::default());
        let thread = Arc::clone(&shared);
        std::thread::Builder::new()
            .name("prev-recognize".into())
            .spawn(move || thread.run())
            .expect("spawn recognition thread");
        Self { shared }
    }

    /// Reads `scan` in `languages` and keeps its text. Lower `priority`
    /// runs first. Resolves to whether any text was found; cancelling
    /// `ticket` stops it, even halfway through the page.
    pub fn read(
        &self,
        scan: Scan,
        languages: Languages,
        priority: u32,
        ticket: Ticket,
    ) -> oneshot::Receiver<Result<bool>> {
        let (done, receiver) = oneshot::channel();
        let sequence = self.shared.sequence.fetch_add(1, Ordering::Relaxed);
        self.shared.lock().pages.push(Page {
            priority,
            sequence,
            scan,
            languages,
            ticket,
            done,
        });
        self.shared.changed.notify_one();
        receiver
    }
}

impl Drop for Recognizer {
    fn drop(&mut self) {
        let mut queue = self.shared.lock();
        queue.closed = true;
        queue.pages.clear();
        self.shared.changed.notify_one();
    }
}

impl Shared {
    fn lock(&self) -> std::sync::MutexGuard<'_, Queue> {
        self.queue.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn run(&self) {
        let mut loaded: Option<(Languages, Reader)> = None;
        while let Some(page) = self.next(&mut loaded) {
            if loaded.as_ref().map(|(languages, _)| languages) != Some(&page.languages) {
                loaded = None;
            }
            let result = read_page(&page, &mut loaded);
            let _ = page.done.send(result);
        }
    }

    /// Waits for a page to read. The languages are dropped from memory
    /// when none comes for a while.
    fn next(&self, loaded: &mut Option<(Languages, Reader)>) -> Option<Page> {
        let mut queue = self.lock();
        loop {
            if queue.closed {
                return None;
            }
            match queue.pages.pop() {
                Some(page) if page.ticket.is_cancelled() => {}
                Some(page) => return Some(page),
                None if loaded.is_some() => {
                    let (woken, wait) = self
                        .changed
                        .wait_timeout(queue, IDLE)
                        .unwrap_or_else(PoisonError::into_inner);
                    queue = woken;
                    if wait.timed_out() && queue.pages.is_empty() {
                        *loaded = None;
                    }
                }
                None => {
                    queue = self
                        .changed
                        .wait(queue)
                        .unwrap_or_else(PoisonError::into_inner);
                }
            }
        }
    }
}

fn read_page(page: &Page, loaded: &mut Option<(Languages, Reader)>) -> Result<bool> {
    let reader = match loaded {
        Some((_, reader)) => reader,
        None => {
            let reader = Reader::new(&page.languages.folder, &page.languages.names)?;
            &mut loaded.insert((page.languages.clone(), reader)).1
        }
    };
    let (image, scale) = gray(page.scan.page.as_ref())?;
    let lines = reader.read(&image, &page.ticket)?;
    let text = layout(lines, scale);
    let found = !text.is_empty();
    page.scan.recognized.set(text);
    Ok(found)
}

/// The page in gray to read, and its pixels per point.
fn gray(page: &dyn PageDisplay) -> Result<(GrayImage, f32)> {
    let size = page.size();
    let area = (size.width * size.height).max(1.0);
    let scale = (DPI / 72.0).min((MOST_PIXELS / area).sqrt());
    let (width, height) = page_pixels(size, scale);
    let bitmap = page.render(
        scale,
        PixelRect {
            x: 0,
            y: 0,
            width,
            height,
        },
    )?;
    let (pixels, _) = bitmap.pixels.as_chunks::<4>();
    let pixels = pixels
        .iter()
        .map(|[red, green, blue, _]| {
            let [red, green, blue] = [red, green, blue].map(|channel| u32::from(*channel));
            ((red * 77 + green * 151 + blue * 28) >> 8) as u8
        })
        .collect();
    let image = GrayImage {
        width: bitmap.width,
        height: bitmap.height,
        pixels,
        dpi: (scale * 72.0).round() as u32,
    };
    Ok((image, scale))
}

/// A line as Tesseract reads it, its words in reading order.
#[derive(Debug, Clone, Default)]
pub(crate) struct ReadLine {
    pub bounds: Rect,
    pub words: Vec<ReadWord>,
}

/// A word, its letters in reading order; a letter can be a few characters,
/// such as one with its vowel marks.
#[derive(Debug, Clone, Default)]
pub(crate) struct ReadWord {
    pub bounds: Rect,
    pub letters: Vec<(String, Rect)>,
}

/// Lines read at `scale` pixels per point as a page's text, with a space
/// between words.
fn layout(lines: Vec<ReadLine>, scale: f32) -> TextLayout {
    let lines = lines
        .into_iter()
        .filter_map(|line| text_line(line, scale))
        .collect();
    TextLayout { lines }
}

fn text_line(mut line: ReadLine, scale: f32) -> Option<TextLine> {
    line.words.retain(|word| !word.letters.is_empty());
    let tallest = line
        .words
        .iter()
        .map(|word| word.bounds.height())
        .fold(0.0, f32::max);
    // Letters are as tall as their line, so a selection is even. The box
    // around a slanted line reaches into its neighbors, so there they are
    // as tall as their word.
    let straight = line.bounds.height() <= tallest * 1.6;
    let height = |word: &ReadWord| {
        let bounds = if straight { line.bounds } else { word.bounds };
        (bounds.y0, bounds.y1)
    };
    let char = |character, x0: f32, x1: f32, (y0, y1): (f32, f32)| TextChar {
        character,
        quad: Rect::new(x0 / scale, y0 / scale, x1 / scale, y1 / scale).into(),
    };
    let mut chars: Vec<TextChar> = Vec::new();
    let mut before: Option<&ReadWord> = None;
    for word in &line.words {
        if let Some(before) = before {
            let (a, b) = (before.bounds, word.bounds);
            // The gap is right of the earlier word, or left of it when the
            // line reads that way.
            let (x0, x1) = if b.center().x >= a.center().x {
                (a.x1.min(b.x0), a.x1.max(b.x0))
            } else {
                (b.x1.min(a.x0), b.x1.max(a.x0))
            };
            chars.push(char(' ', x0, x1, height(word)));
        }
        for (letter, bounds) in &word.letters {
            let count = letter.chars().count().max(1) as f32;
            let step = bounds.width() / count;
            for (index, character) in letter.chars().enumerate() {
                let index = index as f32;
                let x0 = if crate::text::is_right_to_left(character) {
                    bounds.x1 - step * (index + 1.0)
                } else {
                    bounds.x0 + step * index
                };
                chars.push(char(character, x0, x0 + step, height(word)));
            }
        }
        before = Some(word);
    }
    let bounds = chars
        .iter()
        .map(|char| char.quad.bounds())
        .reduce(|a, b| a.union(&b))?;
    Some(TextLine { bounds, chars })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A word of letters 10 pixels wide from `x`, going left when `left`.
    fn word(text: &str, x: f32, y: f32, left: bool) -> ReadWord {
        let letters: Vec<(String, Rect)> = text
            .chars()
            .enumerate()
            .map(|(index, letter)| {
                let at = index as f32 * 10.0;
                let x0 = if left { x - at - 10.0 } else { x + at };
                (letter.to_string(), Rect::new(x0, y, x0 + 10.0, y + 20.0))
            })
            .collect();
        let bounds = letters
            .iter()
            .map(|(_, bounds)| *bounds)
            .reduce(|a, b| a.union(&b))
            .unwrap();
        ReadWord { bounds, letters }
    }

    fn text(layout: &TextLayout) -> String {
        layout.text(layout.select_all().unwrap())
    }

    #[test]
    fn words_become_lines_in_points() {
        let line = ReadLine {
            bounds: Rect::new(0.0, 0.0, 120.0, 20.0),
            words: vec![word("one", 0.0, 0.0, false), word("two", 50.0, 0.0, false)],
        };
        let layout = layout(vec![line, ReadLine::default()], 2.0);
        assert_eq!(text(&layout), "one two");
        let [line] = layout.lines.as_slice() else {
            panic!("the empty line is left out");
        };
        assert_eq!(line.bounds, Rect::new(0.0, 0.0, 40.0, 10.0));
        assert_eq!(
            line.chars[3].quad.bounds(),
            Rect::new(15.0, 0.0, 25.0, 10.0)
        );
    }

    #[test]
    fn right_to_left_words_keep_reading_order() {
        let line = ReadLine {
            bounds: Rect::new(0.0, 0.0, 100.0, 20.0),
            words: vec![word("שלום", 100.0, 0.0, true), word("לך", 50.0, 0.0, true)],
        };
        let layout = layout(vec![line], 1.0);
        assert_eq!(text(&layout), "שלום לך");
        let chars = &layout.lines[0].chars;
        assert_eq!(chars[0].quad.bounds().x1, 100.0);
        assert_eq!(chars[4].quad.bounds(), Rect::new(50.0, 0.0, 60.0, 20.0));
    }

    #[test]
    fn letters_of_a_slanted_line_stay_near_their_word() {
        let line = ReadLine {
            bounds: Rect::new(0.0, 0.0, 100.0, 60.0),
            words: vec![word("up", 0.0, 40.0, false), word("on", 50.0, 0.0, false)],
        };
        let layout = layout(vec![line], 1.0);
        let chars = &layout.lines[0].chars;
        assert_eq!(chars[0].quad.bounds().y0, 40.0);
        assert_eq!(chars[4].quad.bounds().y1, 20.0);
    }
}
