//! 16-bit scientific image normalization and per-image debug diagnostics.

use std::fs;
use std::path::Path;

use cctag_core::overlay::{render_overlay, OverlayStyle};
use cctag_core::{DetectedMarker, DetectionStatus, Params};
use image::{DynamicImage, GrayImage};
use serde::Serialize;

/// Basic luminance statistics computed on the 8-bit image fed into the detector.
#[derive(Copy, Clone, Debug)]
pub struct ImageStats {
    pub width: u32,
    pub height: u32,
    pub min: u8,
    pub max: u8,
    pub mean: f64,
    pub contrast_range: u8,
}

#[derive(Serialize)]
struct DebugStatusCounts {
    total: usize,
    reliable: usize,
    unidentified: usize,
    no_selected_cuts: usize,
    rejected: usize,
    other: usize,
}

#[derive(Serialize)]
struct DebugSummary<'a> {
    image: String,
    width: u32,
    height: u32,
    is_16bit_source: bool,
    normalized_16bit: bool,
    luma_min: u8,
    luma_max: u8,
    luma_mean: f64,
    luma_contrast_range: u8,
    n_crowns: usize,
    do_identification: bool,
    counts: DebugStatusCounts,
    hints: Vec<String>,
    markers: &'a [DetectedMarker],
}

/// Returns `true` if `img` stores 16-bit integer samples.
pub fn is_16bit_image(img: &DynamicImage) -> bool {
    matches!(
        img,
        DynamicImage::ImageLuma16(_)
            | DynamicImage::ImageLumaA16(_)
            | DynamicImage::ImageRgb16(_)
            | DynamicImage::ImageRgba16(_)
    )
}

#[inline]
fn rgb16_to_luma_u32(r: u16, g: u16, b: u16) -> u32 {
    // BT.601 fixed-point coefficients matching cctag-core (sum = 65536).
    (19_595 * r as u32 + 38_470 * g as u32 + 7_471 * b as u32 + 32_768) >> 16
}

fn linear_scale_to_u8(samples: &[u32], width: u32, height: u32) -> GrayImage {
    let mut min_v = u32::MAX;
    let mut max_v = 0_u32;
    for &v in samples {
        if v < min_v {
            min_v = v;
        }
        if v > max_v {
            max_v = v;
        }
    }
    let scaled: Vec<u8> = if max_v <= min_v {
        vec![0_u8; samples.len()]
    } else {
        let span = (max_v - min_v) as f64;
        samples
            .iter()
            .map(|&v| {
                (((v - min_v) as f64 / span) * 255.0)
                    .round()
                    .clamp(0.0, 255.0) as u8
            })
            .collect()
    };
    GrayImage::from_raw(width, height, scaled).expect("buffer dimensions match width * height")
}

/// Convert `dyn_img` to an 8-bit grayscale image, optionally applying explicit
/// min/max linear scaling for 16-bit scientific images (e.g., 12-bit-in-16-bit TIFF/PNG).
pub fn to_luma8_with_options(dyn_img: &DynamicImage, normalize_16bit: bool) -> (GrayImage, bool) {
    if !normalize_16bit {
        return (dyn_img.to_luma8(), false);
    }

    match dyn_img {
        DynamicImage::ImageLuma16(buf) => {
            let samples: Vec<u32> = buf.as_raw().iter().map(|&p| p as u32).collect();
            (
                linear_scale_to_u8(&samples, buf.width(), buf.height()),
                true,
            )
        }
        DynamicImage::ImageLumaA16(buf) => {
            let samples: Vec<u32> = buf
                .as_raw()
                .as_chunks::<2>()
                .0
                .iter()
                .map(|px| px[0] as u32)
                .collect();
            (
                linear_scale_to_u8(&samples, buf.width(), buf.height()),
                true,
            )
        }
        DynamicImage::ImageRgb16(buf) => {
            let samples: Vec<u32> = buf
                .as_raw()
                .as_chunks::<3>()
                .0
                .iter()
                .map(|px| rgb16_to_luma_u32(px[0], px[1], px[2]))
                .collect();
            (
                linear_scale_to_u8(&samples, buf.width(), buf.height()),
                true,
            )
        }
        DynamicImage::ImageRgba16(buf) => {
            let samples: Vec<u32> = buf
                .as_raw()
                .as_chunks::<4>()
                .0
                .iter()
                .map(|px| rgb16_to_luma_u32(px[0], px[1], px[2]))
                .collect();
            (
                linear_scale_to_u8(&samples, buf.width(), buf.height()),
                true,
            )
        }
        _ => (dyn_img.to_luma8(), false),
    }
}

/// Compute min/max/mean/range luminance stats on a grayscale image.
pub fn compute_image_stats(gray: &GrayImage) -> ImageStats {
    let raw = gray.as_raw();
    if raw.is_empty() {
        return ImageStats {
            width: gray.width(),
            height: gray.height(),
            min: 0,
            max: 0,
            mean: 0.0,
            contrast_range: 0,
        };
    }
    let mut min_v = u8::MAX;
    let mut max_v = 0_u8;
    let mut sum = 0_u64;
    for &p in raw {
        if p < min_v {
            min_v = p;
        }
        if p > max_v {
            max_v = p;
        }
        sum += p as u64;
    }
    ImageStats {
        width: gray.width(),
        height: gray.height(),
        min: min_v,
        max: max_v,
        mean: sum as f64 / raw.len() as f64,
        contrast_range: max_v.saturating_sub(min_v),
    }
}

fn count_statuses(markers: &[DetectedMarker]) -> DebugStatusCounts {
    let mut counts = DebugStatusCounts {
        total: markers.len(),
        reliable: 0,
        unidentified: 0,
        no_selected_cuts: 0,
        rejected: 0,
        other: 0,
    };
    for m in markers {
        match m.status {
            DetectionStatus::Reliable => counts.reliable += 1,
            DetectionStatus::Unidentified => counts.unidentified += 1,
            DetectionStatus::NoSelectedCuts => counts.no_selected_cuts += 1,
            DetectionStatus::Rejected => counts.rejected += 1,
            _ => counts.other += 1,
        }
    }
    counts
}

fn build_hints(
    stats: ImageStats,
    is_16bit_source: bool,
    normalized_16bit: bool,
    params: &Params,
    counts: &DebugStatusCounts,
    markers: &[DetectedMarker],
) -> Vec<String> {
    let mut hints = Vec::new();

    if is_16bit_source && !normalized_16bit && stats.max < 64 {
        hints.push(
            "16-bit image has very low 8-bit dynamic range (e.g. 10/12/14-bit sensor data); try --normalize-16bit."
                .to_string(),
        );
    } else if stats.contrast_range < 80 {
        hints.push(format!(
            "Low contrast range ({} / 255); check exposure/lighting or try --preset low-contrast.",
            stats.contrast_range
        ));
    }

    let min_dim = stats.width.min(stats.height);
    let max_dim = stats.width.max(stats.height);
    if min_dim < 300 {
        hints.push(format!(
            "Small image ({}x{} px); ensure each marker spans enough pixels (roughly >= 40 px outer diameter).",
            stats.width, stats.height
        ));
    }
    if max_dim >= 3000 && params.number_of_multires_layers < 5 && counts.reliable == 0 {
        hints.push(
            "High-resolution image with 0 reliable markers; if markers are very large/close-up, try --preset large-markers (or --layers 5)."
                .to_string(),
        );
    }

    if counts.total == 0 {
        hints.push(
            "No ring candidates found: verify focus/motion blur, white quiet-zone margin, crown count (-n 3 vs -n 4), marker size (not too small or too large), and contrast (--preset low-contrast)."
                .to_string(),
        );
    } else if counts.reliable == 0 {
        if counts.unidentified > 0 {
            if params.do_identification {
                hints.push(format!(
                    "{} candidate(s) localized but unidentified: verify crown count (-n {}), check for glare/occlusion/blur on inner rings, or try --preset low-contrast.",
                    counts.unidentified, params.n_crowns
                ));
            } else {
                hints.push(
                    "Identification is disabled (localize-only mode); all localized markers report Unidentified."
                        .to_string(),
                );
            }
        }
        if counts.no_selected_cuts > 0 {
            hints.push(format!(
                "{} candidate(s) had NoSelectedCuts: check for partial occlusion, uneven illumination, strong perspective, or motion blur.",
                counts.no_selected_cuts
            ));
        }
        if counts.rejected > 0 {
            hints.push(format!(
                "{} candidate(s) were Rejected by geometric ring verification; check for distortion or background concentric patterns.",
                counts.rejected
            ));
        }
    }

    if let Some(smallest) = markers
        .iter()
        .filter(|m| m.is_reliable())
        .filter_map(|m| m.outer_ellipse().map(|e| e.a))
        .reduce(f32::min)
    {
        if smallest < 15.0 {
            hints.push(format!(
                "Smallest reliable marker outer radius is {smallest:.1} px; smaller markers may become harder to identify reliably."
            ));
        }
    }
    if let Some(largest) = markers
        .iter()
        .filter(|m| m.is_reliable())
        .filter_map(|m| m.outer_ellipse().map(|e| e.a))
        .reduce(f32::max)
    {
        if min_dim > 0 && largest > min_dim as f32 * 0.45 {
            hints.push(format!(
                "Largest reliable marker outer radius is {largest:.1} px (close to frame size); consider --preset large-markers if other close markers are missed."
            ));
        }
    }

    hints
}

/// Inputs needed to emit per-image diagnostic artifacts.
pub struct DebugArtifactRequest<'a> {
    pub debug_dir: &'a Path,
    pub base_stem: &'a str,
    pub image_label: &'a str,
    pub overlay_source: &'a DynamicImage,
    pub stats: ImageStats,
    pub is_16bit_source: bool,
    pub normalized_16bit: bool,
    pub params: &'a Params,
    pub all_markers: &'a [DetectedMarker],
    pub overlay_style: &'a OverlayStyle,
}

/// Write per-image diagnostic summary JSON and an annotated overlay PNG containing ALL candidates.
pub fn write_debug_artifacts(
    req: &DebugArtifactRequest<'_>,
) -> Result<(), Box<dyn std::error::Error>> {
    fs::create_dir_all(req.debug_dir)?;

    let counts = count_statuses(req.all_markers);
    let hints = build_hints(
        req.stats,
        req.is_16bit_source,
        req.normalized_16bit,
        req.params,
        &counts,
        req.all_markers,
    );

    let summary = DebugSummary {
        image: req.image_label.to_string(),
        width: req.stats.width,
        height: req.stats.height,
        is_16bit_source: req.is_16bit_source,
        normalized_16bit: req.normalized_16bit,
        luma_min: req.stats.min,
        luma_max: req.stats.max,
        luma_mean: req.stats.mean,
        luma_contrast_range: req.stats.contrast_range,
        n_crowns: req.params.n_crowns,
        do_identification: req.params.do_identification,
        counts,
        hints,
        markers: req.all_markers,
    };

    let json_path = req.debug_dir.join(format!("{}_debug.json", req.base_stem));
    let json_text = serde_json::to_string_pretty(&summary)?;
    fs::write(json_path, json_text)?;

    let overlay_path = req
        .debug_dir
        .join(format!("{}_debug_overlay.png", req.base_stem));
    render_overlay(req.overlay_source, req.all_markers, req.overlay_style).save(overlay_path)?;
    Ok(())
}
