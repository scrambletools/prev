//! Skips the values of header fields that zbus doesn't know, without reading more of them than
//! their padding and what tells where they end.

use zvariant::{Endian, Error, Result, Signature, serialized::Format};

/// How many containers a value can be in, at most, which also keeps the recursion bounded.
const MAX_DEPTH: u8 = 64;

/// A position in the bytes of a message, which starts at the first of them.
pub(super) struct Skipper<'b> {
    bytes: &'b [u8],
    pos: usize,
    endian: Endian,
}

impl<'b> Skipper<'b> {
    pub fn new(bytes: &'b [u8], pos: usize, endian: Endian) -> Self {
        Self { bytes, pos, endian }
    }

    pub fn pos(&self) -> usize {
        self.pos
    }

    /// The next `len` bytes.
    pub fn take(&mut self, len: usize) -> Result<&'b [u8]> {
        let end = self.pos.checked_add(len).ok_or(Error::OutOfBounds)?;
        let bytes = self.bytes.get(self.pos..end).ok_or(Error::OutOfBounds)?;
        self.pos = end;

        Ok(bytes)
    }

    /// The padding up to the next multiple of `alignment`, all of whose bytes must be 0.
    pub fn padding(&mut self, alignment: usize) -> Result<()> {
        let len = self.pos.next_multiple_of(alignment) - self.pos;
        match self.take(len)?.iter().find(|byte| **byte != 0) {
            Some(byte) => Err(Error::PaddingNot0(*byte)),
            None => Ok(()),
        }
    }

    pub fn u32(&mut self) -> Result<u32> {
        Ok(self.endian.read_u32(self.take(4)?))
    }

    /// Skip a variant in `depth` containers: the signature of its value, then the value.
    pub fn variant(&mut self, depth: u8) -> Result<()> {
        let len = self.take(1)?[0];
        let signature = Signature::from_bytes(self.take(len.into())?)?;
        self.take(1)?;
        if len == 0 {
            return Err(Error::Message("a variant of no type".to_string()));
        }

        self.value(&signature, depth + 1)
    }

    /// Skip a value of the type of `signature`, in `depth` containers.
    fn value(&mut self, signature: &Signature, depth: u8) -> Result<()> {
        if depth > MAX_DEPTH {
            return Err(Error::MaxDepthExceeded(
                zvariant::MaxDepthExceeded::Container,
            ));
        }
        let alignment = signature.alignment(Format::DBus);
        self.padding(alignment)?;

        match signature {
            // The length of a string, or of a signature, doesn't count the 0 that ends it.
            Signature::Str | Signature::ObjectPath => {
                let len = self.u32()? as usize;
                self.take(len)?;
                self.take(1)?;
            }
            Signature::Signature => {
                let len = self.take(1)?[0];
                self.take(len.into())?;
                self.take(1)?;
            }
            Signature::Variant => self.variant(depth)?,
            // The length of an array doesn't count the padding before its first element.
            Signature::Array(element) => {
                let len = self.u32()? as usize;
                self.padding(element.alignment(Format::DBus))?;
                self.take(len)?;
            }
            Signature::Dict { .. } => {
                let len = self.u32()? as usize;
                self.padding(8)?;
                self.take(len)?;
            }
            Signature::Structure(fields) => {
                for field in fields.iter() {
                    self.value(field, depth + 1)?;
                }
            }
            // The values of any other type are of a fixed size, which is their alignment.
            _ => {
                self.take(alignment)?;
            }
        }

        Ok(())
    }
}
