//! Builds Tesseract and the part of Leptonica it uses, without either's
//! image file formats, viewer or older recognizer.

use std::env;
use std::path::{Path, PathBuf};

fn sources(folder: &Path, extension: &str) -> Vec<PathBuf> {
    let mut files: Vec<PathBuf> = std::fs::read_dir(folder)
        .unwrap_or_else(|error| panic!("{}: {error}", folder.display()))
        .map(|entry| entry.expect("a folder entry").path())
        .filter(|path| path.extension().is_some_and(|found| found == extension))
        .collect();
    files.sort();
    files
}

/// Settings of every file. The code is not prev's, so warnings about it help
/// no one, and it is slow enough unoptimized to be of no use.
fn build(own: &Path) -> cc::Build {
    let mut build = cc::Build::new();
    build.include(own);
    build.warnings(false).extra_warnings(false).opt_level(2);
    build.define("NDEBUG", None);
    let set = |name: &str| env::var(name).unwrap_or_default();
    if set("CARGO_CFG_TARGET_OS") == "windows" {
        for name in [
            "_CRT_SECURE_NO_WARNINGS",
            "_CRT_NONSTDC_NO_DEPRECATE",
            "_USE_MATH_DEFINES",
            "NOMINMAX",
            "WIN32_LEAN_AND_MEAN",
        ] {
            build.define(name, None);
        }
    }
    build
}

fn leptonica(folder: &Path, own: &Path) {
    let mut build = build(own);
    for format in [
        "HAVE_LIBJPEG",
        "HAVE_LIBTIFF",
        "HAVE_LIBPNG",
        "HAVE_LIBZ",
        "HAVE_LIBGIF",
        "HAVE_LIBUNGIF",
        "HAVE_LIBWEBP",
        "HAVE_LIBWEBP_ANIM",
        "HAVE_LIBJP2K",
    ] {
        build.define(format, "0");
    }
    build
        .define("NO_CONSOLE_IO", None)
        .files(sources(&folder.join("src"), "c"))
        .compile("leptonica");
}

fn tesseract(folder: &Path, leptonica: &Path, own: &Path) {
    let source = folder.join("src");
    let mut base = build(own);
    base.cpp(true)
        .std("c++17")
        .define("DISABLED_LEGACY_ENGINE", None)
        .define("GRAPHICS_DISABLED", None)
        .define("FAST_FLOAT", None)
        .include(folder.join("include"))
        .include(leptonica);
    for part in [
        "api", "arch", "ccmain", "ccstruct", "ccutil", "classify", "cutil", "dict", "lstm",
        "textord", "viewer", "wordrec",
    ] {
        base.include(source.join(part));
    }
    let compiler = base.get_compiler();
    let is_msvc = compiler.is_like_msvc();
    // Tesseract's NEON code is not for MSVC, which builds the slow code
    // instead. Clang's cl can build it.
    let has_neon = !is_msvc || compiler.is_like_clang_cl();
    if is_msvc {
        base.flag("/utf-8").flag("/EHsc");
    }

    // The files for instructions only some processors have, which
    // Tesseract looks for when it runs.
    let arch = env::var("CARGO_CFG_TARGET_ARCH").unwrap_or_default();
    type Fast = (
        &'static [&'static str],
        &'static [&'static str],
        &'static str,
    );
    let fast: &[Fast] = match arch.as_str() {
        "x86_64" => &[
            (&["dotproductsse", "intsimdmatrixsse"], &["-msse4.1"], ""),
            (&["dotproductavx"], &["-mavx"], "/arch:AVX"),
            (&["dotproductfma"], &["-mfma", "-mavx"], "/arch:AVX2"),
            (
                &["functionsavx2", "intsimdmatrixavx2"],
                &["-mavx2"],
                "/arch:AVX2",
            ),
        ],
        "aarch64" if has_neon => &[(
            &[
                "dotproductneon",
                "functionsneon",
                "intsimdmatrixneon",
                "intsimdmatrixi8mm",
            ],
            &[],
            "",
        )],
        _ => &[],
    };
    match arch.as_str() {
        "x86_64" => {
            for name in ["HAVE_SSE4_1", "HAVE_AVX", "HAVE_AVX2", "HAVE_FMA"] {
                base.define(name, None);
            }
            if is_msvc {
                base.define("__SSE4_1__", None);
            }
        }
        "aarch64" if has_neon => {
            base.define("HAVE_NEON", None);
        }
        _ => {}
    }
    for (index, (files, flags, msvc)) in fast.iter().enumerate() {
        let mut build = base.clone();
        match is_msvc {
            true if !msvc.is_empty() => {
                build.flag(*msvc);
                // What `/arch:AVX2` includes, but MSVC defines no name for.
                if *msvc == "/arch:AVX2" {
                    build.define("__FMA__", None);
                }
            }
            true => {}
            false => {
                build.flags(*flags);
            }
        }
        build
            .files(
                files
                    .iter()
                    .map(|file| source.join(format!("arch/{file}.cpp"))),
            )
            .compile(&format!("tesseract_fast{index}"));
    }
    for part in [
        "api", "ccmain", "ccstruct", "ccutil", "classify", "cutil", "dict", "lstm", "textord",
        "viewer", "wordrec",
    ] {
        base.files(sources(&source.join(part), "cpp"));
    }
    for file in ["dotproduct", "intsimdmatrix", "simddetect"] {
        base.file(source.join(format!("arch/{file}.cpp")));
    }
    base.compile("tesseract");
}

fn main() {
    let here = PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("set by Cargo"));
    let (tesseract_folder, leptonica_folder) = (here.join("tesseract"), here.join("leptonica"));
    let own = here.join("include");
    for path in ["build.rs", "include", "tesseract", "leptonica"] {
        println!("cargo:rerun-if-changed={path}");
    }
    // Libraries come after those that use them.
    tesseract(&tesseract_folder, &leptonica_folder.join("src"), &own);
    leptonica(&leptonica_folder, &own);
    if env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        println!("cargo:rustc-link-lib=ws2_32");
    }
}
