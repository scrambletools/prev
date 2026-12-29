//! The objects of a PDF file, to read and to change. Reading follows
//! references by itself, and a file with a damaged table of its objects is
//! read by looking through all of it.

mod crypt;
mod filter;
mod graft;
mod lexer;
mod read;
mod tree;
mod write;

use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::ops::Range;
use std::rc::Rc;
use std::sync::Arc;

use crate::engine::{Error, Result};
use crypt::Crypt;
use lexer::Lexer;

pub(crate) use filter::deflate as packed;
pub(crate) use graft::Graft;
pub(crate) use tree::PageSpace;
pub(crate) use write::WriteOptions;

/// The bytes of a file, shared with what else reads it.
pub(crate) type Bytes = Arc<Vec<u8>>;

type Dict = Vec<(Rc<[u8]>, Value)>;

/// References that lead to references, further than any real file goes.
const DEPTH: usize = 32;

#[derive(Debug, Clone)]
enum Value {
    Null,
    Bool(bool),
    Int(i64),
    Real(f64),
    Name(Rc<[u8]>),
    Text(Rc<[u8]>),
    Array(Rc<RefCell<Vec<Value>>>),
    Dict(Rc<RefCell<Dict>>),
    Ref(i32),
}

/// The data of a stream as it is in the file, still compressed.
#[derive(Debug, Clone)]
enum Data {
    /// In a file, and encrypted there or not.
    Part(Bytes, Range<usize>, bool),
    Own(Rc<Vec<u8>>),
}

/// An object of the file: its value, and its data if it is a stream.
struct Slot {
    value: Value,
    data: RefCell<Option<Data>>,
}

/// Where the file has an object.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Place {
    Free,
    At(usize),
    /// In an object stream.
    In(i32),
}

/// Numbers from here on are a damaged file's, and new objects do not go on
/// after them.
const HIGHEST: i32 = 1 << 28;

#[derive(Debug, Clone, Copy)]
struct Entry {
    place: Place,
    generation: u16,
}

struct Store {
    bytes: Bytes,
    entries: RefCell<BTreeMap<i32, Entry>>,
    slots: RefCell<HashMap<i32, Rc<Slot>>>,
    /// Objects being read, against loops.
    reading: RefCell<HashSet<i32>>,
    /// Objects changed or deleted since the file was opened.
    changed: RefCell<BTreeSet<i32>>,
    trailer: RefCell<Rc<RefCell<Dict>>>,
    crypt: RefCell<Option<Crypt>>,
    /// Encrypted in a way that is not known here.
    locked: Cell<bool>,
    /// Where the newest table of objects is, and whether it is a stream.
    /// Without one that is whole, changes cannot be appended.
    table: Cell<Option<(usize, bool)>>,
    repaired: Cell<bool>,
    next: Cell<i32>,
    pages: RefCell<Option<Rc<Vec<Object>>>>,
    /// Objects prev made, which nothing but what they were made for uses.
    own: RefCell<HashSet<i32>>,
}

/// An open PDF file, cheap to clone.
#[derive(Clone)]
pub(crate) struct Pdf(Rc<Store>);

/// A value in a file, or a reference to one. Changes through it reach the
/// file when it is, or is in, an object of the file.
#[derive(Clone)]
pub(crate) struct Object {
    pdf: Pdf,
    value: Value,
    /// The object this value is written out in.
    owner: Option<i32>,
}

fn broken(message: &str) -> Error {
    Error::Open(message.into())
}

impl Pdf {
    pub fn open(bytes: Bytes) -> Result<Self> {
        let pdf = Self::empty(bytes);
        let read = pdf.read_tables();
        if read.is_err()
            || pdf
                .catalog()
                .get("Pages")
                .is_none_or(|pages| !pages.is_dict())
        {
            pdf.repair()?;
        }
        pdf.start_crypt();
        if !pdf.needs_password() && pdf.page_count() == 0 && !pdf.0.repaired.get() {
            pdf.repair()?;
            pdf.start_crypt();
        }
        if !pdf.needs_password() && !pdf.catalog().is_dict() {
            return Err(broken("no document catalog"));
        }
        Ok(pdf)
    }

    /// A file with no pages.
    pub fn new() -> Self {
        let pdf = Self::empty(Bytes::default());
        let pages = pdf.parse("<</Type/Pages/Kids[]/Count 0>>");
        let pages = pdf.add(&pages);
        let catalog = pdf.parse("<</Type/Catalog>>");
        catalog.put("Pages", pages);
        let catalog = pdf.add(&catalog);
        pdf.trailer().put("Root", catalog);
        pdf
    }

    fn empty(bytes: Bytes) -> Self {
        Self(Rc::new(Store {
            bytes,
            entries: RefCell::default(),
            slots: RefCell::default(),
            reading: RefCell::default(),
            changed: RefCell::default(),
            trailer: RefCell::default(),
            crypt: RefCell::default(),
            locked: Cell::new(false),
            table: Cell::new(None),
            repaired: Cell::new(false),
            next: Cell::new(1),
            pages: RefCell::default(),
            own: RefCell::default(),
        }))
    }

    /// Whether both are the same open file.
    fn is(&self, other: &Pdf) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }

    fn wrap(&self, value: Value) -> Object {
        Object {
            pdf: self.clone(),
            value,
            owner: None,
        }
    }

    pub fn trailer(&self) -> Object {
        self.wrap(Value::Dict(Rc::clone(&self.0.trailer.borrow())))
    }

    pub fn catalog(&self) -> Object {
        self.trailer()
            .get("Root")
            .unwrap_or_else(|| self.wrap(Value::Null))
    }

    /// A reference to the object with this number, which need not exist.
    pub fn object(&self, number: i32) -> Object {
        self.wrap(Value::Ref(number))
    }

    pub fn null(&self) -> Object {
        self.wrap(Value::Null)
    }

    pub fn dict(&self) -> Object {
        self.wrap(Value::Dict(Rc::default()))
    }

    pub fn array(&self) -> Object {
        self.wrap(Value::Array(Rc::default()))
    }

    pub fn name(&self, name: impl AsRef<[u8]>) -> Object {
        self.wrap(Value::Name(name.as_ref().into()))
    }

    pub fn int(&self, value: i32) -> Object {
        self.wrap(Value::Int(value.into()))
    }

    pub fn real(&self, value: f32) -> Object {
        self.wrap(real(value))
    }

    pub fn numbers(&self, values: &[f32]) -> Object {
        let values = values.iter().map(|value| real(*value)).collect();
        self.wrap(Value::Array(Rc::new(RefCell::new(values))))
    }

    /// Text for people to read, in the encoding that holds it.
    pub fn text(&self, text: &str) -> Object {
        let bytes = if text.is_ascii() {
            text.as_bytes().to_vec()
        } else {
            let mut bytes = vec![0xfe, 0xff];
            bytes.extend(text.encode_utf16().flat_map(u16::to_be_bytes));
            bytes
        };
        self.wrap(Value::Text(bytes.into()))
    }

    /// The value written as `source`, or null.
    pub fn parse(&self, source: &str) -> Object {
        self.wrap(
            Lexer::new(source.as_bytes(), 0)
                .value()
                .unwrap_or(Value::Null),
        )
    }

    /// Makes `value` an object of its own and returns the reference to it.
    pub fn add(&self, value: &Object) -> Object {
        let number = self.0.next.get();
        self.put_slot(number, value.resolved().value, None);
        self.object(number)
    }

    /// Adds a stream with `data`, not compressed, and the entries of `dict`.
    pub fn add_stream(&self, data: Vec<u8>, dict: Option<&Object>) -> Object {
        let dict = dict.map_or_else(|| self.dict(), Object::copy);
        let stream = self.add(&dict);
        stream.set_stream(data);
        stream
    }

    /// Remembers that the object has just one use and may be replaced.
    pub fn keep_own(&self, object: &Object) {
        self.0.own.borrow_mut().extend(object.number());
    }

    pub fn is_own(&self, object: &Object) -> bool {
        object
            .number()
            .is_some_and(|number| self.0.own.borrow().contains(&number))
    }

    /// Puts another stream in the place of the one `object` refers to.
    pub fn replace(&self, object: &Object, dict: &Object, data: Vec<u8>) {
        if let Some(number) = object.number() {
            self.put_slot(number, dict.copy().value, None);
            object.set_stream(data);
        }
    }

    /// Puts an object in the file under `number`.
    fn put_slot(&self, number: i32, value: Value, data: Option<Data>) {
        let slot = Slot {
            value,
            data: RefCell::new(data),
        };
        self.0.slots.borrow_mut().insert(number, Rc::new(slot));
        self.0.entries.borrow_mut().entry(number).or_insert(Entry {
            place: Place::Free,
            generation: 0,
        });
        if number < HIGHEST {
            self.0.next.set(self.0.next.get().max(number + 1));
        }
        self.touch(number);
    }

    /// Reserves a number for an object to come.
    fn reserve(&self) -> i32 {
        let number = self.0.next.get();
        self.0.next.set(number + 1);
        number
    }

    pub fn delete(&self, number: i32) {
        self.0.slots.borrow_mut().remove(&number);
        if let Some(entry) = self.0.entries.borrow_mut().get_mut(&number) {
            entry.place = Place::Free;
        }
        self.touch(number);
    }

    fn touch(&self, number: i32) {
        self.0.changed.borrow_mut().insert(number);
    }

    pub fn has_changes(&self) -> bool {
        !self.0.changed.borrow().is_empty()
    }

    /// Whether the file ends as a PDF does, with its newest table of
    /// objects, and nothing had to be looked for elsewhere.
    pub fn is_whole(&self) -> bool {
        self.0.table.get().is_some()
            && !self.0.repaired.get()
            && self.0.bytes.trim_ascii_end().ends_with(b"%%EOF")
    }

    /// Whether the object is not as it is in the file.
    pub fn is_changed(&self, number: i32) -> bool {
        self.0.changed.borrow().contains(&number)
    }

    pub fn needs_password(&self) -> bool {
        self.0.locked.get()
            || self
                .0
                .crypt
                .borrow()
                .as_ref()
                .is_some_and(|crypt| !crypt.is_open())
    }

    pub fn authenticate(&self, password: &str) -> bool {
        if !self.needs_password() {
            return true;
        }
        let opened = self
            .0
            .crypt
            .borrow_mut()
            .as_mut()
            .is_some_and(|crypt| crypt.open(password));
        if opened {
            self.forget();
            if self.page_count() == 0 && !self.0.repaired.get() && self.repair().is_ok() {
                self.start_crypt();
                if let Some(crypt) = self.0.crypt.borrow_mut().as_mut() {
                    crypt.open(password);
                }
            }
            if self.0.repaired.get() {
                self.expand_object_streams();
            }
        }
        opened
    }

    /// Drops what was read before the password was known.
    fn forget(&self) {
        self.0.slots.borrow_mut().clear();
        *self.0.pages.borrow_mut() = None;
    }

    fn start_crypt(&self) {
        *self.0.crypt.borrow_mut() = None;
        self.0.locked.set(false);
        let Some(dict) = self.trailer().get("Encrypt").filter(Object::is_dict) else {
            if self.0.repaired.get() {
                self.expand_object_streams();
            }
            return;
        };
        let id = self
            .trailer()
            .get("ID")
            .and_then(|id| id.at(0)?.bytes())
            .unwrap_or_default();
        let mut crypt = Crypt::of(&dict, &id);
        if let Some(crypt) = &mut crypt {
            crypt.open("");
        }
        self.0.locked.set(crypt.is_none());
        let open = crypt.as_ref().is_some_and(Crypt::is_open);
        *self.0.crypt.borrow_mut() = crypt;
        self.forget();
        if open && self.0.repaired.get() {
            self.expand_object_streams();
        }
    }

    // Reading the tables of objects.

    fn read_tables(&self) -> Result<()> {
        let bytes = Arc::clone(&self.0.bytes);
        let tail = bytes.len().saturating_sub(2048);
        let at = bytes[tail..]
            .windows(9)
            .rposition(|window| window == b"startxref")
            .ok_or_else(|| broken("no startxref"))?;
        let mut start = Lexer::new(&bytes, tail + at + 9)
            .unsigned()
            .ok_or_else(|| broken("no startxref"))? as usize;
        let mut seen = HashSet::new();
        let mut newest = None;
        let mut trailer: Option<Dict> = None;
        let mut hybrid = Vec::new();
        loop {
            if !seen.insert(start) || seen.len() > 10_000 {
                break;
            }
            let (dict, is_stream) = self.read_table(&bytes, start)?;
            newest.get_or_insert((start, is_stream));
            let int = |key: &[u8]| {
                dict.iter()
                    .find(|(name, _)| **name == *key)
                    .and_then(|(_, value)| match value {
                        Value::Int(value) => usize::try_from(*value).ok(),
                        Value::Real(value) => Some(*value as usize),
                        _ => None,
                    })
            };
            let before = int(b"Prev");
            hybrid.extend(int(b"XRefStm"));
            while let Some(also) = hybrid.pop() {
                if seen.insert(also) {
                    self.read_table(&bytes, also)?;
                }
            }
            match &mut trailer {
                None => trailer = Some(dict),
                Some(trailer) => {
                    for (key, value) in dict {
                        if !trailer.iter().any(|(known, _)| *known == key) {
                            trailer.push((key, value));
                        }
                    }
                }
            }
            match before {
                Some(before) => start = before,
                None => break,
            }
        }
        let mut trailer = trailer.unwrap_or_default();
        // What only described the table's own stream.
        trailer
            .retain(|(key, _)| matches!(&**key, b"Root" | b"Info" | b"ID" | b"Encrypt" | b"Size"));
        *self.0.trailer.borrow_mut() = Rc::new(RefCell::new(trailer));
        self.0.table.set(newest);
        self.count_objects();
        Ok(())
    }

    fn count_objects(&self) {
        let last = self
            .0
            .entries
            .borrow()
            .range(..HIGHEST)
            .next_back()
            .map_or(0, |(number, _)| *number);
        let size = self
            .trailer()
            .get("Size")
            .and_then(|size| size.int())
            .filter(|size| *size < HIGHEST)
            .unwrap_or(0);
        self.0.next.set((last + 1).max(size).max(1));
    }

    /// Notes an entry of a table, unless a newer one had the object.
    fn note(&self, number: i32, place: Place, generation: u16) {
        self.0
            .entries
            .borrow_mut()
            .entry(number)
            .or_insert(Entry { place, generation });
    }

    fn read_table(&self, bytes: &Bytes, start: usize) -> Result<(Dict, bool)> {
        let mut lexer = Lexer::new(bytes, start);
        if !lexer.accept(b"xref") {
            return Ok((self.read_table_stream(bytes, start)?, true));
        }
        loop {
            if lexer.accept(b"trailer") {
                break;
            }
            let (Some(first), Some(count)) = (lexer.unsigned(), lexer.unsigned()) else {
                return Err(broken("damaged table of objects"));
            };
            for number in first..first.saturating_add(count) {
                let (Some(at), Some(generation)) = (lexer.unsigned(), lexer.unsigned()) else {
                    return Err(broken("damaged table of objects"));
                };
                let used = match lexer.word() {
                    b"n" => true,
                    b"f" => false,
                    _ => return Err(broken("damaged table of objects")),
                };
                let place = if used && at > 0 {
                    Place::At(at as usize)
                } else {
                    Place::Free
                };
                let number =
                    i32::try_from(number).map_err(|_| broken("damaged table of objects"))?;
                self.note(number, place, generation as u16);
            }
        }
        match lexer.value() {
            Some(Value::Dict(dict)) => Ok((dict.take(), false)),
            _ => Err(broken("no trailer")),
        }
    }

    fn read_table_stream(&self, bytes: &Bytes, start: usize) -> Result<Dict> {
        let damaged = || broken("damaged table of objects");
        let (_, value, data) = self.object_at(bytes, start, None).ok_or_else(damaged)?;
        let dict = self.wrap(value.clone());
        if dict.get("Type").and_then(|kind| kind.name()).as_deref() != Some(b"XRef") {
            return Err(damaged());
        }
        let Some(Data::Part(_, range, _)) = data else {
            return Err(damaged());
        };
        let (table, _) = filter::unpack(bytes[range].to_vec(), filter::filters(&dict))?;
        let widths: Vec<usize> = dict
            .get("W")
            .map(|widths| widths.items())
            .unwrap_or_default()
            .iter()
            .filter_map(|width| usize::try_from(width.int()?).ok())
            .collect();
        let [kind_width, first_width, second_width] = widths[..] else {
            return Err(damaged());
        };
        let row = kind_width + first_width + second_width;
        if row == 0 || row > 64 {
            return Err(damaged());
        }
        let size = dict.get("Size").and_then(|size| size.int()).unwrap_or(0);
        let ranges: Vec<i32> = match dict.get("Index") {
            Some(index) => index.items().iter().filter_map(Object::int).collect(),
            None => vec![0, size],
        };
        let mut rows = table.chunks_exact(row);
        let field = |bytes: &[u8]| {
            bytes
                .iter()
                .fold(0_u64, |value, byte| value << 8 | u64::from(*byte))
        };
        'ranges: for range in ranges.as_chunks::<2>().0 {
            for number in range[0]..range[0].saturating_add(range[1]) {
                let Some(row) = rows.next() else {
                    break 'ranges;
                };
                let (kind, rest) = row.split_at(kind_width);
                let (first, second) = rest.split_at(first_width);
                let kind = if kind_width == 0 { 1 } else { field(kind) };
                let (first, second) = (field(first), field(second));
                match kind {
                    0 => self.note(number, Place::Free, second as u16),
                    1 => self.note(number, Place::At(first as usize), second as u16),
                    2 => self.note(number, Place::In(first as i32), 0),
                    _ => {}
                }
            }
        }
        let Value::Dict(dict) = value else {
            return Err(damaged());
        };
        Ok(dict.take())
    }

    /// The object that starts at `at`: its number, value and data.
    fn object_at(
        &self,
        bytes: &Bytes,
        at: usize,
        crypt: Option<&Crypt>,
    ) -> Option<(i32, Value, Option<Data>)> {
        if at >= bytes.len() {
            return None;
        }
        let mut lexer = Lexer::new(bytes, at);
        let number = i32::try_from(lexer.unsigned()?).ok()?;
        let generation = lexer.unsigned()? as u16;
        if !lexer.accept(b"obj") {
            return None;
        }
        let decrypt = |text: Vec<u8>| match crypt {
            Some(crypt) => crypt.decrypt_text(number, generation, text),
            None => text,
        };
        if crypt.is_some() {
            lexer.decrypt = Some(&decrypt);
        }
        let value = lexer.value().unwrap_or(Value::Null);
        let Value::Dict(_) = &value else {
            return Some((number, value, None));
        };
        if !lexer.accept(b"stream") {
            return Some((number, value, None));
        }
        let mut start = lexer.at;
        match (bytes.get(start), bytes.get(start + 1)) {
            (Some(b'\r'), Some(b'\n')) => start += 2,
            (Some(b'\r' | b'\n'), _) => start += 1,
            _ => {}
        }
        let given = self
            .wrap(value.clone())
            .get("Length")
            .and_then(|length| usize::try_from(length.int()?).ok())
            .and_then(|length| start.checked_add(length))
            .filter(|end| *end <= bytes.len())
            .filter(|end| Lexer::new(bytes, *end).accept(b"endstream"));
        let end = given.unwrap_or_else(|| {
            let end = find(&bytes[start..], b"endstream")
                .or_else(|| find(&bytes[start..], b"endobj"))
                .map_or(bytes.len(), |length| start + length);
            // The line end before the word is not data.
            let data = &bytes[start..end];
            end - match data {
                [.., b'\r', b'\n'] => 2,
                [.., b'\r' | b'\n'] => 1,
                _ => 0,
            }
        });
        let data = Data::Part(Arc::clone(bytes), start..end, false);
        Some((number, value, Some(data)))
    }

    fn slot(&self, number: i32) -> Option<Rc<Slot>> {
        if let Some(slot) = self.0.slots.borrow().get(&number) {
            return Some(Rc::clone(slot));
        }
        let entry = self.0.entries.borrow().get(&number).copied()?;
        if entry.place == Place::Free || !self.0.reading.borrow_mut().insert(number) {
            return None;
        }
        let read = self.read_object(number, entry);
        self.0.reading.borrow_mut().remove(&number);
        let slot = match read {
            Some((value, data)) => Rc::new(Slot {
                value,
                data: RefCell::new(data),
            }),
            // Reading the whole file may find it elsewhere.
            None if !self.0.repaired.get() => {
                if self.repair().is_ok() {
                    if self.0.crypt.borrow().as_ref().is_none_or(Crypt::is_open) {
                        self.expand_object_streams();
                    }
                    return self.slot(number);
                }
                return None;
            }
            None => return None,
        };
        // Reading it may have led to a repair that found it too.
        Some(Rc::clone(
            self.0.slots.borrow_mut().entry(number).or_insert(slot),
        ))
    }

    fn read_object(&self, number: i32, entry: Entry) -> Option<(Value, Option<Data>)> {
        match entry.place {
            Place::Free => None,
            Place::At(at) => {
                let crypt = self.0.crypt.borrow();
                let crypt = crypt.as_ref().filter(|crypt| {
                    // The dictionary about the encryption is not encrypted.
                    crypt.is_open() && self.encryption_object() != Some(number)
                });
                let (found, value, mut data) = self.object_at(&self.0.bytes, at, crypt)?;
                if found != number {
                    return None;
                }
                if let (Some(crypt), Some(Data::Part(_, _, encrypted))) = (crypt, &mut data) {
                    *encrypted = crypt.covers(&self.wrap(value.clone()));
                }
                Some((value, data))
            }
            Place::In(stream) => {
                self.read_object_stream(stream)?;
                let slot = Rc::clone(self.0.slots.borrow().get(&number)?);
                Some((slot.value.clone(), None))
            }
        }
    }

    fn encryption_object(&self) -> Option<i32> {
        let trailer = self.0.trailer.borrow();
        let trailer = trailer.borrow();
        trailer
            .iter()
            .find(|(key, _)| **key == *b"Encrypt")
            .and_then(|(_, value)| match value {
                Value::Ref(number) => Some(*number),
                _ => None,
            })
    }

    /// Reads every object in an object stream that is still where the file
    /// had it. Returns their numbers.
    fn read_object_stream(&self, stream: i32) -> Option<Vec<i32>> {
        let object = self.object(stream);
        if !object.is_stream() {
            return None;
        }
        let first = usize::try_from(object.get("First")?.int()?).ok()?;
        let count = object.get("N")?.int()?;
        let data = object.stream().ok()?;
        let mut head = Lexer::new(&data, 0);
        let mut found = Vec::new();
        for _ in 0..count {
            let (Some(number), Some(at)) = (head.unsigned(), head.unsigned()) else {
                break;
            };
            let Ok(number) = i32::try_from(number) else {
                continue;
            };
            found.push(number);
            let current = self
                .0
                .entries
                .borrow()
                .get(&number)
                .map(|entry| entry.place);
            if current != Some(Place::In(stream)) || self.0.slots.borrow().contains_key(&number) {
                continue;
            }
            let value = Lexer::new(&data, first.saturating_add(at as usize).min(data.len()))
                .value()
                .unwrap_or(Value::Null);
            let slot = Rc::new(Slot {
                value,
                data: RefCell::new(None),
            });
            self.0.slots.borrow_mut().insert(number, slot);
        }
        Some(found)
    }

    /// Finds the objects by looking through the file. What was changed
    /// since it was opened stays.
    fn repair(&self) -> Result<()> {
        self.0.repaired.set(true);
        self.0.table.set(None);
        let bytes = Arc::clone(&self.0.bytes);
        let mut entries = BTreeMap::new();
        let mut trailer: Dict = Vec::new();
        let mut merge = |dict: &Dict| {
            for (key, value) in dict {
                if !matches!(&**key, b"Root" | b"Info" | b"ID" | b"Encrypt") {
                    continue;
                }
                match trailer.iter_mut().find(|(known, _)| known == key) {
                    Some((_, old)) => *old = value.clone(),
                    None => trailer.push((key.clone(), value.clone())),
                }
            }
        };
        let mut at = 0;
        while let Some(found) = find_any(&bytes[at..]) {
            let place = at + found;
            if bytes[place] == b't' {
                at = place + 7;
                if let Some(Value::Dict(dict)) = Lexer::new(&bytes, at).value() {
                    merge(&dict.borrow());
                }
                continue;
            }
            at = place + 3;
            let Some((start, number, generation)) = header_before(&bytes, place) else {
                continue;
            };
            let entry = Entry {
                place: Place::At(start),
                generation,
            };
            entries.insert(number, entry);
            // Past the data of a stream, which can hold anything. Not past
            // its dictionary alone: what follows might not be its end.
            if let Some((_, value, Some(Data::Part(_, range, _)))) =
                self.object_at(&bytes, start, None)
            {
                at = at.max(range.end);
                let dict = self.wrap(value);
                if dict.get("Type").and_then(|kind| kind.name()).as_deref() == Some(b"XRef")
                    && let Value::Dict(dict) = &dict.value
                {
                    merge(&dict.borrow());
                }
            }
        }
        if entries.is_empty() {
            return Err(broken("no objects found"));
        }
        *self.0.entries.borrow_mut() = entries;
        let changed = self.0.changed.borrow();
        self.0
            .slots
            .borrow_mut()
            .retain(|number, _| changed.contains(number));
        drop(changed);
        *self.0.pages.borrow_mut() = None;
        *self.0.trailer.borrow_mut() = Rc::new(RefCell::new(trailer));
        self.count_objects();
        if self.trailer().get("Encrypt").is_none() {
            self.expand_object_streams();
        }
        if !self.catalog().is_dict() {
            self.find_catalog();
        }
        Ok(())
    }

    /// Notes the objects in object streams, once those can be read.
    fn expand_object_streams(&self) {
        let streams: Vec<(usize, i32)> = {
            let entries = self.0.entries.borrow();
            let mut streams: Vec<(usize, i32)> = entries
                .iter()
                .filter_map(|(number, entry)| match entry.place {
                    Place::At(at) => Some((at, *number)),
                    _ => None,
                })
                .collect();
            streams.sort_unstable();
            streams
        };
        for (at, stream) in streams {
            let kind = {
                let end = (at + 1024).min(self.0.bytes.len());
                find(&self.0.bytes[at..end], b"ObjStm").is_some()
            };
            if !kind || !self.object(stream).is_stream() {
                continue;
            }
            let Some(numbers) = self.read_object_stream(stream) else {
                continue;
            };
            let mut entries = self.0.entries.borrow_mut();
            for number in numbers {
                // Not over one later in the file.
                let later = entries
                    .get(&number)
                    .is_some_and(|entry| matches!(entry.place, Place::At(other) if other > at));
                if !later && !self.is_changed(number) {
                    entries.insert(
                        number,
                        Entry {
                            place: Place::In(stream),
                            generation: 0,
                        },
                    );
                    self.0.slots.borrow_mut().remove(&number);
                }
            }
        }
        self.count_objects();
        if !self.catalog().is_dict() {
            self.find_catalog();
        }
    }

    fn find_catalog(&self) {
        let numbers: Vec<i32> = self.0.entries.borrow().keys().copied().collect();
        for number in numbers.into_iter().rev() {
            let object = self.object(number);
            if object.get("Type").and_then(|kind| kind.name()).as_deref() == Some(b"Catalog") {
                self.trailer().put("Root", object);
                return;
            }
        }
    }
}

fn real(value: f32) -> Value {
    if value.fract() == 0.0 && value.abs() < 1e9 {
        Value::Int(value as i64)
    } else {
        // As short as it reads the same, not with a double's digits.
        Value::Real(value.to_string().parse().unwrap_or(0.0))
    }
}

fn find(data: &[u8], word: &[u8]) -> Option<usize> {
    let first = *word.first()?;
    let mut at = 0;
    while let Some(next) = data[at..].iter().position(|byte| *byte == first) {
        at += next;
        if data[at..].starts_with(word) {
            return Some(at);
        }
        at += 1;
    }
    None
}

/// The next `obj` or `trailer`.
fn find_any(data: &[u8]) -> Option<usize> {
    let mut at = 0;
    loop {
        at += data[at..]
            .iter()
            .position(|byte| matches!(byte, b'o' | b't'))?;
        if data[at..].starts_with(b"obj") || data[at..].starts_with(b"trailer") {
            return Some(at);
        }
        at += 1;
    }
}

/// The start, number and generation of the object whose `obj` is at `at`.
fn header_before(data: &[u8], at: usize) -> Option<(usize, i32, u16)> {
    let back = |mut at: usize| {
        let mut end = at;
        while end > 0 && lexer::is_space(data[end - 1]) {
            end -= 1;
        }
        at = end;
        while at > 0 && data[at - 1].is_ascii_digit() {
            at -= 1;
        }
        (at < end).then_some((at, end))
    };
    let number = |(start, end): (usize, usize)| -> Option<u64> {
        std::str::from_utf8(&data[start..end]).ok()?.parse().ok()
    };
    let generation = back(at)?;
    let object = back(generation.0)?;
    if object.1 == generation.0 {
        return None;
    }
    Some((
        object.0,
        i32::try_from(number(object)?).ok()?,
        number(generation)? as u16,
    ))
}

impl std::fmt::Debug for Object {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.source())
    }
}

impl Object {
    pub fn pdf(&self) -> &Pdf {
        &self.pdf
    }

    /// What a reference leads to, or the value itself.
    fn resolved(&self) -> Object {
        let mut object = self.clone();
        for _ in 0..DEPTH {
            let Value::Ref(number) = object.value else {
                return object;
            };
            object.value = match self.pdf.slot(number) {
                Some(slot) => slot.value.clone(),
                None => Value::Null,
            };
            object.owner = Some(number);
        }
        self.pdf.null()
    }

    /// The object's number when it is a reference.
    pub fn number(&self) -> Option<i32> {
        match self.value {
            Value::Ref(number) => Some(number),
            _ => None,
        }
    }

    /// Whether both are the same object, or the same part of one.
    pub fn is_same(&self, other: &Object) -> bool {
        match (&self.value, &other.value) {
            (Value::Ref(a), Value::Ref(b)) => a == b,
            (Value::Dict(a), Value::Dict(b)) => Rc::ptr_eq(a, b),
            _ => false,
        }
    }

    pub fn is_null(&self) -> bool {
        matches!(self.resolved().value, Value::Null)
    }

    pub fn is_dict(&self) -> bool {
        matches!(self.resolved().value, Value::Dict(_))
    }

    pub fn is_array(&self) -> bool {
        matches!(self.resolved().value, Value::Array(_))
    }

    pub fn is_text(&self) -> bool {
        matches!(self.resolved().value, Value::Text(_))
    }

    pub fn is_stream(&self) -> bool {
        self.slot().is_some_and(|slot| slot.data.borrow().is_some())
    }

    /// The object the reference leads to.
    fn slot(&self) -> Option<Rc<Slot>> {
        let resolved = self.resolved();
        self.number()?;
        self.pdf.slot(resolved.owner?)
    }

    pub fn bool(&self) -> Option<bool> {
        match self.resolved().value {
            Value::Bool(value) => Some(value),
            _ => None,
        }
    }

    pub fn int(&self) -> Option<i32> {
        match self.resolved().value {
            Value::Int(value) => i32::try_from(value).ok(),
            Value::Real(value) => Some(value as i32),
            _ => None,
        }
    }

    /// The number as a whole one, only if it is written as one.
    pub fn whole(&self) -> Option<i32> {
        match self.resolved().value {
            Value::Int(value) => i32::try_from(value).ok(),
            _ => None,
        }
    }

    pub fn real(&self) -> Option<f64> {
        match self.resolved().value {
            Value::Int(value) => Some(value as f64),
            Value::Real(value) => Some(value),
            _ => None,
        }
    }

    pub fn name(&self) -> Option<Vec<u8>> {
        match self.resolved().value {
            Value::Name(name) => Some(name.to_vec()),
            _ => None,
        }
    }

    /// The bytes of a string.
    pub fn bytes(&self) -> Option<Vec<u8>> {
        match self.resolved().value {
            Value::Text(text) => Some(text.to_vec()),
            _ => None,
        }
    }

    /// A string as text, or a name as it is.
    pub fn text(&self) -> Option<String> {
        match self.resolved().value {
            Value::Text(text) => Some(crate::rich::decode_text_string(&text)),
            Value::Name(name) => Some(String::from_utf8_lossy(&name).into_owned()),
            _ => None,
        }
    }

    /// The first `N` of an array's numbers.
    pub fn numbers<const N: usize>(&self) -> Option<[f64; N]> {
        let items = self.items();
        let mut numbers = [0.0; N];
        if items.len() < N {
            return None;
        }
        for (number, item) in numbers.iter_mut().zip(items) {
            *number = item.real()?;
        }
        Some(numbers)
    }

    pub fn all_numbers(&self) -> Vec<f64> {
        self.items()
            .iter()
            .map(|item| item.real().unwrap_or(0.0))
            .collect()
    }

    fn within(&self, value: Value) -> Object {
        Object {
            pdf: self.pdf.clone(),
            owner: match value {
                Value::Ref(_) => None,
                _ => self.owner,
            },
            value,
        }
    }

    /// An entry of a dictionary; none when it is null.
    pub fn get(&self, key: impl AsRef<[u8]>) -> Option<Object> {
        let key = key.as_ref();
        let resolved = self.resolved();
        let Value::Dict(dict) = &resolved.value else {
            return None;
        };
        let value = dict
            .borrow()
            .iter()
            .find(|(known, _)| **known == *key)
            .map(|(_, value)| value.clone())?;
        Some(resolved.within(value)).filter(|value| !value.is_null())
    }

    /// An entry of a page or form field, or of what it is under.
    pub fn get_inheritable(&self, key: &str) -> Option<Object> {
        let mut object = self.clone();
        for _ in 0..DEPTH * 2 {
            if let Some(value) = object.get(key) {
                return Some(value);
            }
            object = object.get("Parent")?;
        }
        None
    }

    pub fn put(&self, key: impl AsRef<[u8]>, value: Object) {
        let key = key.as_ref();
        let resolved = self.resolved();
        let Value::Dict(dict) = &resolved.value else {
            return;
        };
        let mut dict = dict.borrow_mut();
        match dict.iter_mut().find(|(known, _)| **known == *key) {
            Some((_, old)) => *old = value.value,
            None => dict.push((key.into(), value.value)),
        }
        drop(dict);
        resolved.touch();
    }

    pub fn delete(&self, key: impl AsRef<[u8]>) {
        let key = key.as_ref();
        let resolved = self.resolved();
        let Value::Dict(dict) = &resolved.value else {
            return;
        };
        let before = dict.borrow().len();
        dict.borrow_mut().retain(|(known, _)| **known != *key);
        if dict.borrow().len() != before {
            resolved.touch();
        }
    }

    fn touch(&self) {
        if let Some(owner) = self.owner {
            self.pdf.touch(owner);
        }
    }

    /// The entries of a dictionary, without null ones.
    pub fn entries(&self) -> Vec<(Vec<u8>, Object)> {
        let resolved = self.resolved();
        let Value::Dict(dict) = &resolved.value else {
            return Vec::new();
        };
        let entries: Vec<(Rc<[u8]>, Value)> = dict.borrow().clone();
        entries
            .into_iter()
            .map(|(key, value)| (key.to_vec(), resolved.within(value)))
            .filter(|(_, value)| !value.is_null())
            .collect()
    }

    /// How many items an array has.
    pub fn len(&self) -> usize {
        match &self.resolved().value {
            Value::Array(items) => items.borrow().len(),
            _ => 0,
        }
    }

    pub fn at(&self, index: usize) -> Option<Object> {
        let resolved = self.resolved();
        let Value::Array(items) = &resolved.value else {
            return None;
        };
        let value = items.borrow().get(index).cloned()?;
        Some(resolved.within(value))
    }

    pub fn items(&self) -> Vec<Object> {
        let resolved = self.resolved();
        let Value::Array(items) = &resolved.value else {
            return Vec::new();
        };
        let items = items.borrow().clone();
        items
            .into_iter()
            .map(|value| resolved.within(value))
            .collect()
    }

    pub fn insert(&self, index: usize, value: Object) {
        let resolved = self.resolved();
        if let Value::Array(items) = &resolved.value {
            let mut items = items.borrow_mut();
            let index = index.min(items.len());
            items.insert(index, value.value);
            drop(items);
            resolved.touch();
        }
    }

    pub fn push(&self, value: Object) {
        self.insert(usize::MAX, value);
    }

    pub fn remove(&self, index: usize) {
        let resolved = self.resolved();
        if let Value::Array(items) = &resolved.value
            && index < items.borrow().len()
        {
            items.borrow_mut().remove(index);
            resolved.touch();
        }
    }

    /// A new dictionary or array with the same entries.
    pub fn copy(&self) -> Object {
        self.pdf.wrap(match self.resolved().value {
            Value::Dict(dict) => Value::Dict(Rc::new(RefCell::new(dict.borrow().clone()))),
            Value::Array(items) => Value::Array(Rc::new(RefCell::new(items.borrow().clone()))),
            other => other,
        })
    }

    /// A stream's data as it is in the file, but not encrypted.
    pub fn raw_stream(&self) -> Result<Vec<u8>> {
        let missing = || Error::Engine("not a stream".into());
        let slot = self.slot().ok_or_else(missing)?;
        let data = slot.data.borrow().clone().ok_or_else(missing)?;
        Ok(match data {
            Data::Own(data) => data.to_vec(),
            Data::Part(bytes, range, false) => bytes[range].to_vec(),
            Data::Part(bytes, range, true) => {
                let number = self.resolved().owner.ok_or_else(missing)?;
                let generation = self.pdf.generation(number);
                let crypt = self.pdf.0.crypt.borrow();
                let crypt = crypt.as_ref().ok_or_else(missing)?;
                crypt.decrypt_stream(number, generation, bytes[range].to_vec())
            }
        })
    }

    /// A stream's data, unpacked. An error for one packed as an image.
    pub fn stream(&self) -> Result<Vec<u8>> {
        match filter::unpack(self.raw_stream()?, filter::filters(self))? {
            (data, None) => Ok(data),
            (_, Some((name, _))) => Err(Error::Engine(format!(
                "a stream holds a {} image",
                String::from_utf8_lossy(&name)
            ))),
        }
    }

    /// Replaces a stream's data with `data`, not compressed.
    pub fn set_stream(&self, data: Vec<u8>) {
        for key in ["Filter", "DecodeParms", "DL"] {
            self.delete(key);
        }
        self.set_raw_stream(data);
    }

    /// Replaces a stream's data with `data`, which its `/Filter` fits.
    pub fn set_raw_stream(&self, data: Vec<u8>) {
        if let Some(slot) = self.slot() {
            *slot.data.borrow_mut() = Some(Data::Own(Rc::new(data)));
            self.resolved().touch();
        }
    }
}

impl Pdf {
    fn generation(&self, number: i32) -> u16 {
        self.0
            .entries
            .borrow()
            .get(&number)
            .map_or(0, |entry| entry.generation)
    }
}
