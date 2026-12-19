//! Generate printable SVG and synthetic PNG CCTag targets.
//!
//! Run with:
//! ```text
//! cargo run --release -p cctag-core --example generate_targets -- [output_dir]
//! ```
//!
//! Outputs are written to `/tmp/cctag_examples` by default:
//! - `cctag3_0005_cross.png` — 3-crown raster marker (`512×512`, `8×8` supersampled) with a center cross
//! - `cctag3_0005.svg` — 3-crown vector target (`50 mm` outer radius, `15 mm` white margin)
//!
//! ## Choosing 3 vs 4 crowns
//! - **3 crowns (`n_crowns = 3`)**: 32 unique IDs (`0..=31`), 6 concentric ellipses. Best for
//!   general photogrammetry and smaller apparent target sizes.
//! - **4 crowns (`n_crowns = 4`)**: 128 unique IDs (`0..=127`), 8 concentric ellipses. Use when
//!   a site needs more than 32 targets and cameras resolve more pixels per marker.
//!
//! ## Quiet-zone margin guidelines
//! Keep a clear white border around the outermost black ring so the `9×9` Canny kernel and S7
//! radial cuts are not clipped by nearby textures:
//! - Raster PNG: `margin_ratio` between `0.12` and `0.20` (default example uses `0.15`).
//! - Vector SVG: `margin_mm >= 0.25 * outer_radius_mm` (here `15 mm` for a `50 mm` radius).

use std::env;
use std::fs;
use std::path::PathBuf;

use cctag_core::{render_marker_gray_with_cross, render_marker_svg, CctagError};

fn main() -> cctag_core::Result<()> {
    let out_dir = env::args()
        .nth(1)
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/tmp/cctag_examples"));

    fs::create_dir_all(&out_dir)?;

    let marker_id = 5;
    let n_crowns = 3; // 3 -> IDs 0..=31; 4 -> IDs 0..=127

    // 1. 8×8 supersampled grayscale PNG with a subtle light-gray center cross (`--addCross`).
    let png = render_marker_gray_with_cross(marker_id, n_crowns, 512, 0.15, true)?;
    let png_path = out_dir.join(format!("cctag{n_crowns}_{marker_id:04}_cross.png"));
    png.save(&png_path)
        .map_err(|e| CctagError::InvalidImage(e.to_string()))?;

    // 2. Standalone vector SVG sized in millimeters for crisp printing.
    let svg = render_marker_svg(marker_id, n_crowns, 50.0, 15.0, true)?;
    let svg_path = out_dir.join(format!("cctag{n_crowns}_{marker_id:04}.svg"));
    fs::write(&svg_path, svg)?;

    println!("Generated sample targets in {}:", out_dir.display());
    println!(
        "  PNG (512x512, 15% margin, center cross): {}",
        png_path.display()
    );
    println!(
        "  SVG (50 mm radius, 15 mm margin, label): {}",
        svg_path.display()
    );
    Ok(())
}
