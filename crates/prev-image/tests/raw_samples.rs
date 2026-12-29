//! Opens photos from real cameras, in the folder PREV_RAW_SAMPLES names
//! (see scripts/fetch-raw-samples.sh), and compares them with the JPEG the
//! camera stored in each. Skipped without the folder.

use std::time::{Duration, Instant};

use image::imageops::{FilterType, resize};
use image::{RgbImage, RgbaImage};
use prev_image::ImageFormat;
use prev_image::decode::{DecodeError, Decoded, decode};

/// Each photo's size. Decoders crop the sensor's edges differently, by a
/// few pixels.
const SAMPLES: &[(&str, u32, u32)] = &[
    ("Sony-a7III.ARW", 6000, 4000),
    ("Canon-EOS-R.CR3", 6720, 4480),
    ("Canon-5D-Mark-IV.CR2", 6720, 4480),
    ("Nikon-Z6III.NEF", 6048, 4032),
    ("Fujifilm-X-T4.RAF", 6240, 4160),
    ("Canon-EOS-D60.CRW", 3072, 2048),
    ("Panasonic-G9.RW2", 5184, 3888),
    ("Ricoh-GR-III.DNG", 6000, 4000),
    ("Sony-DSC-R1.SR2", 3888, 2592),
];

/// rawler comes to 2 to 16 on the samples; a picture turned the wrong way,
/// or in wrong colors, to far more.
const LARGEST_DIFFERENCE: f64 = 20.0;

/// The largest JPEG in the file, found by its first bytes.
fn camera_jpeg(bytes: &[u8]) -> Option<RgbImage> {
    let starts = bytes
        .windows(3)
        .enumerate()
        .filter(|(_, window)| *window == [0xff, 0xd8, 0xff]);
    starts
        .take(16)
        .filter_map(|(start, _)| {
            image::load_from_memory_with_format(&bytes[start..], image::ImageFormat::Jpeg).ok()
        })
        .max_by_key(|image| image.width() * image.height())
        .map(|image| image.into_rgb8())
}

/// The mean difference of two pictures, from 0 to 255, at a small size.
fn difference(ours: &RgbaImage, camera: &RgbImage) -> f64 {
    let (width, height) = (300, 300 * ours.height() / ours.width());
    let ours = resize(ours, width, height, FilterType::Triangle);
    let camera = resize(camera, width, height, FilterType::Triangle);
    let total: u32 = ours
        .pixels()
        .zip(camera.pixels())
        .flat_map(|(a, b)| [0, 1, 2].map(|channel| u32::from(a.0[channel].abs_diff(b.0[channel]))))
        .sum();
    f64::from(total) / f64::from(width * height * 3)
}

fn decode_when_supported(bytes: &[u8], name: &str) -> Result<Decoded, DecodeError> {
    let deadline = Instant::now() + Duration::from_secs(300);
    loop {
        let decoded = decode(bytes, ImageFormat::Raw);
        let wait = cfg!(target_os = "macos") && name == "Nikon-Z6III.NEF";
        if decoded.is_ok() || !wait || Instant::now() > deadline {
            return decoded;
        }
        println!("{name}: waiting for macOS to download support");
        std::thread::sleep(Duration::from_secs(15));
    }
}

#[test]
fn photos_from_real_cameras_look_like_the_cameras_own() {
    let Some(folder) = std::env::var_os("PREV_RAW_SAMPLES") else {
        assert!(
            std::env::var_os("PREV_RAW_SAMPLES_REQUIRED").is_none(),
            "PREV_RAW_SAMPLES is not set"
        );
        eprintln!("skipped: PREV_RAW_SAMPLES is not set");
        return;
    };
    let mut failures = Vec::new();
    for (name, width, height) in SAMPLES {
        let bytes = std::fs::read(std::path::Path::new(&folder).join(name)).unwrap();
        let started = Instant::now();
        let frame = match decode_when_supported(&bytes, name) {
            Ok(decoded) => decoded.frames.into_iter().next().unwrap(),
            // macOS 15 has no decoder for the compression in this one.
            Err(error) if cfg!(target_os = "macos") && *name == "Fujifilm-X-T4.RAF" => {
                println!("{name}: {error}");
                continue;
            }
            Err(error) => {
                failures.push(format!("{name}: {error}"));
                continue;
            }
        };
        let elapsed = started.elapsed();
        let size = (frame.width, frame.height);
        let ours = RgbaImage::from_raw(frame.width, frame.height, frame.pixels).unwrap();
        let difference = camera_jpeg(&bytes).map(|camera| difference(&ours, &camera));
        println!("{name}: {size:?} in {elapsed:.2?}, {difference:.1?} from the camera's JPEG");
        if size.0.abs_diff(*width) > width / 50 || size.1.abs_diff(*height) > height / 50 {
            failures.push(format!("{name}: {size:?}, not {width} by {height}"));
        }
        if difference.is_some_and(|difference| difference > LARGEST_DIFFERENCE) {
            failures.push(format!("{name}: {difference:.1?} from the camera's JPEG"));
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}
