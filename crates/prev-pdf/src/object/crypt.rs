//! The standard password encryption of PDF files.

use aes::cipher::{
    BlockModeDecrypt, BlockModeEncrypt, KeyIvInit,
    block_padding::{NoPadding, Pkcs7},
};
use sha2::Digest;
use unicode_normalization::UnicodeNormalization;

use super::Object;

/// Fills a password up to 32 bytes.
const PADDING: [u8; 32] = [
    0x28, 0xBF, 0x4E, 0x5E, 0x4E, 0x75, 0x8A, 0x41, 0x64, 0x00, 0x4E, 0x56, 0xFF, 0xFA, 0x01, 0x08,
    0x2E, 0x2E, 0x00, 0xB6, 0xD0, 0x68, 0x3E, 0x80, 0x2F, 0x0C, 0xA9, 0xFE, 0x64, 0x53, 0x69, 0x7A,
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Method {
    None,
    Rc4,
    Aes128,
    Aes256,
}

/// How a file is encrypted, and the key once a password has opened it.
pub(super) struct Crypt {
    version: i32,
    revision: i32,
    /// Key length in bytes.
    length: usize,
    owner: Vec<u8>,
    user: Vec<u8>,
    owner_key: Vec<u8>,
    user_key: Vec<u8>,
    permissions: i32,
    id: Vec<u8>,
    metadata: bool,
    streams: Method,
    strings: Method,
    key: Option<Vec<u8>>,
}

pub(super) fn md5(parts: &[&[u8]]) -> [u8; 16] {
    let mut hash = md5::Md5::new();
    for part in parts {
        hash.update(part);
    }
    hash.finalize().into()
}

fn sha256(parts: &[&[u8]]) -> Vec<u8> {
    let mut hash = sha2::Sha256::new();
    for part in parts {
        hash.update(part);
    }
    hash.finalize().to_vec()
}

fn rc4(key: &[u8], data: &[u8]) -> Vec<u8> {
    if key.is_empty() {
        return data.to_vec();
    }
    let mut state: [u8; 256] = std::array::from_fn(|index| index as u8);
    let mut other = 0_u8;
    for index in 0..256 {
        other = other
            .wrapping_add(state[index])
            .wrapping_add(key[index % key.len()]);
        state.swap(index, usize::from(other));
    }
    let (mut one, mut two) = (0_u8, 0_u8);
    data.iter()
        .map(|byte| {
            one = one.wrapping_add(1);
            two = two.wrapping_add(state[usize::from(one)]);
            state.swap(usize::from(one), usize::from(two));
            let place = state[usize::from(one)].wrapping_add(state[usize::from(two)]);
            byte ^ state[usize::from(place)]
        })
        .collect()
}

fn random<const N: usize>() -> [u8; N] {
    let mut bytes = [0; N];
    getrandom::fill(&mut bytes).expect("the system has no random numbers");
    bytes
}

/// AES in CBC mode, with the initialization vector ahead of the data.
fn aes_open(key: &[u8], data: &[u8]) -> Vec<u8> {
    let Some((iv, data)) = data.split_at_checked(16) else {
        return Vec::new();
    };
    // Whatever does not fill a block is not data.
    let data = &data[..data.len() / 16 * 16];
    let opened = match key.len() {
        16 => cbc::Decryptor::<aes::Aes128>::new_from_slices(key, iv)
            .map(|cipher| cipher.decrypt_padded_vec::<NoPadding>(data)),
        _ => cbc::Decryptor::<aes::Aes256>::new_from_slices(key, iv)
            .map(|cipher| cipher.decrypt_padded_vec::<NoPadding>(data)),
    };
    let mut opened = opened.ok().and_then(|data| data.ok()).unwrap_or_default();
    if let Some(padding @ 1..=16) = opened.last().copied() {
        opened.truncate(opened.len() - usize::from(padding));
    }
    opened
}

fn aes_seal(key: &[u8], data: &[u8]) -> Vec<u8> {
    let iv: [u8; 16] = random();
    let sealed = match key.len() {
        16 => cbc::Encryptor::<aes::Aes128>::new_from_slices(key, &iv)
            .map(|cipher| cipher.encrypt_padded_vec::<Pkcs7>(data)),
        _ => cbc::Encryptor::<aes::Aes256>::new_from_slices(key, &iv)
            .map(|cipher| cipher.encrypt_padded_vec::<Pkcs7>(data)),
    };
    let mut out = iv.to_vec();
    out.extend(sealed.unwrap_or_default());
    out
}

/// AES without padding or initialization vector, for the key itself.
fn aes_key(key: &[u8], data: &[u8], open: bool) -> Vec<u8> {
    let iv = [0; 16];
    if open {
        cbc::Decryptor::<aes::Aes256>::new_from_slices(key, &iv)
            .ok()
            .and_then(|cipher| cipher.decrypt_padded_vec::<NoPadding>(data).ok())
    } else {
        cbc::Encryptor::<aes::Aes256>::new_from_slices(key, &iv)
            .ok()
            .map(|cipher| cipher.encrypt_padded_vec::<NoPadding>(data))
    }
    .unwrap_or_default()
}

/// Algorithm 2.B of ISO 32000-2.
fn hardened(password: &[u8], salt: &[u8], user: &[u8], revision: i32) -> Vec<u8> {
    let mut key = sha256(&[password, salt, user]);
    if revision < 6 {
        return key;
    }
    let mut round = 0;
    loop {
        let once: Vec<u8> = [password, &key, user].concat();
        let data = once.repeat(64);
        let sealed = cbc::Encryptor::<aes::Aes128>::new_from_slices(&key[..16], &key[16..32])
            .map(|cipher| cipher.encrypt_padded_vec::<NoPadding>(&data))
            .unwrap_or_default();
        let kind: u32 = sealed.iter().take(16).map(|byte| u32::from(*byte)).sum();
        key = match kind % 3 {
            0 => sha2::Sha256::digest(&sealed).to_vec(),
            1 => sha2::Sha384::digest(&sealed).to_vec(),
            _ => sha2::Sha512::digest(&sealed).to_vec(),
        };
        round += 1;
        if round >= 64 && u32::from(*sealed.last().unwrap_or(&0)) <= round - 32 {
            break;
        }
    }
    key.truncate(32);
    key
}

/// A password's bytes for the 256-bit methods.
fn prepared(password: &str) -> Vec<u8> {
    let text: String = password.nfkc().collect();
    let mut bytes = text.into_bytes();
    bytes.truncate(127);
    bytes
}

impl Crypt {
    /// `None` for what is not the standard password encryption.
    pub fn of(dict: &Object, id: &[u8]) -> Option<Self> {
        if dict.get("Filter")?.name()? != b"Standard" {
            return None;
        }
        let int = |key: &str| dict.get(key).and_then(|value| value.int());
        let bytes = |key: &str| {
            dict.get(key)
                .and_then(|value| value.bytes())
                .unwrap_or_default()
        };
        let version = int("V").unwrap_or(0);
        let revision = int("R").unwrap_or(2);
        let mut length = int("Length").unwrap_or(40);
        // Some files have it in bytes.
        if length < 40 {
            length *= 8;
        }
        let method = |key: &str| {
            let Some(name) = dict.get(key).and_then(|name| name.name()) else {
                return Method::None;
            };
            if name == b"Identity" {
                return Method::None;
            }
            let method = dict
                .get("CF")
                .and_then(|filters| filters.get(&name)?.get("CFM")?.name());
            match method.as_deref() {
                Some(b"V2") => Method::Rc4,
                Some(b"AESV2") => Method::Aes128,
                Some(b"AESV3") => Method::Aes256,
                _ => Method::None,
            }
        };
        let (streams, strings) = match version {
            1..=3 => (Method::Rc4, Method::Rc4),
            4 | 5 => (method("StmF"), method("StrF")),
            _ => return None,
        };
        let length = match version {
            1 => 5,
            4 if streams != Method::Rc4 => 16,
            5 => 32,
            _ => (length as usize / 8).clamp(5, 16),
        };
        Some(Self {
            version,
            revision,
            length,
            owner: bytes("O"),
            user: bytes("U"),
            owner_key: bytes("OE"),
            user_key: bytes("UE"),
            // Written unsigned by some.
            permissions: dict
                .get("P")
                .and_then(|value| value.real())
                .map_or(0, |value| value as i64 as i32),
            id: id.to_vec(),
            metadata: dict.get("EncryptMetadata").and_then(|value| value.bool()) != Some(false),
            streams,
            strings,
            key: None,
        })
    }

    pub fn is_open(&self) -> bool {
        self.key.is_some()
    }

    /// Such as "Standard V5 R6 256-bit AES".
    pub fn description(&self) -> String {
        let method = match self.streams {
            Method::None => "None",
            Method::Rc4 => "RC4",
            Method::Aes128 | Method::Aes256 => "AES",
        };
        format!(
            "Standard V{} R{} {}-bit {method}",
            self.version,
            self.revision,
            self.length * 8
        )
    }

    pub fn open(&mut self, password: &str) -> bool {
        self.key = if self.version == 5 {
            self.open_256(&prepared(password))
        } else {
            // Close enough to the encoding of old passwords.
            let bytes: Vec<u8> = password
                .chars()
                .map(|character| u8::try_from(u32::from(character)).unwrap_or(b'?'))
                .collect();
            self.open_old(&bytes)
                .or_else(|| self.open_old(password.as_bytes()))
        };
        self.is_open()
    }

    fn open_256(&self, password: &[u8]) -> Option<Vec<u8>> {
        let (user, owner) = (self.user.get(..48)?, self.owner.get(..48)?);
        let opened = if hardened(password, &user[32..40], b"", self.revision) == user[..32] {
            let key = hardened(password, &user[40..48], b"", self.revision);
            aes_key(&key, self.user_key.get(..32)?, true)
        } else if hardened(password, &owner[32..40], user, self.revision) == owner[..32] {
            let key = hardened(password, &owner[40..48], user, self.revision);
            aes_key(&key, self.owner_key.get(..32)?, true)
        } else {
            return None;
        };
        (opened.len() == 32).then_some(opened)
    }

    fn open_old(&self, password: &[u8]) -> Option<Vec<u8>> {
        if let Some(key) = self.user_password_key(password) {
            return Some(key);
        }
        // As the owner's password, which holds the user's.
        let mut key = md5(&[&padded(password)]).to_vec();
        if self.revision >= 3 {
            for _ in 0..50 {
                key = md5(&[&key]).to_vec();
            }
        }
        key.truncate(self.length);
        let mut user = self.owner.get(..32)?.to_vec();
        let rounds = if self.revision >= 3 { 20 } else { 1 };
        for round in (0..rounds).rev() {
            let key: Vec<u8> = key.iter().map(|byte| byte ^ round).collect();
            user = rc4(&key, &user);
        }
        self.user_password_key(&user)
    }

    fn user_password_key(&self, password: &[u8]) -> Option<Vec<u8>> {
        let permissions = self.permissions.to_le_bytes();
        let unread: &[u8] = if self.revision >= 4 && !self.metadata {
            &[0xff; 4]
        } else {
            &[]
        };
        let mut key = md5(&[
            &padded(password),
            self.owner.get(..32)?,
            &permissions,
            &self.id,
            unread,
        ])
        .to_vec();
        if self.revision >= 3 {
            for _ in 0..50 {
                key = md5(&[&key[..self.length]]).to_vec();
            }
        }
        key.truncate(self.length);
        let fits = if self.revision >= 3 {
            let mut check = md5(&[&PADDING, &self.id]).to_vec();
            for round in 0..20_u8 {
                let key: Vec<u8> = key.iter().map(|byte| byte ^ round).collect();
                check = rc4(&key, &check);
            }
            self.user.get(..16)? == check
        } else {
            self.user.get(..32)? == rc4(&key, &PADDING)
        };
        fits.then_some(key)
    }

    /// The key for one object.
    fn object_key(&self, method: Method, object: i32, generation: u16) -> Vec<u8> {
        let key = self.key.as_deref().unwrap_or_default();
        if method == Method::Aes256 {
            return key.to_vec();
        }
        let salt: &[u8] = if method == Method::Aes128 {
            b"sAlT"
        } else {
            b""
        };
        let own = md5(&[
            key,
            &object.to_le_bytes()[..3],
            &generation.to_le_bytes(),
            salt,
        ]);
        own[..(key.len() + 5).min(16)].to_vec()
    }

    fn decrypt(&self, method: Method, object: i32, generation: u16, data: Vec<u8>) -> Vec<u8> {
        match method {
            Method::None => data,
            Method::Rc4 => rc4(&self.object_key(method, object, generation), &data),
            Method::Aes128 | Method::Aes256 => {
                aes_open(&self.object_key(method, object, generation), &data)
            }
        }
    }

    fn encrypt(&self, method: Method, object: i32, generation: u16, data: &[u8]) -> Vec<u8> {
        match method {
            Method::None => data.to_vec(),
            Method::Rc4 => rc4(&self.object_key(method, object, generation), data),
            Method::Aes128 | Method::Aes256 => {
                aes_seal(&self.object_key(method, object, generation), data)
            }
        }
    }

    pub fn decrypt_text(&self, object: i32, generation: u16, data: Vec<u8>) -> Vec<u8> {
        self.decrypt(self.strings, object, generation, data)
    }

    pub fn encrypt_text(&self, object: i32, generation: u16, data: &[u8]) -> Vec<u8> {
        self.encrypt(self.strings, object, generation, data)
    }

    /// Whether a stream with this dictionary is encrypted at all.
    pub fn covers(&self, dict: &Object) -> bool {
        let kind = dict.get("Type").and_then(|kind| kind.name());
        let own = super::filter::filters(dict)
            .first()
            .is_some_and(|(name, _)| name == b"Crypt");
        !own && kind.as_deref() != Some(b"XRef")
            && (self.metadata || kind.as_deref() != Some(b"Metadata"))
    }

    pub fn decrypt_stream(&self, object: i32, generation: u16, data: Vec<u8>) -> Vec<u8> {
        self.decrypt(self.streams, object, generation, data)
    }

    pub fn encrypt_stream(&self, object: i32, generation: u16, data: &[u8]) -> Vec<u8> {
        self.encrypt(self.streams, object, generation, data)
    }

    /// AES-256 encryption with a new key, opened by `password`, and the
    /// dictionary that says so, as PDF syntax.
    pub fn new(password: &str) -> (Self, String) {
        let password = prepared(password);
        let key: [u8; 32] = random();
        let part = |user: &[u8]| {
            let salts: [u8; 16] = random();
            let mut check = hardened(&password, &salts[..8], user, 6);
            check.extend(salts);
            let sealing = hardened(&password, &salts[8..], user, 6);
            (check, aes_key(&sealing, &key, false))
        };
        let (user, user_key) = part(b"");
        let (owner, owner_key) = part(&user);
        // Everything is allowed.
        let permissions = -4_i32;
        let mut plain = permissions.to_le_bytes().to_vec();
        plain.extend([0xff, 0xff, 0xff, 0xff, b'T', b'a', b'd', b'b']);
        plain.extend(random::<4>());
        // One block alone is the same in every mode.
        let sealed = aes_key(&key, &plain, false);
        let hex =
            |bytes: &[u8]| -> String { bytes.iter().map(|byte| format!("{byte:02x}")).collect() };
        let dict = format!(
            "<</Filter/Standard/V 5/R 6/Length 256/P {permissions}/EncryptMetadata true\
/CF<</StdCF<</AuthEvent/DocOpen/CFM/AESV3/Length 32>>>>/StmF/StdCF/StrF/StdCF\
/O<{}>/U<{}>/OE<{}>/UE<{}>/Perms<{}>>>",
            hex(&owner),
            hex(&user),
            hex(&owner_key),
            hex(&user_key),
            hex(&sealed)
        );
        let crypt = Self {
            version: 5,
            revision: 6,
            length: 32,
            owner,
            user,
            owner_key,
            user_key,
            permissions,
            id: Vec::new(),
            metadata: true,
            streams: Method::Aes256,
            strings: Method::Aes256,
            key: Some(key.to_vec()),
        };
        (crypt, dict)
    }
}

fn padded(password: &[u8]) -> [u8; 32] {
    let mut all = [0; 32];
    let length = password.len().min(32);
    all[..length].copy_from_slice(&password[..length]);
    all[length..].copy_from_slice(&PADDING[..32 - length]);
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ciphers_match_known_answers() {
        assert_eq!(
            rc4(b"Key", b"Plaintext"),
            [0xBB, 0xF3, 0x16, 0xE8, 0xD9, 0x40, 0xAF, 0x0A, 0xD3]
        );
        let sealed = aes_seal(&[7; 32], b"some text");
        assert_eq!(aes_open(&[7; 32], &sealed), b"some text");
        let sealed = aes_seal(&[7; 16], b"");
        assert_eq!(aes_open(&[7; 16], &sealed), b"");
    }

    #[test]
    fn a_new_password_opens_and_others_do_not() {
        let (mut crypt, _) = Crypt::new("geheim");
        let key = crypt.key.take();
        assert!(!crypt.open("wrong"));
        assert!(crypt.open("geheim"));
        assert_eq!(crypt.key, key);
    }
}
