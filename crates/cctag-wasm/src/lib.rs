//! WebAssembly bindings for [`cctag_core`].
//!
//! Exposes pure-Rust CCTag marker detection, RGBA overlay rendering, and
//! printable SVG generation to JavaScript via `wasm-bindgen` with no `rayon`,
//! `js-sys`, or `web-sys` dependencies.

#![forbid(unsafe_code)]

use cctag_core::overlay::{draw_markers_raw, OverlayStyle};
use cctag_core::{detect_raw_rgba, render_marker_svg_with_cross, DetectedMarker, Params};
use wasm_bindgen::prelude::*;

/// Returns the `cctag-wasm` crate version string.
#[wasm_bindgen]
pub fn version() -> String {
    env!("CARGO_PKG_VERSION").to_string()
}

/// Detects CCTag markers in an RGBA32 pixel buffer (`width * height * 4` bytes)
/// and returns a JSON array of [`DetectedMarker`] objects.
#[wasm_bindgen]
pub fn detect_rgba(
    data: &[u8],
    width: u32,
    height: u32,
    n_crowns: usize,
    reliable_only: bool,
) -> Result<String, JsValue> {
    detect_rgba_json(data, width, height, n_crowns, reliable_only)
        .map_err(|e| JsValue::from_str(&e))
}

/// Detects CCTag markers in an RGBA32 pixel buffer, draws the detection overlay
/// directly into `data` (converting the RGB overlay cleanly to RGBA with alpha
/// set to `255`), and returns a JSON array of the markers drawn.
#[wasm_bindgen]
pub fn draw_overlay_rgba(
    data: &mut [u8],
    width: u32,
    height: u32,
    n_crowns: usize,
    reliable_only: bool,
) -> Result<String, JsValue> {
    draw_overlay_rgba_json(data, width, height, n_crowns, reliable_only)
        .map_err(|e| JsValue::from_str(&e))
}

/// Generates a standalone printable SVG document for marker `id`.
#[wasm_bindgen]
pub fn generate_marker_svg(
    id: usize,
    n_crowns: usize,
    outer_radius_mm: f32,
    margin_mm: f32,
    add_cross: bool,
) -> Result<String, JsValue> {
    render_marker_svg_with_cross(id, n_crowns, outer_radius_mm, margin_mm, true, add_cross)
        .map_err(|e| JsValue::from_str(&e.to_string()))
}

fn validate_rgba_buffer(data: &[u8], width: u32, height: u32) -> Result<usize, String> {
    if width == 0 || height == 0 {
        return Err("image dimensions must be non-zero".to_string());
    }
    let pixel_count = (width as usize)
        .checked_mul(height as usize)
        .ok_or_else(|| "image dimensions overflow".to_string())?;
    let expected_len = pixel_count
        .checked_mul(4)
        .ok_or_else(|| "RGBA buffer size overflow".to_string())?;
    if data.len() != expected_len {
        return Err(format!(
            "invalid RGBA buffer length ({} bytes, expected {expected_len} for {width}x{height}x4)",
            data.len()
        ));
    }
    Ok(pixel_count)
}

fn run_detect_rgba(
    data: &[u8],
    width: u32,
    height: u32,
    n_crowns: usize,
    reliable_only: bool,
) -> Result<Vec<DetectedMarker>, String> {
    validate_rgba_buffer(data, width, height)?;
    let params = Params::new(n_crowns);
    let mut markers = detect_raw_rgba(data, width, height, &params).map_err(|e| e.to_string())?;
    if reliable_only {
        markers.retain(DetectedMarker::is_reliable);
    }
    Ok(markers)
}

fn serialize_markers(markers: &[DetectedMarker]) -> Result<String, String> {
    serde_json::to_string(markers).map_err(|e| format!("failed to serialize markers: {e}"))
}

fn detect_rgba_json(
    data: &[u8],
    width: u32,
    height: u32,
    n_crowns: usize,
    reliable_only: bool,
) -> Result<String, String> {
    let markers = run_detect_rgba(data, width, height, n_crowns, reliable_only)?;
    serialize_markers(&markers)
}

fn draw_overlay_rgba_json(
    data: &mut [u8],
    width: u32,
    height: u32,
    n_crowns: usize,
    reliable_only: bool,
) -> Result<String, String> {
    let pixel_count = validate_rgba_buffer(data, width, height)?;
    let markers = run_detect_rgba(data, width, height, n_crowns, reliable_only)?;

    let mut rgb = Vec::with_capacity(pixel_count * 3);
    for px in data.chunks_exact(4) {
        rgb.extend_from_slice(&[px[0], px[1], px[2]]);
    }

    let style = OverlayStyle::default();
    draw_markers_raw(&mut rgb, width, height, &markers, &style, false)
        .map_err(|e| e.to_string())?;

    for (dst, src) in data.chunks_exact_mut(4).zip(rgb.chunks_exact(3)) {
        dst[0] = src[0];
        dst[1] = src[1];
        dst[2] = src[2];
        dst[3] = 255;
    }

    serialize_markers(&markers)
}

#[cfg(test)]
mod tests {
    use super::*;
    use cctag_core::render_marker_gray;

    fn make_synthetic_rgba(id: usize, n_crowns: usize) -> (Vec<u8>, u32, u32) {
        let gray = render_marker_gray(id, n_crowns, 256, 0.15).unwrap();
        let w = gray.width();
        let h = gray.height();
        let mut rgba = Vec::with_capacity((w * h * 4) as usize);
        for &g in gray.as_raw() {
            rgba.extend_from_slice(&[g, g, g, 128]);
        }
        (rgba, w, h)
    }

    #[test]
    fn detect_and_overlay_rgba_roundtrip() {
        let (mut rgba, w, h) = make_synthetic_rgba(5, 3);
        let original = rgba.clone();

        let json = detect_rgba_json(&rgba, w, h, 3, true).unwrap();
        let parsed: serde_json::Value = serde_json::from_str(&json).unwrap();
        let arr = parsed.as_array().unwrap();
        assert_eq!(arr.len(), 1);
        assert_eq!(arr[0]["id"], 5);
        assert_eq!(arr[0]["status"], "Reliable");

        let overlay_json = draw_overlay_rgba_json(&mut rgba, w, h, 3, true).unwrap();
        assert_eq!(overlay_json, json);
        assert_ne!(rgba, original);
        assert!(rgba.chunks_exact(4).all(|px| px[3] == 255));
    }

    #[test]
    fn rejects_invalid_inputs() {
        assert!(detect_rgba_json(&[], 0, 10, 3, true).is_err());
        assert!(detect_rgba_json(&[0; 12], 2, 2, 3, true).is_err());
        assert!(detect_rgba_json(&[0; 16], 2, 2, 5, true).is_err());
        assert!(render_marker_svg_with_cross(0, 5, 20.0, 5.0, true, false).is_err());
    }

    #[test]
    fn svg_generation_produces_valid_markup() {
        let svg = render_marker_svg_with_cross(0, 3, 25.0, 6.0, true, true).unwrap();
        assert!(svg.starts_with("<svg "));
        assert!(svg.contains("</svg>"));
    }
}
