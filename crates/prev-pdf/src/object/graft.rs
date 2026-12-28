//! Copies objects from one file into another.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;

use super::{Data, Object, Pdf, Value};

/// Copies made in one file from another, so that what is used twice is
/// copied once.
pub(crate) struct Graft {
    into: Pdf,
    copies: HashMap<i32, i32>,
}

impl Graft {
    pub fn new(into: &Pdf) -> Self {
        Self {
            into: into.clone(),
            copies: HashMap::new(),
        }
    }

    /// A copy of `value` with everything it refers to.
    pub fn copy(&mut self, value: &Object) -> Object {
        if value.pdf().is(&self.into) {
            return value.clone();
        }
        let from = value.pdf().clone();
        let mut waiting = Vec::new();
        let copy = self.value(&value.value, &mut waiting);
        while let Some((old, new)) = waiting.pop() {
            let Some(slot) = from.slot(old) else {
                continue;
            };
            let value = self.value(&slot.value, &mut waiting);
            let data = slot.data.borrow().clone().map(|data| match data {
                Data::Part(bytes, range, false) => Data::Part(Arc::clone(&bytes), range, false),
                Data::Own(data) => Data::Own(data),
                Data::Part(_, _, true) => {
                    let data = from.object(old).raw_stream().unwrap_or_default();
                    Data::Own(Rc::new(data))
                }
            });
            self.into.put_slot(new, value, data);
        }
        self.into.wrap(copy)
    }

    fn value(&mut self, value: &Value, waiting: &mut Vec<(i32, i32)>) -> Value {
        match value {
            Value::Ref(number) => {
                let new = *self.copies.entry(*number).or_insert_with(|| {
                    let new = self.into.reserve();
                    waiting.push((*number, new));
                    new
                });
                Value::Ref(new)
            }
            Value::Array(items) => {
                let items = items
                    .borrow()
                    .iter()
                    .map(|item| self.value(item, waiting))
                    .collect();
                Value::Array(Rc::new(RefCell::new(items)))
            }
            Value::Dict(dict) => {
                let dict = dict
                    .borrow()
                    .iter()
                    .map(|(key, value)| (Rc::clone(key), self.value(value, waiting)))
                    .collect();
                Value::Dict(Rc::new(RefCell::new(dict)))
            }
            plain => plain.clone(),
        }
    }
}
