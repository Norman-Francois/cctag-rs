//! Détection de contours fidèle à CCTag (S2).
//!
//! Port exact de `cvRecodedCanny` et de `thin` : noyau gaussien 9x9,
//! gradient L2 entier, NMS OpenCV, hystérésis et LUT de thinning (ADR-0014).

use self::canny_tables::{KERNEL_D_1D, KERNEL_G_1D, LUT_THIN_1, LUT_THIN_2};
use crate::error::{CctagError, Result};
use crate::params::Params;
use crate::Point2;

#[path = "canny_tables.rs"]
mod canny_tables;

const CANNY_SHIFT: i32 = 15;
#[allow(clippy::excessive_precision)]
const TG22: i32 =
    ((0.4142135623730950488016887242097f64 * (1i64 << CANNY_SHIFT) as f64) + 0.5f64) as i32;

/// Résultat de Canny : carte binaire et gradients par pixel.
#[derive(Clone, Debug)]
pub struct EdgeMap {
    /// Image width in pixels.
    pub width: u32,
    /// Image height in pixels.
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

    /// Returns `true` if pixel `(x, y)` is a strong or connected weak edge pixel.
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

    /// Total number of edge pixels (strong or weak).
    pub fn count(&self) -> usize {
        self.strong
            .iter()
            .zip(&self.weak)
            .filter(|(s, w)| **s || **w)
            .count()
    }
}

/// Gradients 9x9 dérivés de gaussienne via factorisation séparable de rang 1.
///
/// Exploite `KERNEL_DX[r][c] = G[r] * D[c]` et `KERNEL_DY = KERNEL_DX^T` en
/// deux passes 1D `f32` par bandes de `STRIP_H` lignes (mémoire bornée même sur
/// des images 24+ MP). Chaque pixel suit exactement le même ordre d'addition
/// en séquentiel et en parallèle, garantissant le déterminisme bit à bit.
fn gradients_separable_9x9(image: &image::GrayImage, parallel: bool) -> (Vec<i16>, Vec<i16>) {
    const STRIP_H: usize = 64;

    let w = image.width() as usize;
    let h = image.height() as usize;
    let raw = image.as_raw();

    let [g0, g1, g2, g3, g4] = KERNEL_G_1D;
    let [d1, d2, d3, d4] = KERNEL_D_1D;

    let compute_strip = |strip_idx: usize, dx_strip: &mut [i16], dy_strip: &mut [i16]| {
        let y0 = strip_idx * STRIP_H;
        let strip_rows = dx_strip.len() / w;
        let buf_rows = strip_rows + 8;
        let mut h_g = vec![0.0f32; buf_rows * w];
        let mut h_d = vec![0.0f32; buf_rows * w];

        // Passe 1 : filtrage horizontal (G et D en une seule lecture source).
        for r in 0..buf_rows {
            let src_y = (y0 as isize + r as isize - 4).clamp(0, h as isize - 1) as usize;
            let src_row = &raw[src_y * w..(src_y + 1) * w];
            let dst_g = &mut h_g[r * w..(r + 1) * w];
            let dst_d = &mut h_d[r * w..(r + 1) * w];

            if w > 8 {
                for x in 0usize..4 {
                    let xl = |k: usize| src_row[x.saturating_sub(k)] as f32;
                    let xr = |k: usize| src_row[(x + k).min(w - 1)] as f32;
                    let c = src_row[x] as f32;
                    dst_g[x] = g0 * c
                        + g1 * (xl(1) + xr(1))
                        + g2 * (xl(2) + xr(2))
                        + g3 * (xl(3) + xr(3))
                        + g4 * (xl(4) + xr(4));
                    dst_d[x] = d1 * (xr(1) - xl(1))
                        + d2 * (xr(2) - xl(2))
                        + d3 * (xr(3) - xl(3))
                        + d4 * (xr(4) - xl(4));
                }
                for x in 4..(w - 4) {
                    let c = src_row[x] as f32;
                    let l1 = src_row[x - 1] as f32;
                    let r1 = src_row[x + 1] as f32;
                    let l2 = src_row[x - 2] as f32;
                    let r2 = src_row[x + 2] as f32;
                    let l3 = src_row[x - 3] as f32;
                    let r3 = src_row[x + 3] as f32;
                    let l4 = src_row[x - 4] as f32;
                    let r4 = src_row[x + 4] as f32;
                    dst_g[x] =
                        g0 * c + g1 * (l1 + r1) + g2 * (l2 + r2) + g3 * (l3 + r3) + g4 * (l4 + r4);
                    dst_d[x] = d1 * (r1 - l1) + d2 * (r2 - l2) + d3 * (r3 - l3) + d4 * (r4 - l4);
                }
                for x in (w - 4)..w {
                    let xl = |k: usize| src_row[x.saturating_sub(k)] as f32;
                    let xr = |k: usize| src_row[(x + k).min(w - 1)] as f32;
                    let c = src_row[x] as f32;
                    dst_g[x] = g0 * c
                        + g1 * (xl(1) + xr(1))
                        + g2 * (xl(2) + xr(2))
                        + g3 * (xl(3) + xr(3))
                        + g4 * (xl(4) + xr(4));
                    dst_d[x] = d1 * (xr(1) - xl(1))
                        + d2 * (xr(2) - xl(2))
                        + d3 * (xr(3) - xl(3))
                        + d4 * (xr(4) - xl(4));
                }
            } else {
                for x in 0..w {
                    let xl = |k: usize| src_row[x.saturating_sub(k)] as f32;
                    let xr = |k: usize| src_row[(x + k).min(w - 1)] as f32;
                    let c = src_row[x] as f32;
                    dst_g[x] = g0 * c
                        + g1 * (xl(1) + xr(1))
                        + g2 * (xl(2) + xr(2))
                        + g3 * (xl(3) + xr(3))
                        + g4 * (xl(4) + xr(4));
                    dst_d[x] = d1 * (xr(1) - xl(1))
                        + d2 * (xr(2) - xl(2))
                        + d3 * (xr(3) - xl(3))
                        + d4 * (xr(4) - xl(4));
                }
            }
        }

        // Passe 2 : filtrage vertical (G sur h_d pour dx, D sur h_g pour dy).
        for dy_off in 0..strip_rows {
            let r = dy_off + 4;
            let row_dx = &mut dx_strip[dy_off * w..(dy_off + 1) * w];
            let row_dy = &mut dy_strip[dy_off * w..(dy_off + 1) * w];

            let hd_c = &h_d[r * w..(r + 1) * w];
            let hd_m1 = &h_d[(r - 1) * w..r * w];
            let hd_p1 = &h_d[(r + 1) * w..(r + 2) * w];
            let hd_m2 = &h_d[(r - 2) * w..(r - 1) * w];
            let hd_p2 = &h_d[(r + 2) * w..(r + 3) * w];
            let hd_m3 = &h_d[(r - 3) * w..(r - 2) * w];
            let hd_p3 = &h_d[(r + 3) * w..(r + 4) * w];
            let hd_m4 = &h_d[(r - 4) * w..(r - 3) * w];
            let hd_p4 = &h_d[(r + 4) * w..(r + 5) * w];

            let hg_m1 = &h_g[(r - 1) * w..r * w];
            let hg_p1 = &h_g[(r + 1) * w..(r + 2) * w];
            let hg_m2 = &h_g[(r - 2) * w..(r - 1) * w];
            let hg_p2 = &h_g[(r + 2) * w..(r + 3) * w];
            let hg_m3 = &h_g[(r - 3) * w..(r - 2) * w];
            let hg_p3 = &h_g[(r + 3) * w..(r + 4) * w];
            let hg_m4 = &h_g[(r - 4) * w..(r - 3) * w];
            let hg_p4 = &h_g[(r + 4) * w..(r + 5) * w];

            for x in 0..w {
                let dx_val = g0 * hd_c[x]
                    + g1 * (hd_m1[x] + hd_p1[x])
                    + g2 * (hd_m2[x] + hd_p2[x])
                    + g3 * (hd_m3[x] + hd_p3[x])
                    + g4 * (hd_m4[x] + hd_p4[x]);
                let dy_val = d1 * (hg_p1[x] - hg_m1[x])
                    + d2 * (hg_p2[x] - hg_m2[x])
                    + d3 * (hg_p3[x] - hg_m3[x])
                    + d4 * (hg_p4[x] - hg_m4[x]);
                row_dx[x] = dx_val
                    .round_ties_even()
                    .clamp(i16::MIN as f32, i16::MAX as f32) as i16;
                row_dy[x] = dy_val
                    .round_ties_even()
                    .clamp(i16::MIN as f32, i16::MAX as f32) as i16;
            }
        }
    };

    let mut dx = vec![0i16; w * h];
    let mut dy = vec![0i16; w * h];
    let chunk_len = STRIP_H * w;
    #[cfg(feature = "parallel")]
    if parallel {
        use rayon::prelude::*;
        dx.par_chunks_mut(chunk_len)
            .zip(dy.par_chunks_mut(chunk_len))
            .enumerate()
            .for_each(|(idx, (dx_strip, dy_strip))| compute_strip(idx, dx_strip, dy_strip));
        return (dx, dy);
    }
    let _ = parallel;
    for (idx, (dx_strip, dy_strip)) in dx
        .chunks_mut(chunk_len)
        .zip(dy.chunks_mut(chunk_len))
        .enumerate()
    {
        compute_strip(idx, dx_strip, dy_strip);
    }
    (dx, dy)
}

/// Deux passes de thinning par LUT, exactement comme `thin()` du C++.
fn thin(edges: &mut [u8], width: usize, height: usize, parallel: bool) {
    let mut temp = vec![0u8; edges.len()];
    let apply_row = |source: &[u8], y: usize, target_row: &mut [u8], lut: &[u8; 512]| {
        let row_off = y * width;
        for (x, dst) in target_row
            .iter_mut()
            .enumerate()
            .take(width.saturating_sub(1))
            .skip(1)
        {
            let i = row_off + x;
            if source[i] == 0 {
                *dst = 0;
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
            *dst = lut[index];
        }
    };

    let apply = |source: &[u8], target: &mut [u8], lut: &[u8; 512]| {
        if height <= 2 {
            return;
        }
        #[cfg(feature = "parallel")]
        if parallel {
            use rayon::prelude::*;
            target[width..(height - 1) * width]
                .par_chunks_mut(width)
                .enumerate()
                .for_each(|(idx, target_row)| apply_row(source, idx + 1, target_row, lut));
            return;
        }
        let _ = parallel;
        for (idx, target_row) in target[width..(height - 1) * width]
            .chunks_exact_mut(width)
            .enumerate()
        {
            apply_row(source, idx + 1, target_row, lut);
        }
    };
    apply(edges, &mut temp, &LUT_THIN_1);
    apply(&temp, edges, &LUT_THIN_2);
    if width == 0 || height == 0 {
        return;
    }
    edges[..width].fill(0);
    edges[(height - 1) * width..height * width].fill(0);
    for y in 1..height.saturating_sub(1) {
        edges[y * width] = 0;
        edges[y * width + width - 1] = 0;
    }
}

/// Exécute Canny sur une image en niveaux de gris.
pub fn canny(image: &image::GrayImage, params: &Params) -> Result<EdgeMap> {
    params.validate()?;
    let (width, height) = (image.width(), image.height());
    crate::validate_image_dimensions(width, height)?;
    if width < 3 || height < 3 {
        return Err(CctagError::InvalidImage(
            "image trop petite pour Canny".into(),
        ));
    }
    let w = width as usize;
    let h = height as usize;
    let parallel = params.use_parallel();
    let (dx_i, dy_i) = gradients_separable_9x9(image, parallel);

    let low = (params.canny_thr_low * 256.0).floor() as i32;
    let high = (params.canny_thr_high * 256.0).floor() as i32;

    // Magnitude L2 (USE_INTEGER_REP), avec une colonne de padding de chaque côté.
    let stride = w + 2;
    let mut mag = vec![0i32; (h + 2) * stride];
    {
        let fill_mag_row = |y: usize, mag_row: &mut [i32]| {
            let off = y * w;
            for x in 0..w {
                let gx = dx_i[off + x] as f32;
                let gy = dy_i[off + x] as f32;
                mag_row[x + 1] = gx.hypot(gy).round_ties_even() as i32;
            }
        };
        #[cfg(feature = "parallel")]
        if parallel {
            use rayon::prelude::*;
            mag[stride..(h + 1) * stride]
                .par_chunks_mut(stride)
                .enumerate()
                .for_each(|(y, row)| fill_mag_row(y, row));
        } else {
            for (y, row) in mag[stride..(h + 1) * stride]
                .chunks_exact_mut(stride)
                .enumerate()
            {
                fill_mag_row(y, row);
            }
        }
        #[cfg(not(feature = "parallel"))]
        for (y, row) in mag[stride..(h + 1) * stride]
            .chunks_exact_mut(stride)
            .enumerate()
        {
            fill_mag_row(y, row);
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
    drop(map);
    drop(stack);
    thin(&mut edges, w, h, parallel);

    let weak = vec![false; w * h];
    let mut strong = vec![false; w * h];
    let mut magnitude = vec![0.0f32; w * h];

    #[cfg(feature = "parallel")]
    if parallel {
        use rayon::prelude::*;
        strong
            .par_iter_mut()
            .zip(edges.par_iter())
            .for_each(|(dst, &value)| *dst = value == 255);
        drop(edges);

        magnitude
            .par_chunks_mut(w)
            .enumerate()
            .for_each(|(y, row)| {
                let mag_off = (y + 1) * stride + 1;
                for (x, dst) in row.iter_mut().enumerate() {
                    *dst = mag[mag_off + x] as f32;
                }
            });
        drop(mag);

        let dx: Vec<f32> = dx_i.par_iter().map(|&v| v as f32).collect();
        drop(dx_i);
        let dy: Vec<f32> = dy_i.par_iter().map(|&v| v as f32).collect();
        drop(dy_i);

        return Ok(EdgeMap {
            width,
            height,
            strong,
            weak,
            dx,
            dy,
            magnitude,
        });
    }

    for (i, &value) in edges.iter().enumerate() {
        strong[i] = value == 255;
    }
    drop(edges);
    for y in 0..h {
        for x in 0..w {
            magnitude[y * w + x] = mag[(y + 1) * stride + x + 1] as f32;
        }
    }
    drop(mag);
    let dx: Vec<f32> = dx_i.into_iter().map(|v| v as f32).collect();
    let dy: Vec<f32> = dy_i.into_iter().map(|v| v as f32).collect();

    Ok(EdgeMap {
        width,
        height,
        strong,
        weak,
        dx,
        dy,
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
        // 16 rows minus the 1px zeroed top/bottom borders => 14 interior rows.
        assert!(edges.count() >= 14);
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
        use self::canny_tables::KERNEL_DX;
        let mut dy = KERNEL_DX;
        for row in 0..9 {
            for column in 0..9 {
                dy[row * 9 + column] = KERNEL_DX[column * 9 + row];
            }
        }
        assert!((dy[1] - KERNEL_DX[9]).abs() < f32::EPSILON);
    }

    #[test]
    fn separable_factors_reconstruct_kernel_dx() {
        use self::canny_tables::KERNEL_DX;
        let g = |offset: isize| KERNEL_G_1D[offset.unsigned_abs()];
        let d = |offset: isize| match offset.cmp(&0) {
            std::cmp::Ordering::Less => -KERNEL_D_1D[offset.unsigned_abs() - 1],
            std::cmp::Ordering::Equal => 0.0,
            std::cmp::Ordering::Greater => KERNEL_D_1D[offset.unsigned_abs() - 1],
        };
        for r in 0..9 {
            for c in 0..9 {
                let reconstructed = g(r as isize - 4) * d(c as isize - 4);
                let expected = KERNEL_DX[r * 9 + c];
                assert!(
                    (reconstructed - expected).abs() < 1e-7,
                    "mismatch at ({r}, {c}): {reconstructed} vs {expected}"
                );
            }
        }
    }

    fn reference_filter_9x9(image: &image::GrayImage, kernel: &[f32; 81]) -> Vec<i16> {
        let w = image.width() as usize;
        let h = image.height() as usize;
        let width = w as i32;
        let height = h as i32;
        let raw = image.as_raw();
        let mut out = vec![0i16; w * h];
        for y in 0..height {
            for x in 0..width {
                let mut sum = 0.0f32;
                for ky in -4i32..=4 {
                    for kx in -4i32..=4 {
                        let weight = kernel[((ky + 4) * 9 + (kx + 4)) as usize];
                        if weight != 0.0 {
                            let cx = (x + kx).clamp(0, width - 1) as usize;
                            let cy = (y + ky).clamp(0, height - 1) as usize;
                            sum += weight * raw[cy * w + cx] as f32;
                        }
                    }
                }
                out[y as usize * w + x as usize] =
                    sum.round_ties_even()
                        .clamp(i16::MIN as f32, i16::MAX as f32) as i16;
            }
        }
        out
    }

    #[test]
    fn separable_gradients_match_direct_reference() {
        use self::canny_tables::KERNEL_DX;
        let mut kernel_dy = KERNEL_DX;
        for row in 0..9 {
            for column in 0..9 {
                kernel_dy[row * 9 + column] = KERNEL_DX[column * 9 + row];
            }
        }

        for (w, h) in [(3u32, 3u32), (8, 8), (64, 64), (73, 137)] {
            let mut img = image::GrayImage::new(w, h);
            for y in 0..h {
                for x in 0..w {
                    let v = if ((x / 4) + (y / 4)) % 2 == 0 {
                        (x.wrapping_mul(17) ^ y.wrapping_mul(31)) as u8
                    } else {
                        255u8.wrapping_sub((x.wrapping_mul(13) + y.wrapping_mul(7)) as u8)
                    };
                    img.put_pixel(x, y, image::Luma([v]));
                }
            }
            let ref_dx = reference_filter_9x9(&img, &KERNEL_DX);
            let ref_dy = reference_filter_9x9(&img, &kernel_dy);
            let (sep_dx_seq, sep_dy_seq) = gradients_separable_9x9(&img, false);
            let (sep_dx_par, sep_dy_par) = gradients_separable_9x9(&img, true);

            assert_eq!(sep_dx_seq, sep_dx_par, "dx seq/par mismatch for {w}x{h}");
            assert_eq!(sep_dy_seq, sep_dy_par, "dy seq/par mismatch for {w}x{h}");

            for i in 0..ref_dx.len() {
                assert!(
                    (sep_dx_seq[i] as i32 - ref_dx[i] as i32).abs() <= 1,
                    "dx diff > 1 at {i} for {w}x{h}: {} vs {}",
                    sep_dx_seq[i],
                    ref_dx[i]
                );
                assert!(
                    (sep_dy_seq[i] as i32 - ref_dy[i] as i32).abs() <= 1,
                    "dy diff > 1 at {i} for {w}x{h}: {} vs {}",
                    sep_dy_seq[i],
                    ref_dy[i]
                );
            }
        }
    }

    #[test]
    fn thin_zeros_one_pixel_border() {
        for parallel in [false, true] {
            let (w, h) = (5usize, 5usize);
            let mut edges = vec![255u8; w * h];
            thin(&mut edges, w, h, parallel);
            for x in 0..w {
                assert_eq!(edges[x], 0, "top border pixel ({x}, 0) not zeroed");
                assert_eq!(
                    edges[(h - 1) * w + x],
                    0,
                    "bottom border pixel ({x}, {}) not zeroed",
                    h - 1
                );
            }
            for y in 0..h {
                assert_eq!(edges[y * w], 0, "left border pixel (0, {y}) not zeroed");
                assert_eq!(
                    edges[y * w + w - 1],
                    0,
                    "right border pixel ({}, {y}) not zeroed",
                    w - 1
                );
            }
        }
    }
}
