//! The pages of a file: their order, their labels, and their space.

use std::rc::Rc;

use super::{DEPTH, Object, Pdf};
use crate::engine::{Error, Result};
use crate::geometry::{Point, Rect, Size};

/// What a page has from the nodes it is under when it does not say itself.
const INHERITED: [&str; 4] = ["Resources", "MediaBox", "CropBox", "Rotate"];

/// More pages than any real file has.
const MOST_PAGES: usize = 1_000_000;

/// Where a page is in the tree: the nodes above it, outermost first, each
/// with the place of the next among its kids.
type Path = Vec<(Object, usize)>;

fn is_node(object: &Object) -> bool {
    object.get("Kids").is_some_and(|kids| kids.is_array())
}

impl Pdf {
    pub fn pages(&self) -> Rc<Vec<Object>> {
        if let Some(pages) = &*self.0.pages.borrow() {
            return Rc::clone(pages);
        }
        let mut pages = Vec::new();
        if let Some(root) = self.catalog().get("Pages") {
            // Some files have their only page where the tree should be.
            if root.get("Type").and_then(|kind| kind.name()).as_deref() == Some(b"Page")
                && !is_node(&root)
            {
                pages.push(root.clone());
            }
            collect(&root, 0, &mut Vec::new(), &mut |page, _| {
                pages.push(page.clone());
                pages.len() < MOST_PAGES
            });
        }
        let pages = Rc::new(pages);
        *self.0.pages.borrow_mut() = Some(Rc::clone(&pages));
        pages
    }

    pub fn page_count(&self) -> usize {
        self.pages().len()
    }

    pub fn page(&self, index: usize) -> Result<Object> {
        self.pages()
            .get(index)
            .cloned()
            .ok_or(Error::PageOutOfRange(index))
    }

    fn locate(&self, index: usize) -> Option<Path> {
        let root = self.catalog().get("Pages")?;
        let mut found = None;
        let mut count = 0;
        collect(&root, 0, &mut Vec::new(), &mut |_, path| {
            if count == index {
                found = Some(path.to_vec());
            }
            count += 1;
            found.is_none()
        });
        found
    }

    fn pages_changed(&self, path: &Path, by: i32) {
        for (node, _) in path {
            let count = node.get("Count").and_then(|count| count.int()).unwrap_or(0);
            node.put("Count", self.int((count + by).max(0)));
        }
        *self.0.pages.borrow_mut() = None;
    }

    /// Takes a page out of the tree. The object stays in the file, with
    /// what it had from the nodes above it.
    pub fn remove_page(&self, index: usize) -> Result<()> {
        let page = self.page(index)?;
        let path = self.locate(index).ok_or(Error::PageOutOfRange(index))?;
        for key in INHERITED {
            if page.get(key).is_none()
                && let Some(value) = page.get_inheritable(key)
            {
                page.put(key, value);
            }
        }
        if let Some((parent, place)) = path.last()
            && let Some(kids) = parent.get("Kids")
        {
            kids.remove(*place);
        }
        self.pages_changed(&path, -1);
        self.shift_labels(index, -1);
        Ok(())
    }

    /// Puts a page, which must be an object of its own, at `index`.
    pub fn insert_page(&self, index: usize, page: &Object) -> Result<()> {
        let count = self.page_count();
        if index > count {
            return Err(Error::PageOutOfRange(index));
        }
        let (path, after) = if count == 0 {
            let root = self
                .catalog()
                .get("Pages")
                .ok_or_else(|| Error::Engine("the document has no page tree".into()))?;
            if !is_node(&root) {
                root.put("Kids", self.array());
            }
            (vec![(root, 0)], 0)
        } else if index == count {
            (self.locate(index - 1).unwrap_or_default(), 1)
        } else {
            (self.locate(index).unwrap_or_default(), 0)
        };
        let (parent, place) = path
            .last()
            .ok_or_else(|| Error::Engine("the document has no page tree".into()))?;
        let kids = parent
            .get("Kids")
            .ok_or_else(|| Error::Engine("the document has no page tree".into()))?;
        kids.insert(place + after, page.clone());
        page.put("Parent", parent.clone());
        self.pages_changed(&path, 1);
        self.shift_labels(index, 1);
        Ok(())
    }

    /// An empty page at `index`.
    pub fn new_page(&self, index: usize, size: Size) -> Result<Object> {
        let page = self.parse("<</Type/Page/Resources<<>>>>");
        page.put(
            "MediaBox",
            self.numbers(&[0.0, 0.0, size.width, size.height]),
        );
        let page = self.add(&page);
        self.insert_page(index, &page)?;
        Ok(page)
    }

    // Labels.

    /// The ranges of the page labels: the first page of each and how it is
    /// numbered. `None` for a document without.
    fn label_ranges(&self) -> Option<Vec<(i32, Object)>> {
        let tree = self.catalog().get("PageLabels").filter(Object::is_dict)?;
        let mut ranges = Vec::new();
        number_tree(&tree, 0, &mut ranges);
        ranges.sort_by_key(|(start, _)| *start);
        Some(ranges)
    }

    /// Moves the ranges that start after a page added or removed.
    fn shift_labels(&self, index: usize, by: i32) {
        let Some(ranges) = self.label_ranges() else {
            return;
        };
        let index = index as i32;
        let mut moved: Vec<(i32, Object)> = Vec::new();
        for (start, range) in ranges {
            let start = match by > 0 {
                // A page put first in the document is first in its range.
                true if start >= index && start > 0 => start + by,
                false if start > index => start + by,
                _ => start,
            };
            match moved.last_mut() {
                // Nothing is left of the one before.
                Some(last) if last.0 == start => last.1 = range,
                _ => moved.push((start, range)),
            }
        }
        self.set_label_ranges(Some(moved));
    }

    fn set_label_ranges(&self, ranges: Option<Vec<(i32, Object)>>) {
        let Some(ranges) = ranges else {
            self.catalog().delete("PageLabels");
            return;
        };
        let list = self.array();
        for (start, range) in ranges {
            list.push(self.int(start));
            list.push(range);
        }
        let labels = self.dict();
        labels.put("Nums", list);
        self.catalog().put("PageLabels", labels);
    }

    /// Runs a change of the pages that leaves the labels at their places.
    pub fn keeping_labels<T>(&self, change: impl FnOnce() -> Result<T>) -> Result<T> {
        let before = self.catalog().get("PageLabels");
        let result = change();
        if let Some(before) = before {
            self.catalog().put("PageLabels", before);
        }
        result
    }

    pub fn page_label(&self, index: usize) -> Option<String> {
        let index = index as i32;
        let (start, range) = self
            .label_ranges()?
            .into_iter()
            .take_while(|(start, _)| *start <= index)
            .last()?;
        let first = range.get("St").and_then(|first| first.int()).unwrap_or(1);
        let number = index - start + first.max(1);
        let mut label = range
            .get("P")
            .and_then(|prefix| prefix.text())
            .unwrap_or_default();
        match range.get("S").and_then(|style| style.name()).as_deref() {
            Some(b"D") => label.push_str(&number.to_string()),
            Some(b"R") => label.push_str(&roman(number)),
            Some(b"r") => label.push_str(&roman(number).to_lowercase()),
            Some(b"A") => label.push_str(&letters(number)),
            Some(b"a") => label.push_str(&letters(number).to_lowercase()),
            _ => {}
        }
        Some(label).filter(|label| !label.is_empty())
    }
}

/// Called with each page and the nodes above it; false ends the search.
type Visit<'a> = &'a mut dyn FnMut(&Object, &[(Object, usize)]) -> bool;

/// Goes through the pages under `node` until `visit` returns false.
fn collect(node: &Object, depth: usize, path: &mut Path, visit: Visit<'_>) -> bool {
    let looped = node
        .number()
        .is_some_and(|own| path.iter().any(|(above, _)| above.number() == Some(own)));
    if depth > DEPTH * 2 || looped {
        return true;
    }
    let Some(kids) = node.get("Kids") else {
        return true;
    };
    for (place, kid) in kids.items().into_iter().enumerate() {
        if !kid.is_dict() {
            continue;
        }
        path.push((node.clone(), place));
        let on = if is_node(&kid) {
            collect(&kid, depth + 1, path, visit)
        } else {
            visit(&kid, path)
        };
        path.pop();
        if !on {
            return false;
        }
    }
    true
}

fn number_tree(node: &Object, depth: usize, found: &mut Vec<(i32, Object)>) {
    if let Some(list) = node.get("Nums") {
        for pair in list.items().as_chunks::<2>().0 {
            if let Some(number) = pair[0].int() {
                found.push((number, pair[1].clone()));
            }
        }
    }
    if let Some(kids) = node.get("Kids").filter(|_| depth < DEPTH) {
        for kid in kids.items() {
            number_tree(&kid, depth + 1, found);
        }
    }
}

fn roman(mut number: i32) -> String {
    const DIGITS: [(i32, &str); 13] = [
        (1000, "M"),
        (900, "CM"),
        (500, "D"),
        (400, "CD"),
        (100, "C"),
        (90, "XC"),
        (50, "L"),
        (40, "XL"),
        (10, "X"),
        (9, "IX"),
        (5, "V"),
        (4, "IV"),
        (1, "I"),
    ];
    let mut text = String::new();
    // Longer ones are nonsense, and a damaged file could ask for them.
    number = number.min(100_000);
    for (value, digit) in DIGITS {
        while number >= value {
            text.push_str(digit);
            number -= value;
        }
    }
    text
}

/// A to Z, then AA to ZZ and so on.
fn letters(number: i32) -> String {
    let index = (number - 1).clamp(0, 26 * 100);
    let letter = char::from(b'A' + (index % 26) as u8);
    std::iter::repeat_n(letter, index as usize / 26 + 1).collect()
}

/// Between a page's own coordinates, as its content has them, and prev's:
/// points from the top left of the page as it is shown.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct PageSpace {
    /// From the page's own to prev's.
    matrix: [f64; 6],
    size: Size,
}

fn page_box(page: &Object, key: &str) -> Option<[f64; 4]> {
    let [a, b, c, d] = page.get_inheritable(key)?.numbers()?;
    let area = [a.min(c), b.min(d), a.max(c), b.max(d)];
    (area[2] > area[0] && area[3] > area[1]).then_some(area)
}

impl PageSpace {
    pub fn of(page: &Object) -> Self {
        let media = page_box(page, "MediaBox").unwrap_or([0.0, 0.0, 612.0, 792.0]);
        let [x0, y0, x1, y1] = page_box(page, "CropBox")
            .map(|crop| {
                [
                    media[0].max(crop[0]),
                    media[1].max(crop[1]),
                    media[2].min(crop[2]),
                    media[3].min(crop[3]),
                ]
            })
            .filter(|both| both[2] > both[0] && both[3] > both[1])
            .unwrap_or(media);
        let unit = page
            .get("UserUnit")
            .and_then(|unit| unit.real())
            .filter(|unit| *unit > 0.0)
            .unwrap_or(1.0);
        let rotate = page
            .get_inheritable("Rotate")
            .and_then(|rotate| rotate.int())
            .unwrap_or(0);
        // Odd turns count as the nearest quarter.
        let matrix = match (rotate.rem_euclid(360) + 45) / 90 % 4 {
            0 => [1.0, 0.0, 0.0, -1.0, -x0, y1],
            1 => [0.0, 1.0, 1.0, 0.0, -y0, -x0],
            2 => [-1.0, 0.0, 0.0, 1.0, x1, -y0],
            _ => [0.0, -1.0, -1.0, 0.0, y1, x1],
        };
        let (width, height) = ((x1 - x0) * unit, (y1 - y0) * unit);
        Self {
            matrix: matrix.map(|value| value * unit),
            size: match matrix[0] == 0.0 {
                true => Size::new(height as f32, width as f32),
                false => Size::new(width as f32, height as f32),
            },
        }
    }

    pub fn size(&self) -> Size {
        self.size
    }

    pub fn matrix(&self) -> [f64; 6] {
        self.matrix
    }

    pub fn to_prev(self, x: f64, y: f64) -> Point {
        let [a, b, c, d, e, f] = self.matrix;
        Point::new((a * x + c * y + e) as f32, (b * x + d * y + f) as f32)
    }

    pub fn to_page(self, point: Point) -> (f64, f64) {
        let [a, b, c, d, e, f] = self.matrix;
        let (x, y) = (f64::from(point.x) - e, f64::from(point.y) - f);
        // Quarter turns only, so one of the diagonals is zero.
        let determinant = a * d - b * c;
        ((d * x - c * y) / determinant, (a * y - b * x) / determinant)
    }

    pub fn rect_to_prev(self, [x0, y0, x1, y1]: [f64; 4]) -> Rect {
        let (a, b) = (self.to_prev(x0, y0), self.to_prev(x1, y1));
        Rect::new(a.x.min(b.x), a.y.min(b.y), a.x.max(b.x), a.y.max(b.y))
    }

    pub fn rect_to_page(self, rect: Rect) -> [f64; 4] {
        let (a, b) = (
            self.to_page(Point::new(rect.x0, rect.y0)),
            self.to_page(Point::new(rect.x1, rect.y1)),
        );
        [a.0.min(b.0), a.1.min(b.1), a.0.max(b.0), a.1.max(b.1)]
    }

    /// Quarter turns clockwise from the page's own coordinates to prev's.
    pub fn turns(self) -> usize {
        match self.matrix {
            [a, ..] if a > 0.0 => 0,
            [_, b, ..] if b > 0.0 => 1,
            [a, ..] if a < 0.0 => 2,
            _ => 3,
        }
    }
}
