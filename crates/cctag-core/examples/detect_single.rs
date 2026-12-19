//! Detect CCTag markers in a single image using [`Detector`].
//!
//! Run with:
//! ```text
//! cargo run --release -p cctag-core --example detect_single -- [path/to/image.png]
//! ```
//!
//! When no path is passed, the example defaults to `fixtures/golden/01.png`.

use std::env;
use std::path::PathBuf;

use cctag_core::{Detector, Params};

fn main() -> cctag_core::Result<()> {
    let image_path = env::args()
        .nth(1)
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("fixtures/golden/01.png"));

    // Build a reusable detector once: validates Params and preloads the 3-crown bank.
    let detector = Detector::new(Params::default())?;

    println!("Detecting markers in {}", image_path.display());
    let markers = detector.detect_file(&image_path)?;
    let reliable: Vec<_> = markers.into_iter().filter(|m| m.is_reliable()).collect();

    println!("Found {} reliable marker(s):", reliable.len());
    for marker in reliable {
        let id = marker.id.map_or_else(|| "?".to_string(), |v| v.to_string());
        if let Some(outer) = marker.outer_ellipse() {
            println!(
                "  id={id:>2}  center=({:7.2}, {:7.2})  quality={:8.3}  outer=(a={:.2}, b={:.2}, angle={:.3} rad)",
                marker.center.x, marker.center.y, marker.quality, outer.a, outer.b, outer.angle
            );
        } else {
            println!(
                "  id={id:>2}  center=({:7.2}, {:7.2})  quality={:8.3}",
                marker.center.x, marker.center.y, marker.quality
            );
        }
    }

    Ok(())
}
