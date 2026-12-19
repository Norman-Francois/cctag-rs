//! Detect CCTag markers across a batch of images in parallel using [`Detector::detect_batch`].
//!
//! Run with:
//! ```text
//! cargo run --release -p cctag-core --example detect_batch -- [image1.png image2.png ...]
//! ```
//!
//! When no paths are passed, the example defaults to `fixtures/golden/01.png`
//! and `fixtures/golden/02.png`.

use std::env;
use std::path::PathBuf;

use cctag_core::{CctagError, Detector, Params};
use image::GrayImage;

fn main() -> cctag_core::Result<()> {
    let paths: Vec<PathBuf> = {
        let args: Vec<PathBuf> = env::args().skip(1).map(PathBuf::from).collect();
        if args.is_empty() {
            vec![
                PathBuf::from("fixtures/golden/01.png"),
                PathBuf::from("fixtures/golden/02.png"),
            ]
        } else {
            args
        }
    };

    // Load grayscale images up front; in large 24+ MP production pipelines,
    // prefer streaming chunks bounded by `max_concurrent_images`.
    let mut frames: Vec<GrayImage> = Vec::with_capacity(paths.len());
    for path in &paths {
        let img = image::open(path)
            .map_err(|e| CctagError::InvalidImage(format!("{}: {e}", path.display())))?
            .to_luma8();
        frames.push(img);
    }

    let params = Params::three_crowns().with_max_concurrent_images(2);
    let detector = Detector::new(params)?;
    let refs: Vec<&GrayImage> = frames.iter().collect();

    // `detect_batch` shares a single Rayon pool and preserves input order.
    let results = detector.detect_batch(&refs)?;

    let mut total_reliable = 0usize;
    for (path, res) in paths.iter().zip(results) {
        match res {
            Ok(markers) => {
                let reliable_ids: Vec<usize> = markers
                    .iter()
                    .filter(|m| m.is_reliable())
                    .filter_map(|m| m.id)
                    .collect();
                total_reliable += reliable_ids.len();
                println!(
                    "{}: {} reliable ({} total candidates) ids={reliable_ids:?}",
                    path.display(),
                    reliable_ids.len(),
                    markers.len()
                );
            }
            Err(err) => {
                eprintln!("{}: detection error: {err}", path.display());
            }
        }
    }

    println!(
        "Total reliable markers across {} image(s): {total_reliable}",
        paths.len()
    );
    Ok(())
}
