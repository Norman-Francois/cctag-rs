//! Optional visual overlay rendering for detected markers (`feature = "overlay"`).
//!
//! Implemented in 100% pure Rust on [`image::RgbImage`] with no external graphics dependencies.

use std::ops::{Deref, DerefMut};

use image::{DynamicImage, ImageBuffer, Rgb, RgbImage};

use crate::{CctagError, DetectedMarker, DetectionStatus, Ellipse, Point2, Result};

/// Rendering style for [`draw_markers`] and [`render_overlay`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OverlayStyle {
    /// RGB color of ellipses for reliable markers ([`DetectionStatus::Reliable`]).
    pub reliable_color: [u8; 3],
    /// RGB color of ellipses for non-reliable statuses (`--all`).
    pub unidentified_color: [u8; 3],
    /// RGB color of the crosshair centered on `marker.center`.
    pub cross_color: [u8; 3],
    /// RGB color of the marker ID label.
    pub label_color: [u8; 3],
    /// Draw the `2N` concentric ellipses.
    pub draw_ellipses: bool,
    /// Draw a crosshair at the subpixel marker center.
    pub draw_center_cross: bool,
    /// Draw the marker ID (or `?`) next to the center.
    pub draw_id_label: bool,
    /// Number of line segments used to discretize each ellipse.
    pub ellipse_samples: usize,
}

impl Default for OverlayStyle {
    fn default() -> Self {
        Self {
            reliable_color: [0, 255, 0],
            unidentified_color: [255, 165, 0],
            cross_color: [255, 40, 40],
            label_color: [255, 230, 0],
            draw_ellipses: true,
            draw_center_cross: true,
            draw_id_label: true,
            ellipse_samples: 128,
        }
    }
}

impl OverlayStyle {
    /// Returns a copy of this style with Red and Blue channels swapped, allowing
    /// direct rendering into a **BGR** buffer (OpenCV convention) without conversion.
    pub fn to_bgr(&self) -> Self {
        let swap = |c: [u8; 3]| [c[2], c[1], c[0]];
        Self {
            reliable_color: swap(self.reliable_color),
            unidentified_color: swap(self.unidentified_color),
            cross_color: swap(self.cross_color),
            label_color: swap(self.label_color),
            ..*self
        }
    }
}

/// Converts `image` to RGB8 and renders all `markers` according to `style`.
pub fn render_overlay(
    image: &DynamicImage,
    markers: &[DetectedMarker],
    style: &OverlayStyle,
) -> RgbImage {
    let mut rgb = image.to_rgb8();
    draw_markers(&mut rgb, markers, style);
    rgb
}

/// Draws detected markers directly onto an existing [`RgbImage`] buffer.
pub fn draw_markers(rgb: &mut RgbImage, markers: &[DetectedMarker], style: &OverlayStyle) {
    draw_markers_in_buffer(rgb, markers, style);
}

/// Draws markers in place onto a raw `width × height × 3` buffer in RGB24 or BGR24 order.
pub fn draw_markers_raw(
    data: &mut [u8],
    width: u32,
    height: u32,
    markers: &[DetectedMarker],
    style: &OverlayStyle,
    bgr: bool,
) -> Result<()> {
    let expected = (width as usize)
        .checked_mul(height as usize)
        .and_then(|px| px.checked_mul(3))
        .ok_or_else(|| CctagError::InvalidImage("overlay buffer size overflow".into()))?;
    if width == 0 || height == 0 || data.len() != expected {
        return Err(CctagError::InvalidImage(format!(
            "invalid overlay buffer ({} bytes for {width}x{height}x3)",
            data.len()
        )));
    }
    let mut buf = ImageBuffer::<Rgb<u8>, &mut [u8]>::from_raw(width, height, data)
        .ok_or_else(|| CctagError::InvalidImage("invalid overlay buffer".into()))?;
    if bgr {
        draw_markers_in_buffer(&mut buf, markers, &style.to_bgr());
    } else {
        draw_markers_in_buffer(&mut buf, markers, style);
    }
    Ok(())
}

fn draw_markers_in_buffer<C>(
    rgb: &mut ImageBuffer<Rgb<u8>, C>,
    markers: &[DetectedMarker],
    style: &OverlayStyle,
) where
    C: Deref<Target = [u8]> + DerefMut,
{
    let samples = style.ellipse_samples.max(8);
    for marker in markers {
        let ellipse_color = Rgb(if marker.status == DetectionStatus::Reliable {
            style.reliable_color
        } else {
            style.unidentified_color
        });
        if style.draw_ellipses {
            for ellipse in &marker.ellipses {
                draw_ellipse(rgb, ellipse, samples, ellipse_color);
            }
        }

        let outer_a = marker.outer_ellipse().map(|e| e.a).unwrap_or(40.0);
        let cross_arm = (outer_a * 0.12).round().clamp(5.0, 18.0);
        if style.draw_center_cross {
            draw_cross(rgb, marker.center, cross_arm, Rgb(style.cross_color));
        }

        if style.draw_id_label {
            let label = match marker.id {
                Some(id) => id.to_string(),
                None => "?".to_string(),
            };
            let scale = (outer_a / 20.0).round().clamp(2.0, 5.0) as i32;
            let label_w = (label.len() as i32) * 6 * scale;
            let label_h = 7 * scale;
            let max_x = (rgb.width() as i32 - label_w - 2).max(0);
            let max_y = (rgb.height() as i32 - label_h - 2).max(0);
            let min_x = 2.min(max_x);
            let min_y = 2.min(max_y);
            let tx = ((marker.center.x + cross_arm + 4.0).round() as i32).clamp(min_x, max_x);
            let ty = ((marker.center.y - label_h as f32 * 0.5).round() as i32).clamp(min_y, max_y);
            draw_label(rgb, tx, ty, &label, scale, Rgb(style.label_color));
        }
    }
}

#[inline]
fn put_pixel_checked<C>(image: &mut ImageBuffer<Rgb<u8>, C>, x: i32, y: i32, color: Rgb<u8>)
where
    C: Deref<Target = [u8]> + DerefMut,
{
    if x >= 0 && y >= 0 && (x as u32) < image.width() && (y as u32) < image.height() {
        image.put_pixel(x as u32, y as u32, color);
    }
}

/// Draws a line segment using the integer Bresenham algorithm.
fn draw_line<C>(image: &mut ImageBuffer<Rgb<u8>, C>, p0: (f32, f32), p1: (f32, f32), color: Rgb<u8>)
where
    C: Deref<Target = [u8]> + DerefMut,
{
    let (mut x0, mut y0) = (p0.0.round() as i32, p0.1.round() as i32);
    let (x1, y1) = (p1.0.round() as i32, p1.1.round() as i32);
    let dx = (x1 - x0).abs();
    let sx = if x0 < x1 { 1 } else { -1 };
    let dy = -(y1 - y0).abs();
    let sy = if y0 < y1 { 1 } else { -1 };
    let mut err = dx + dy;
    loop {
        put_pixel_checked(image, x0, y0, color);
        if x0 == x1 && y0 == y1 {
            break;
        }
        let e2 = 2 * err;
        if e2 >= dy {
            if x0 == x1 {
                break;
            }
            err += dy;
            x0 += sx;
        }
        if e2 <= dx {
            if y0 == y1 {
                break;
            }
            err += dx;
            y0 += sy;
        }
    }
}

fn draw_ellipse<C>(
    image: &mut ImageBuffer<Rgb<u8>, C>,
    ellipse: &Ellipse,
    samples: usize,
    color: Rgb<u8>,
) where
    C: Deref<Target = [u8]> + DerefMut,
{
    let pts = ellipse.sample_points(samples);
    for i in 0..pts.len() {
        let a = pts[i];
        let b = pts[(i + 1) % pts.len()];
        draw_line(image, (a.x, a.y), (b.x, b.y), color);
    }
}

fn draw_cross<C>(image: &mut ImageBuffer<Rgb<u8>, C>, center: Point2, arm: f32, color: Rgb<u8>)
where
    C: Deref<Target = [u8]> + DerefMut,
{
    let shadow = Rgb([0, 0, 0]);
    for (dx, dy) in [(-1.0, 0.0), (1.0, 0.0), (0.0, -1.0), (0.0, 1.0)] {
        draw_line(
            image,
            (center.x - arm + dx, center.y + dy),
            (center.x + arm + dx, center.y + dy),
            shadow,
        );
        draw_line(
            image,
            (center.x + dx, center.y - arm + dy),
            (center.x + dx, center.y + arm + dy),
            shadow,
        );
    }
    draw_line(
        image,
        (center.x - arm, center.y),
        (center.x + arm, center.y),
        color,
    );
    draw_line(
        image,
        (center.x, center.y - arm),
        (center.x, center.y + arm),
        color,
    );
}

fn glyph_5x7(ch: char) -> [u8; 7] {
    match ch {
        '0' => [
            0b01110, 0b10001, 0b10011, 0b10101, 0b11001, 0b10001, 0b01110,
        ],
        '1' => [
            0b00100, 0b01100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110,
        ],
        '2' => [
            0b01110, 0b10001, 0b00001, 0b00110, 0b01000, 0b10000, 0b11111,
        ],
        '3' => [
            0b11110, 0b00001, 0b00001, 0b01110, 0b00001, 0b00001, 0b11110,
        ],
        '4' => [
            0b00010, 0b00110, 0b01010, 0b10010, 0b11111, 0b00010, 0b00010,
        ],
        '5' => [
            0b11111, 0b10000, 0b11110, 0b00001, 0b00001, 0b10001, 0b01110,
        ],
        '6' => [
            0b00110, 0b01000, 0b10000, 0b11110, 0b10001, 0b10001, 0b01110,
        ],
        '7' => [
            0b11111, 0b00001, 0b00010, 0b00100, 0b01000, 0b01000, 0b01000,
        ],
        '8' => [
            0b01110, 0b10001, 0b10001, 0b01110, 0b10001, 0b10001, 0b01110,
        ],
        '9' => [
            0b01110, 0b10001, 0b10001, 0b01111, 0b00001, 0b00010, 0b01100,
        ],
        _ => [
            0b01110, 0b10001, 0b00001, 0b00110, 0b00100, 0b00000, 0b00100,
        ],
    }
}

fn draw_label<C>(
    image: &mut ImageBuffer<Rgb<u8>, C>,
    x0: i32,
    y0: i32,
    text: &str,
    scale: i32,
    color: Rgb<u8>,
) where
    C: Deref<Target = [u8]> + DerefMut,
{
    let shadow = Rgb([0, 0, 0]);
    let mut plot_block = |px: i32, py: i32, c: Rgb<u8>| {
        for dy in 0..scale {
            for dx in 0..scale {
                put_pixel_checked(image, px + dx, py + dy, c);
            }
        }
    };

    for (ci, ch) in text.chars().enumerate() {
        let rows = glyph_5x7(ch);
        let cx = x0 + (ci as i32) * 6 * scale;
        for (ry, &bits) in rows.iter().enumerate() {
            for rx in 0..5 {
                if (bits >> (4 - rx)) & 1 == 1 {
                    let px = cx + rx * scale;
                    let py = y0 + (ry as i32) * scale;
                    for oy in -1..=1 {
                        for ox in -1..=1 {
                            if ox != 0 || oy != 0 {
                                plot_block(px + ox, py + oy, shadow);
                            }
                        }
                    }
                }
            }
        }
        for (ry, &bits) in rows.iter().enumerate() {
            for rx in 0..5 {
                if (bits >> (4 - rx)) & 1 == 1 {
                    let px = cx + rx * scale;
                    let py = y0 + (ry as i32) * scale;
                    plot_block(px, py, color);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{detect, render_marker_gray, Params};

    #[test]
    fn render_overlay_preserves_dimensions_and_draws() {
        let gray = render_marker_gray(0, 3, 256, 0.15).unwrap();
        let markers = detect(&gray, &Params::three_crowns()).unwrap();
        let dyn_img = DynamicImage::ImageLuma8(gray);
        let style = OverlayStyle::default();
        let rgb = render_overlay(&dyn_img, &markers, &style);
        assert_eq!(rgb.dimensions(), (256, 256));
        assert!(rgb.pixels().any(|p| p.0 == style.cross_color));

        let mut bgr_buf = vec![255u8; 256 * 256 * 3];
        draw_markers_raw(&mut bgr_buf, 256, 256, &markers, &style, true).unwrap();
        let expected_bgr_cross = [
            style.cross_color[2],
            style.cross_color[1],
            style.cross_color[0],
        ];
        assert!(bgr_buf
            .as_chunks::<3>()
            .0
            .iter()
            .any(|px| px == &expected_bgr_cross));
        assert!(draw_markers_raw(&mut [0u8; 4], 2, 2, &markers, &style, false).is_err());
    }

    #[test]
    fn draw_markers_does_not_panic_on_tiny_images() {
        let marker = DetectedMarker {
            id: Some(123),
            center: Point2::new(2.0, 2.0),
            ellipses: vec![Ellipse::circle(Point2::new(2.0, 2.0), 40.0).unwrap()],
            homography: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0],
            pyramid_level: 0,
            scale: 1.0,
            quality: 1.0,
            status: DetectionStatus::Reliable,
        };
        let style = OverlayStyle::default();
        for (w, h) in [(1, 1), (4, 4), (10, 10), (37, 15)] {
            let mut rgb = RgbImage::new(w, h);
            draw_markers(&mut rgb, std::slice::from_ref(&marker), &style);
        }
    }
}
