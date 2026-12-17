//! Détection de contours fidèle à CCTag (S2).
//!
//! Port exact de `cvRecodedCanny` et de `thin` : noyau gaussien 9x9,
//! gradient L2 entier, NMS OpenCV, hystérésis et LUT de thinning (ADR-0014).

use self::canny_tables::{KERNEL_DX, LUT_THIN_1, LUT_THIN_2};
use crate::error::{CctagError, Result};
use crate::params::Params;
use crate::Point2;

#[path = "canny_tables.rs"]
mod canny_tables;

const CANNY_SHIFT: i32 = 15;
const TG22: i32 =
    ((0.4142135623730950488016887242097f64 * (1i64 << CANNY_SHIFT) as f64) + 0.5f64) as i32;

/// Résultat de Canny : carte binaire et gradients par pixel.
#[derive(Clone, Debug)]
pub struct EdgeMap {
    pub width: u32,
    pub height: u32,
    /// Pixels au-dessus du seuil haut, après thinning.
    pub strong: Vec<bool>,
    /// Pixels entre les deux seuils, connectés à un pixel fort.
    pub weak: Vec<bool>,
    /// Gradient x (noyau 9x9), converti en f32 pour les étapes suivantes.
    pub dx: Vec<f32>,
    /// Gradient y (noyau 9x9).
    pub dy: Vec<f32>,
    /// Magnitude L2 entière arrondie.
    pub magnitude: Vec<f32>,
}

impl EdgeMap {
    #[inline]
    fn index(&self, x: u32, y: u32) -> usize {
        y as usize * self.width as usize + x as usize
    }

    #[inline]
    pub fn is_edge(&self, x: u32, y: u32) -> bool {
        if x >= self.width || y >= self.height {
            return false;
        }
        let i = self.index(x, y);
        self.strong[i] || self.weak[i]
    }

    /// Coordonnées des pixels de contour, dans l'ordre de lecture (déterministe).
    pub fn edge_points(&self) -> Vec<Point2> {
        let mut out = Vec::new();
        for y in 0..self.height {
            for x in 0..self.width {
                if self.is_edge(x, y) {
                    out.push(Point2::new(x as f32, y as f32));
                }
            }
        }
        out
    }

    pub fn count(&self) -> usize {
        self.strong
            .iter()
            .zip(&self.weak)
            .filter(|(s, w)| **s || **w)
            .count()
    }
}

#[inline]
fn pixel(image: &image::GrayImage, x: i32, y: i32) -> f32 {
    let cx = x.clamp(0, image.width() as i32 - 1);
    let cy = y.clamp(0, image.height() as i32 - 1);
    image.get_pixel(cx as u32, cy as u32).0[0] as f32
}

/// Corrélation 9x9 avec bordure répliquée, puis saturation en i16.
fn filter_9x9(image: &image::GrayImage, kernel: &[f32; 81]) -> Vec<i16> {
    let (width, height) = (image.width() as i32, image.height() as i32);
    let mut out = vec![0i16; (width * height) as usize];
    for y in 0..height {
        for x in 0..width {
            let mut sum = 0.0f32;
            for ky in -4i32..=4 {
                for kx in -4i32..=4 {
                    let weight = kernel[((ky + 4) * 9 + (kx + 4)) as usize];
                    if weight != 0.0 {
                        sum += weight * pixel(image, x + kx, y + ky);
                    }
                }
            }
            out[(y * width + x) as usize] =
                sum.round_ties_even()
                    .clamp(i16::MIN as f32, i16::MAX as f32) as i16;
        }
    }
    out
}

/// Deux passes de thinning par LUT, exactement comme `thin()` du C++.
fn thin(edges: &mut [u8], width: usize, height: usize) {
    let mut temp = vec![0u8; edges.len()];
    let apply = |source: &[u8], target: &mut [u8], lut: &[u8; 512]| {
        for y in 1..height.saturating_sub(1) {
            for x in 1..width.saturating_sub(1) {
                let i = y * width + x;
                if source[i] == 0 {
                    target[i] = 0;
                    continue;
                }
                let index = ((source[i - width - 1] == 255) as usize)
                    + ((source[i - width] == 255) as usize) * 8
                    + ((source[i - width + 1] == 255) as usize) * 64
                    + ((source[i - 1] == 255) as usize) * 2
                    + ((source[i] == 255) as usize) * 16
                    + ((source[i + 1] == 255) as usize) * 128
                    + ((source[i + width - 1] == 255) as usize) * 4
                    + ((source[i + width] == 255) as usize) * 32
                    + ((source[i + width + 1] == 255) as usize) * 256;
                target[i] = lut[index];
            }
        }
    };
    apply(edges, &mut temp, &LUT_THIN_1);
    apply(&temp, edges, &LUT_THIN_2);
}

/// Exécute Canny sur une image en niveaux de gris.
pub fn canny(image: &image::GrayImage, params: &Params) -> Result<EdgeMap> {
    params.validate()?;
    let (width, height) = (image.width(), image.height());
    if width < 3 || height < 3 {
        return Err(CctagError::InvalidImage(
            "image trop petite pour Canny".into(),
        ));
    }
    let w = width as usize;
    let h = height as usize;
    let dx_i = filter_9x9(image, &KERNEL_DX);
    let mut kernel_dy = KERNEL_DX;
    // Transposée du noyau dX.
    for row in 0..9 {
        for column in 0..9 {
            kernel_dy[row * 9 + column] = KERNEL_DX[column * 9 + row];
        }
    }
    let dy_i = filter_9x9(image, &kernel_dy);

    let low = (params.canny_thr_low * 256.0).floor() as i32;
    let high = (params.canny_thr_high * 256.0).floor() as i32;

    // Magnitude L2 (USE_INTEGER_REP), avec une colonne de padding de chaque côté.
    let stride = w + 2;
    let mut mag = vec![0i32; (h + 2) * stride];
    for y in 0..h {
        for x in 0..w {
            let i = y * w + x;
            let gx = dx_i[i] as f32;
            let gy = dy_i[i] as f32;
            mag[(y + 1) * stride + x + 1] = gx.hypot(gy).round_ties_even() as i32;
        }
    }

    // map : 1 = non-contour, 0 = faible candidat, 2 = contour fort.
    let map_stride = w + 2;
    let mut map = vec![1u8; (h + 2) * map_stride];
    for y in 0..h + 2 {
        map[y * map_stride] = 1;
        map[y * map_stride + w + 1] = 1;
    }

    let mut stack: Vec<usize> = Vec::new();
    for y in 0..h {
        let mag_row = (y + 1) * stride + 1;
        let map_row = (y + 1) * map_stride + 1;
        let mut previous_flag = false;
        for x in 0..w {
            let gx = dx_i[y * w + x];
            let gy = dy_i[y * w + x];
            let sign = gx ^ gy;
            let m = mag[mag_row + x];
            let ax = gx.unsigned_abs() as i32;
            let ay = gy.unsigned_abs() as i32;
            if m > low {
                let tg22x = ax * TG22;
                let tg67x = tg22x + ((ax + ax) << CANNY_SHIFT);
                let ay_shifted = ay << CANNY_SHIFT;
                let local_max = if ay_shifted < tg22x {
                    m > mag[mag_row + x - 1] && m >= mag[mag_row + x + 1]
                } else if ay_shifted > tg67x {
                    m > mag[mag_row - stride + x] && m >= mag[mag_row + stride + x]
                } else {
                    let s = if sign < 0 { -1i32 } else { 1i32 };
                    let above = (mag_row as i32 - stride as i32 + x as i32 - s) as usize;
                    let below = (mag_row as i32 + stride as i32 + x as i32 + s) as usize;
                    m > mag[above] && m > mag[below]
                };
                if local_max {
                    let above = map_row - map_stride + x;
                    if m > high && !previous_flag && map[above] != 2 {
                        map[map_row + x] = 2;
                        stack.push(map_row + x);
                        previous_flag = true;
                    } else {
                        map[map_row + x] = 0;
                    }
                    continue;
                }
            }
            previous_flag = false;
            map[map_row + x] = 1;
        }
    }

    // Hystérésis : propagation sur les 8 voisins, ordre identique au C++.
    let mut head = 0usize;
    let neighbors: [i32; 8] = [
        -1,
        1,
        -(map_stride as i32) - 1,
        -(map_stride as i32),
        -(map_stride as i32) + 1,
        map_stride as i32 - 1,
        map_stride as i32,
        map_stride as i32 + 1,
    ];
    while head < stack.len() {
        let current = stack[head];
        head += 1;
        for offset in neighbors {
            let neighbor = (current as i32 + offset) as usize;
            if map[neighbor] == 0 {
                map[neighbor] = 2;
                stack.push(neighbor);
            }
        }
    }

    let mut edges = vec![0u8; w * h];
    for y in 0..h {
        for x in 0..w {
            edges[y * w + x] = if map[(y + 1) * map_stride + x + 1] == 2 {
                255
            } else {
                0
            };
        }
    }
    thin(&mut edges, w, h);

    let mut strong = vec![false; w * h];
    let weak = vec![false; w * h];
    for (i, &value) in edges.iter().enumerate() {
        strong[i] = value == 255;
    }
    let mut magnitude = vec![0.0f32; w * h];
    for y in 0..h {
        for x in 0..w {
            magnitude[y * w + x] = mag[(y + 1) * stride + x + 1] as f32;
        }
    }

    Ok(EdgeMap {
        width,
        height,
        strong,
        weak,
        dx: dx_i.into_iter().map(|v| v as f32).collect(),
        dy: dy_i.into_iter().map(|v| v as f32).collect(),
        magnitude,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn step_image() -> image::GrayImage {
        let mut img = image::GrayImage::new(32, 16);
        for y in 0..16 {
            for x in 0..32 {
                img.put_pixel(x, y, image::Luma([if x < 16 { 0 } else { 255 }]));
            }
        }
        img
    }

    #[test]
    fn detects_a_vertical_step() {
        let edges = canny(&step_image(), &Params::default()).unwrap();
        assert!(edges.count() >= 16);
        for y in 2..14 {
            assert!(edges.is_edge(15, y) || edges.is_edge(16, y));
        }
    }

    #[test]
    fn blank_image_has_no_edges() {
        let img = image::GrayImage::from_pixel(32, 32, image::Luma([100]));
        assert_eq!(canny(&img, &Params::default()).unwrap().count(), 0);
    }

    #[test]
    fn deterministic() {
        let img = step_image();
        let a = canny(&img, &Params::default()).unwrap();
        let b = canny(&img, &Params::default()).unwrap();
        assert_eq!(a.strong, b.strong);
        assert_eq!(a.dx, b.dx);
    }

    #[test]
    fn kernel_is_transposed_for_y() {
        let mut dy = KERNEL_DX;
        for row in 0..9 {
            for column in 0..9 {
                dy[row * 9 + column] = KERNEL_DX[column * 9 + row];
            }
        }
        assert!((dy[1] - KERNEL_DX[9]).abs() < f32::EPSILON);
    }
}
