//! Text recognition in scanned PDFs: the languages it reads, whose files
//! prev downloads when the user turns it on, and the thread that reads.

mod languages;
pub mod settings;

use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock, PoisonError, RwLock};
use std::time::Duration;

use prev_pdf::recognize::{Recognizer, language_file};
use prev_pdf::worker::Ticket;
use ureq::tls::{RootCerts, TlsConfig};

pub use languages::{LANGUAGES, Language};
pub use prev_pdf::recognize::Languages;

/// Whether prev comes with the languages it offers, and downloads none:
/// the Mac App Store lets an app add nothing to itself.
pub const BUNDLED: bool = cfg!(feature = "app-store");

/// The languages to choose from: all, or where prev comes with them, the
/// interface's.
pub fn offered() -> impl Iterator<Item = &'static Language> {
    LANGUAGES
        .iter()
        .filter(|language| !BUNDLED || INTERFACE.iter().any(|(_, code)| *code == language.code))
}

/// The language every scan is read in beside the interface's.
const ENGLISH: &str = "eng";

/// Tesseract's names for the interface's languages, by tag.
const INTERFACE: &[(&str, &str)] = &[
    ("ar", "ara"),
    ("bn", "ben"),
    ("ca", "cat"),
    ("cs", "ces"),
    ("da", "dan"),
    ("de", "deu"),
    ("el", "ell"),
    ("en", "eng"),
    ("es", "spa"),
    ("fa", "fas"),
    ("fi", "fin"),
    ("fr", "fra"),
    ("he", "heb"),
    ("hi", "hin"),
    ("hu", "hun"),
    ("id", "ind"),
    ("it", "ita"),
    ("ja", "jpn"),
    ("ko", "kor"),
    ("ms", "msa"),
    ("nb", "nor"),
    ("nl", "nld"),
    ("pl", "pol"),
    ("pt", "por"),
    ("ro", "ron"),
    ("ru", "rus"),
    ("sv", "swe"),
    ("sw", "swa"),
    ("ta", "tam"),
    ("th", "tha"),
    ("tr", "tur"),
    ("uk", "ukr"),
    ("ur", "urd"),
    ("vi", "vie"),
    ("zh-CN", "chi_sim"),
    ("zh-TW", "chi_tra"),
];

/// Why a language could not be downloaded.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DownloadError {
    /// What the network answered.
    Network(String),
    /// The file is not the one prev knows.
    Mismatch,
    /// It could not be saved, as the system says.
    Save(String),
    Cancelled,
}

impl std::fmt::Display for DownloadError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Network(error) => write!(formatter, "cannot download: {error}"),
            Self::Mismatch => formatter.write_str("the file is not the one expected"),
            Self::Save(error) => write!(formatter, "cannot save: {error}"),
            Self::Cancelled => formatter.write_str("cancelled"),
        }
    }
}

impl std::error::Error for DownloadError {}

pub fn language(code: &str) -> Option<&'static Language> {
    LANGUAGES.iter().find(|language| language.code == code)
}

/// The languages to start with for an interface in the language tagged
/// `tag`: its own, then English.
pub fn first_languages(tag: &str) -> Vec<&'static Language> {
    let short = tag.split('-').next().unwrap_or(tag);
    let own = INTERFACE
        .iter()
        .find(|(known, _)| *known == tag || *known == short)
        .map(|(_, code)| *code);
    let mut codes: Vec<&str> = own.into_iter().collect();
    if own != Some(ENGLISH) {
        codes.push(ENGLISH);
    }
    codes.into_iter().filter_map(language).collect()
}

/// Where the languages' files are kept: on this computer, as they can be
/// downloaded again, or in the app that comes with them.
pub fn folder() -> Option<PathBuf> {
    if BUNDLED {
        // prev.app/Contents/MacOS/prev, beside Contents/Resources.
        let program = std::env::current_exe().ok()?.canonicalize().ok()?;
        return Some(program.parent()?.parent()?.join("Resources/tessdata"));
    }
    Some(prev_store::APP.state_dir()?.join("tessdata"))
}

/// Whether `language` was downloaded to `folder`. Its checksum was right
/// when it was put there.
pub fn is_downloaded(folder: &Path, language: &Language) -> bool {
    std::fs::metadata(language_file(folder, language.code))
        .is_ok_and(|file| file.is_file() && file.len() == language.size)
}

/// Deletes `language`'s file, if it is there.
pub fn delete(folder: &Path, language: &Language) {
    if BUNDLED {
        return;
    }
    let file = language_file(folder, language.code);
    if file.exists()
        && let Err(error) = std::fs::remove_file(&file)
    {
        eprintln!("prev: cannot delete {}: {error}", file.display());
    }
}

/// Deletes every file in `folder` but those of the languages in `keep`,
/// and the folder when that is none.
pub fn tidy(folder: &Path, keep: &[&Language]) {
    if BUNDLED {
        return;
    }
    let kept: Vec<PathBuf> = keep
        .iter()
        .map(|language| language_file(folder, language.code))
        .collect();
    for file in std::fs::read_dir(folder).into_iter().flatten().flatten() {
        if !kept.contains(&file.path())
            && let Err(error) = std::fs::remove_file(file.path())
        {
            eprintln!("prev: cannot delete {}: {error}", file.path().display());
        }
    }
    if keep.is_empty() {
        // Not there, or another prev still saves to it.
        let _ = std::fs::remove_dir(folder);
    }
}

/// Downloads `language` to `folder`, telling `progress` the bytes so far.
/// The file is there only once it is whole and its checksum is right.
pub fn download(
    language: &Language,
    folder: &Path,
    ticket: &Ticket,
    progress: impl FnMut(u64),
) -> Result<(), DownloadError> {
    let url = format!(
        "https://raw.githubusercontent.com/tesseract-ocr/tessdata_fast/{}/{}.traineddata",
        languages::COMMIT,
        language.code
    );
    download_from(&url, language, folder, ticket, progress)
}

fn download_from(
    url: &str,
    language: &Language,
    folder: &Path,
    ticket: &Ticket,
    mut progress: impl FnMut(u64),
) -> Result<(), DownloadError> {
    let network = |error: String| DownloadError::Network(error);
    let save = |error: std::io::Error| DownloadError::Save(error.to_string());
    std::fs::create_dir_all(folder).map_err(save)?;
    // Deleted on the way out unless it is kept.
    let mut file = tempfile::Builder::new()
        .prefix(".download-")
        .tempfile_in(folder)
        .map_err(save)?;
    let mut response = agent()
        .get(url)
        .call()
        .map_err(|error| network(error.to_string()))?;
    // One byte more than expected tells a longer file.
    let mut reader = response.body_mut().as_reader().take(language.size + 1);
    let mut digest = ring::digest::Context::new(&ring::digest::SHA256);
    let mut buffer = vec![0; 64 * 1024];
    let mut received = 0;
    loop {
        if ticket.is_cancelled() {
            return Err(DownloadError::Cancelled);
        }
        let count = reader
            .read(&mut buffer)
            .map_err(|error| network(error.to_string()))?;
        if count == 0 {
            break;
        }
        file.write_all(&buffer[..count]).map_err(save)?;
        digest.update(&buffer[..count]);
        received += count as u64;
        progress(received);
    }
    let sum: String = digest
        .finish()
        .as_ref()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    if received != language.size || sum != language.sha256 {
        return Err(DownloadError::Mismatch);
    }
    file.as_file().sync_all().map_err(save)?;
    if ticket.is_cancelled() {
        return Err(DownloadError::Cancelled);
    }
    file.persist(language_file(folder, language.code))
        .map_err(|error| save(error.error))?;
    Ok(())
}

/// Downloads with the system's certificates, as updates do.
fn agent() -> ureq::Agent {
    ureq::Agent::new_with_config(
        ureq::Agent::config_builder()
            .timeout_connect(Some(Duration::from_secs(15)))
            .timeout_recv_response(Some(Duration::from_secs(30)))
            .timeout_recv_body(Some(Duration::from_secs(15 * 60)))
            .tls_config(
                TlsConfig::builder()
                    .root_certs(roots())
                    .unversioned_rustls_crypto_provider(Arc::new(
                        rustls::crypto::aws_lc_rs::default_provider(),
                    ))
                    .build(),
            )
            .build(),
    )
}

#[cfg(not(target_os = "android"))]
fn roots() -> RootCerts {
    RootCerts::PlatformVerifier
}

/// Android's own verifier needs a Java library, so these are Mozilla's.
#[cfg(target_os = "android")]
fn roots() -> RootCerts {
    let roots = webpki_root_certs::TLS_SERVER_ROOT_CERTS.iter();
    roots
        .map(|root| ureq::tls::Certificate::from_der(root))
        .collect::<Vec<_>>()
        .into()
}

/// What scans are read in; none while recognition is off.
static IN_USE: RwLock<Option<Languages>> = RwLock::new(None);

/// Sets what scans are read in. Open documents take it up when told.
pub fn set_languages(languages: Option<Languages>) {
    *IN_USE.write().unwrap_or_else(PoisonError::into_inner) = languages;
}

pub fn languages() -> Option<Languages> {
    IN_USE
        .read()
        .unwrap_or_else(PoisonError::into_inner)
        .clone()
}

/// The thread that reads the pages of every document.
pub(crate) fn recognizer() -> &'static Recognizer {
    static RECOGNIZER: OnceLock<Recognizer> = OnceLock::new();
    RECOGNIZER.get_or_init(Recognizer::new)
}

#[cfg(test)]
mod tests {
    use std::io::{BufRead, BufReader};
    use std::net::TcpListener;

    use super::*;

    const HELLO: Language = Language {
        code: "hello",
        name: "Hello",
        size: 5,
        sha256: "2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824",
    };

    /// Answers one request on this computer with `body`.
    fn serve(status: &'static str, body: &'static str) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut request = BufReader::new(stream.try_clone().unwrap());
            let mut line = String::new();
            while request.read_line(&mut line).unwrap() > 2 {
                line.clear();
            }
            let length = body.len();
            write!(
                stream,
                "HTTP/1.1 {status}\r\nContent-Length: {length}\r\nConnection: close\r\n\r\n{body}"
            )
            .unwrap();
        });
        format!("http://{address}/hello.traineddata")
    }

    fn files(folder: &Path) -> Vec<String> {
        std::fs::read_dir(folder)
            .into_iter()
            .flatten()
            .map(|file| file.unwrap().file_name().into_string().unwrap())
            .collect()
    }

    #[test]
    fn a_download_is_kept_when_its_checksum_is_right() {
        let dir = tempfile::tempdir().unwrap();
        let folder = dir.path().join("tessdata");
        let url = serve("200 OK", "hello");
        let mut last = 0;
        download_from(&url, &HELLO, &folder, &Ticket::new(), |bytes| last = bytes).unwrap();
        assert_eq!(last, 5);
        assert!(is_downloaded(&folder, &HELLO));
        assert_eq!(files(&folder), ["hello.traineddata"]);
        tidy(&folder, &[&HELLO]);
        assert!(is_downloaded(&folder, &HELLO));
        tidy(&folder, &[]);
        assert!(!folder.exists());
    }

    #[test]
    fn other_files_are_refused() {
        let dir = tempfile::tempdir().unwrap();
        let get = |status, body| {
            let url = serve(status, body);
            download_from(&url, &HELLO, dir.path(), &Ticket::new(), |_| {})
        };
        assert_eq!(get("200 OK", "jello"), Err(DownloadError::Mismatch));
        assert_eq!(get("200 OK", "hell"), Err(DownloadError::Mismatch));
        assert_eq!(get("200 OK", "hello, world"), Err(DownloadError::Mismatch));
        assert!(matches!(
            get("404 Not Found", "hello"),
            Err(DownloadError::Network(_))
        ));
        assert!(files(dir.path()).is_empty());
    }

    #[test]
    fn a_cancelled_download_leaves_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let ticket = Ticket::new();
        ticket.cancel();
        let url = serve("200 OK", "hello");
        assert_eq!(
            download_from(&url, &HELLO, dir.path(), &ticket, |_| {}),
            Err(DownloadError::Cancelled)
        );
        assert!(files(dir.path()).is_empty());
    }

    #[test]
    fn every_interface_language_can_be_read() {
        for (tag, _) in crate::i18n::languages() {
            let codes: Vec<&str> = first_languages(tag).iter().map(|own| own.code).collect();
            let english = tag.starts_with("en");
            assert_eq!(codes.len(), if english { 1 } else { 2 }, "{tag}: {codes:?}");
            assert_eq!(codes.last(), Some(&"eng"), "{tag}");
        }
        assert_eq!(first_languages("pt-BR")[0].code, "por");
        assert_eq!(first_languages("zh-TW")[0].code, "chi_tra");
    }

    #[test]
    fn languages_are_listed_once_with_a_checksum() {
        let mut codes: Vec<&str> = LANGUAGES.iter().map(|language| language.code).collect();
        codes.sort_unstable();
        codes.dedup();
        assert_eq!(codes.len(), LANGUAGES.len());
        for language in LANGUAGES {
            assert_eq!(language.sha256.len(), 64, "{}", language.code);
            assert!(language.size > 100_000, "{}", language.code);
        }
    }
}
