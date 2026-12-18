//! Rendu visuel optionnel des marqueurs détectés sur image couleur (`feature = "overlay"`).
//!
//! Implémenté 100 % en Rust pur sur [`image::RgbImage`] sans aucune dépendance graphique externe.

use image::{DynamicImage, Rgb, RgbImage};

use crate::{DetectedMarker, DetectionStatus, Ellipse, Point2};

/// Style de rendu pour [`draw_markers`] et [`render_overlay`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OverlayStyle {
    /// Couleur RGB des ellipses pour les marqueurs fiables (`Reliable`).
    pub reliable_color: [u8; 3],
    /// Couleur RGB des ellipses pour les autres statuts (`--all`).
    pub unidentified_color: [u8; 3],
    /// Couleur RGB de la croix centrée sur `marker.center`.
    pub cross_color: [u8; 3],
    /// Couleur RGB de l'étiquette d'identifiant.
    pub label_color: [u8; 3],
    /// Trace les `2N` ellipses concentriques.
    pub draw_ellipses: bool,
    /// Trace la croix au centre sous-pixel du marqueur.
    pub draw_center_cross: bool,
    /// Inscrit l'identifiant (ou `?`) à côté du centre.
    pub draw_id_label: bool,
    /// Nombre de segments utilisés pour discrétiser chaque ellipse.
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

/// Convertit `image` en RVB8 et dessine tous les marqueurs selon `style`.
pub fn render_overlay(
    image: &DynamicImage,
    markers: &[DetectedMarker],
    style: &OverlayStyle,
) -> RgbImage {
    let mut rgb = image.to_rgb8();
    draw_markers(&mut rgb, markers, style);
    rgb
}

/// Dessine les marqueurs détectés directement sur un tampon [`RgbImage`] existant.
pub fn draw_markers(rgb: &mut RgbImage, markers: &[DetectedMarker], style: &OverlayStyle) {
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
            let tx = ((marker.center.x + cross_arm + 4.0).round() as i32).clamp(2, max_x);
            let ty = ((marker.center.y - label_h as f32 * 0.5).round() as i32).clamp(2, max_y);
            draw_label(rgb, tx, ty, &label, scale, Rgb(style.label_color));
        }
    }
}

#[inline]
fn put_pixel_checked(image: &mut RgbImage, x: i32, y: i32, color: Rgb<u8>) {
    if x >= 0 && y >= 0 && (x as u32) < image.width() && (y as u32) < image.height() {
        image.put_pixel(x as u32, y as u32, color);
    }
}

/// Trace un segment via l'algorithme entier de Bresenham.
fn draw_line(image: &mut RgbImage, p0: (f32, f32), p1: (f32, f32), color: Rgb<u8>) {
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

fn draw_ellipse(image: &mut RgbImage, ellipse: &Ellipse, samples: usize, color: Rgb<u8>) {
    let pts = ellipse.sample_points(samples);
    for i in 0..pts.len() {
        let a = pts[i];
        let b = pts[(i + 1) % pts.len()];
        draw_line(image, (a.x, a.y), (b.x, b.y), color);
    }
}

fn draw_cross(image: &mut RgbImage, center: Point2, arm: f32, color: Rgb<u8>) {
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

fn draw_label(image: &mut RgbImage, x0: i32, y0: i32, text: &str, scale: i32, color: Rgb<u8>) {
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
        let rgb = render_overlay(&dyn_img, &markers, &OverlayStyle::default());
        assert_eq!(rgb.dimensions(), (256, 256));
        assert!(rgb
            .pixels()
            .any(|p| p.0 == OverlayStyle::default().cross_color));
    }
}
