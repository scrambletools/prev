//! Writes a file: changes appended to what is there, or all of it anew.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::io::Write;

use super::crypt::Crypt;
use super::filter;
use super::{Object, Pdf, Place, Value};

/// Streams shorter than this are not worth compressing.
const SHORT: usize = 100;

/// How a file is written anew.
#[derive(Debug, Clone, Default)]
pub(crate) struct WriteOptions {
    /// Leaves out what nothing refers to.
    pub drop_unused: bool,
    /// Numbers the objects from 1 again, without gaps.
    pub renumber: bool,
    /// Encrypts with this password. Otherwise a file that was encrypted
    /// stays so only with `keep_encryption`.
    pub password: Option<String>,
    pub keep_encryption: bool,
}

/// What a value needs besides itself to be written.
struct Context<'a> {
    pdf: &'a Pdf,
    numbers: Option<&'a HashMap<i32, i32>>,
    crypt: Option<(&'a Crypt, i32, u16)>,
}

impl Context<'_> {
    fn write(&self, value: &Value, out: &mut Vec<u8>) {
        // Words and numbers need a space between them, others do not.
        let spaced = |out: &mut Vec<u8>| {
            if out.last().is_some_and(|last| {
                !matches!(last, b'[' | b'<' | b'>' | b'(' | b')' | b']' | b'\n' | b' ')
            }) {
                out.push(b' ');
            }
        };
        match value {
            Value::Null => {
                spaced(out);
                out.extend(b"null");
            }
            Value::Bool(value) => {
                spaced(out);
                let _ = write!(out, "{value}");
            }
            Value::Int(value) => {
                spaced(out);
                let _ = write!(out, "{value}");
            }
            Value::Real(value) => {
                spaced(out);
                // Never with an exponent, which PDF does not have.
                let _ = write!(out, "{value}");
            }
            Value::Ref(number) => {
                spaced(out);
                let (number, generation) = match self.numbers {
                    Some(numbers) => match numbers.get(number) {
                        Some(number) => (*number, 0),
                        None => {
                            out.extend(b"null");
                            return;
                        }
                    },
                    None => (*number, self.pdf.generation(*number)),
                };
                let _ = write!(out, "{number} {generation} R");
            }
            Value::Name(name) => write_name(name, out),
            Value::Text(text) => match self.crypt {
                Some((crypt, number, generation)) => {
                    write_text(&crypt.encrypt_text(number, generation, text), out);
                }
                None => write_text(text, out),
            },
            Value::Array(items) => {
                out.push(b'[');
                for item in items.borrow().iter() {
                    self.write(item, out);
                }
                out.push(b']');
            }
            Value::Dict(dict) => {
                out.extend(b"<<");
                for (key, value) in dict.borrow().iter() {
                    if matches!(value, Value::Null) {
                        continue;
                    }
                    write_name(key, out);
                    self.write(value, out);
                }
                out.extend(b">>");
            }
        }
    }
}

fn write_name(name: &[u8], out: &mut Vec<u8>) {
    out.push(b'/');
    for byte in name {
        if byte.is_ascii_graphic() && !b"()<>[]{}/%#".contains(byte) {
            out.push(*byte);
        } else {
            let _ = write!(out, "#{byte:02x}");
        }
    }
}

fn write_text(text: &[u8], out: &mut Vec<u8>) {
    let plain = text
        .iter()
        .filter(|byte| (32..127).contains(*byte) || matches!(byte, b'\n' | b'\r' | b'\t'))
        .count();
    if plain * 4 < text.len() * 3 {
        out.push(b'<');
        for byte in text {
            let _ = write!(out, "{byte:02x}");
        }
        out.push(b'>');
        return;
    }
    out.push(b'(');
    for byte in text {
        match byte {
            b'(' | b')' | b'\\' => out.extend([b'\\', *byte]),
            b'\r' => out.extend(b"\\r"),
            b'\n' => out.extend(b"\\n"),
            32..127 | b'\t' => out.push(*byte),
            _ => {
                let _ = write!(out, "\\{byte:03o}");
            }
        }
    }
    out.push(b')');
}

impl Object {
    /// The value as PDF syntax.
    pub fn source(&self) -> String {
        let mut out = Vec::new();
        let context = Context {
            pdf: self.pdf(),
            numbers: None,
            crypt: None,
        };
        context.write(&self.value, &mut out);
        String::from_utf8_lossy(&out).into_owned()
    }
}

impl Pdf {
    /// The objects in use, with whatever has not been read yet.
    fn live(&self) -> Vec<i32> {
        let entries = self.0.entries.borrow();
        let slots = self.0.slots.borrow();
        entries
            .iter()
            .filter(|(number, entry)| entry.place != Place::Free || slots.contains_key(number))
            .map(|(number, _)| *number)
            .collect()
    }

    /// The objects the trailer leads to, in the order they are come upon.
    fn used(&self) -> Vec<i32> {
        let mut found = Vec::new();
        let mut seen = BTreeSet::new();
        let mut next: Vec<Value> = ["Info", "Root"]
            .iter()
            .filter_map(|key| self.trailer().get(key))
            .map(|object| object.value)
            .collect();
        while let Some(value) = next.pop() {
            match value {
                Value::Ref(number) => {
                    if seen.insert(number)
                        && let Some(slot) = self.slot(number)
                    {
                        found.push(number);
                        next.push(slot.value.clone());
                    }
                }
                Value::Array(items) => next.extend(items.borrow().iter().rev().cloned()),
                Value::Dict(dict) => {
                    next.extend(dict.borrow().iter().rev().map(|(_, value)| value.clone()));
                }
                _ => {}
            }
        }
        found
    }

    /// Writes one object, a stream compressed if nothing compressed it yet.
    fn write_object(
        &self,
        number: i32,
        numbers: Option<&HashMap<i32, i32>>,
        crypt: Option<&Crypt>,
        out: &mut Vec<u8>,
    ) {
        let object = self.object(number);
        let Some(slot) = self.slot(number) else {
            return;
        };
        let (new, generation) = match numbers.and_then(|numbers| numbers.get(&number)) {
            Some(new) => (*new, 0),
            None => (number, self.generation(number)),
        };
        let context = Context {
            pdf: self,
            numbers,
            crypt: crypt.map(|crypt| (crypt, new, generation)),
        };
        let _ = writeln!(out, "{new} {generation} obj");
        let data = slot
            .data
            .borrow()
            .is_some()
            .then(|| object.raw_stream().unwrap_or_default());
        match data {
            None => context.write(&slot.value, out),
            Some(mut data) => {
                let dict = object.copy();
                if data.len() > SHORT && dict.get("Filter").is_none() {
                    let packed = filter::deflate(&data);
                    if packed.len() < data.len() {
                        dict.delete("DecodeParms");
                        dict.put("Filter", self.name("FlateDecode"));
                        data = packed;
                    }
                }
                if let Some(crypt) = crypt.filter(|crypt| crypt.covers(&dict)) {
                    data = crypt.encrypt_stream(new, generation, &data);
                }
                dict.put("Length", self.int(data.len() as i32));
                context.write(&dict.value, out);
                out.extend(b"\nstream\n");
                out.extend(data);
                out.extend(b"\nendstream");
            }
        }
        out.extend(b"\nendobj\n");
    }

    /// The file as it was, with everything changed after it.
    pub fn append(&self) -> Option<Vec<u8>> {
        let (table, as_stream) = self.0.table.get()?;
        let mut out = self.0.bytes.to_vec();
        if !matches!(out.last(), Some(b'\n' | b'\r')) {
            out.push(b'\n');
        }
        let crypt = self.0.crypt.borrow();
        let mut places: BTreeMap<i32, (u64, u64, u16)> = BTreeMap::new();
        for number in self.0.changed.borrow().iter() {
            if self.slot(*number).is_some() {
                places.insert(*number, (1, out.len() as u64, self.generation(*number)));
                self.write_object(*number, None, crypt.as_ref(), &mut out);
            } else {
                let next = self.generation(*number).saturating_add(1);
                places.insert(*number, (0, 0, next));
            }
        }
        let start = out.len();
        let trailer = self.trailer().copy();
        trailer.put("Prev", self.wrap(Value::Int(table as i64)));
        // An encrypted file's key can come from its id, or from having none.
        if crypt.is_none() || trailer.get("ID").is_some() {
            self.renew_id(&trailer);
        }
        let context = Context {
            pdf: self,
            numbers: None,
            crypt: None,
        };
        if as_stream {
            // Files with an object table in a stream need all of them to be.
            let own = self.0.next.get();
            places.insert(own, (1, start as u64, 0));
            trailer.put("Size", self.int(own + 1));
            trailer.put("Type", self.name("XRef"));
            trailer.put("W", self.parse("[1 8 2]"));
            let mut rows = Vec::new();
            let index = self.array();
            for (first, run) in runs(&places) {
                index.push(self.int(first));
                index.push(self.int(run.len() as i32));
                for (kind, at, generation) in run {
                    rows.push(kind as u8);
                    rows.extend(at.to_be_bytes());
                    rows.extend(generation.to_be_bytes());
                }
            }
            trailer.put("Index", index);
            let rows = filter::deflate(&rows);
            trailer.put("Filter", self.name("FlateDecode"));
            trailer.put("Length", self.int(rows.len() as i32));
            let _ = writeln!(out, "{own} 0 obj");
            context.write(&trailer.value, &mut out);
            out.extend(b"\nstream\n");
            out.extend(rows);
            out.extend(b"\nendstream\nendobj\n");
        } else {
            trailer.put("Size", self.int(self.0.next.get()));
            out.extend(b"xref\n");
            for (first, run) in runs(&places) {
                let _ = writeln!(out, "{first} {}", run.len());
                for (kind, at, generation) in run {
                    let kind = if kind == 1 { 'n' } else { 'f' };
                    let _ = writeln!(out, "{at:010} {generation:05} {kind} ");
                }
            }
            out.extend(b"trailer\n");
            context.write(&trailer.value, &mut out);
            out.push(b'\n');
        }
        let _ = write!(out, "startxref\n{start}\n%%EOF\n");
        Some(out)
    }

    /// The first part of a file's id stays the same for good, the second
    /// changes with each save.
    fn renew_id(&self, trailer: &Object) {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |elapsed| elapsed.as_nanos());
        let new = super::crypt::md5(&[&now.to_le_bytes(), &self.0.bytes.len().to_le_bytes()]);
        let new = self.wrap(Value::Text(new.as_slice().into()));
        let first = trailer
            .get("ID")
            .and_then(|id| id.at(0))
            .filter(Object::is_text)
            .unwrap_or_else(|| new.clone());
        let id = self.array();
        id.push(first);
        id.push(new);
        trailer.put("ID", id);
    }

    /// The whole file anew.
    pub fn write(&self, options: &WriteOptions) -> Vec<u8> {
        let mut objects = if options.drop_unused {
            self.used()
        } else {
            self.live()
        };
        let encryption = self.trailer().get("Encrypt").and_then(|old| old.number());
        // The old tables of objects and the streams that held some, which
        // are now written out by themselves.
        objects.retain(|number| {
            let object = self.object(*number);
            let kind = object
                .is_stream()
                .then(|| object.get("Type").and_then(|kind| kind.name()))
                .flatten();
            !matches!(kind.as_deref(), Some(b"XRef" | b"ObjStm")) && encryption != Some(*number)
        });
        // A damaged file may have numbers so high that the table, which lists
        // every number, would fill the disk.
        let highest = objects.iter().max().copied().unwrap_or(0);
        let renumber = options.renumber || highest as usize > objects.len() * 16 + 1_000_000;
        if !options.renumber {
            objects.sort_unstable();
        }
        let numbers: Option<HashMap<i32, i32>> =
            renumber.then(|| objects.iter().copied().zip(1..).collect());
        let trailer = self.trailer().copy();
        trailer.delete("Prev");
        let old = self.0.crypt.borrow();
        let new = options.password.as_deref().map(Crypt::new);
        let encrypt = trailer.get("Encrypt");
        trailer.delete("Encrypt");
        if new.is_none() && !(options.keep_encryption && old.is_some()) {
            self.renew_id(&trailer);
        }
        let crypt = match &new {
            Some((crypt, _)) => Some(crypt),
            None => old.as_ref().filter(|_| options.keep_encryption),
        };

        let mut out = b"%PDF-".to_vec();
        out.extend(
            match new.is_some() {
                true => "2.0".into(),
                false => self.version(),
            }
            .bytes(),
        );
        out.extend(b"\n%\xc2\xb5\xc2\xb6\n");
        let mut places: BTreeMap<i32, (u64, u64, u16)> = BTreeMap::new();
        for number in &objects {
            let new = numbers.as_ref().map_or(*number, |numbers| numbers[number]);
            let generation = if numbers.is_some() {
                0
            } else {
                self.generation(*number)
            };
            places.insert(new, (1, out.len() as u64, generation));
            self.write_object(*number, numbers.as_ref(), crypt, &mut out);
        }
        let context = Context {
            pdf: self,
            numbers: numbers.as_ref(),
            crypt: None,
        };
        let mut size = places.last_key_value().map_or(1, |(last, _)| last + 1);
        // The dictionary about the encryption, which is not encrypted.
        let encrypt = match &new {
            Some((_, dict)) => Some(self.parse(dict)),
            None => encrypt.filter(|_| crypt.is_some()),
        };
        if let Some(encrypt) = encrypt {
            places.insert(size, (1, out.len() as u64, 0));
            let _ = writeln!(out, "{size} 0 obj");
            context.write(&encrypt.resolved().value, &mut out);
            out.extend(b"\nendobj\n");
            trailer.put("Encrypt", self.wrap(Value::Null));
            size += 1;
        }
        let start = out.len();
        out.extend(b"xref\n");
        // Gaps are free objects, as some readers want one run.
        let _ = writeln!(out, "0 {size}\n0000000000 65535 f ");
        for number in 1..size {
            let _ = match places.get(&number) {
                Some((_, at, generation)) => writeln!(out, "{at:010} {generation:05} n "),
                None => writeln!(out, "0000000000 00000 f "),
            };
        }
        trailer.put("Size", self.int(size));
        let encrypted = trailer.resolved();
        out.extend(b"trailer\n");
        let mark = out.len();
        context.write(&encrypted.value, &mut out);
        if crypt.is_some() {
            // Its number is not one of the file's own.
            let entry = format!("/Encrypt {} 0 R", size - 1);
            out.splice(mark + 2..mark + 2, entry.bytes());
        }
        let _ = write!(out, "\nstartxref\n{start}\n%%EOF\n");
        out
    }
}

type Row = (u64, u64, u16);

/// Rows with numbers one after another, by the first number.
fn runs(places: &BTreeMap<i32, Row>) -> Vec<(i32, Vec<Row>)> {
    let mut runs: Vec<(i32, Vec<Row>)> = Vec::new();
    for (number, place) in places {
        match runs.last_mut() {
            Some((first, run)) if *first + run.len() as i32 == *number => run.push(*place),
            _ => runs.push((*number, vec![*place])),
        }
    }
    runs
}
