//! Détection de contours recomposée à partir de primitives Rust (S2, ADR-0006).
//!
//! Étapes : lissage gaussien, Sobel directionnel, suppression de non-maximum,
//! hystérésis déterministe. Aucune dépendance OpenCV.

use image::GrayImage;
use imageproc::filter::gaussian_blur_f32;

use crate::error::{CctagError, Result};
use crate::params::Params;
use crate::Point2;

/// Résultat de Canny : carte binaire et gradients par pixel.
#[derive(Clone, Debug)]
pub struct EdgeMap {
    pub width: u32,
    pub height: u32,
    /// Pixels au-dessus du seuil haut.
    pub strong: Vec<bool>,
    /// Pixels entre les deux seuils, connectés à un pixel fort.
    pub weak: Vec<bool>,
    /// Gradient x (Sobel sur image lissée).
    pub dx: Vec<f32>,
    /// Gradient y.
    pub dy: Vec<f32>,
    /// Magnitude `hypot(dx, dy)`.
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

    /// Nombre total de pixels de contour.
    pub fn count(&self) -> usize {
        self.strong
            .iter()
            .zip(&self.weak)
            .filter(|(s, w)| **s || **w)
            .count()
    }
}

/// Exécute Canny sur une image en niveaux de gris.
pub fn canny(image: &GrayImage, params: &Params) -> Result<EdgeMap> {
    params.validate()?;
    let (width, height) = (image.width(), image.height());
    if width < 3 || height < 3 {
        return Err(CctagError::InvalidImage(
            "image trop petite pour Canny".into(),
        ));
    }
    let n = width as usize * height as usize;
    let blurred = gaussian_blur_f32(image, 1.0);

    let mut dx = vec![0.0f32; n];
    let mut dy = vec![0.0f32; n];
    let mut magnitude = vec![0.0f32; n];
    let at = |img: &GrayImage, x: u32, y: u32| -> f32 { img.get_pixel(x, y).0[0] as f32 };

    for y in 1..height - 1 {
        for x in 1..width - 1 {
            let tl = at(&blurred, x - 1, y - 1);
            let tc = at(&blurred, x, y - 1);
            let tr = at(&blurred, x + 1, y - 1);
            let ml = at(&blurred, x - 1, y);
            let mr = at(&blurred, x + 1, y);
            let bl = at(&blurred, x - 1, y + 1);
            let bc = at(&blurred, x, y + 1);
            let br = at(&blurred, x + 1, y + 1);

            let gx = (tr + 2.0 * mr + br) - (tl + 2.0 * ml + bl);
            let gy = (bl + 2.0 * bc + br) - (tl + 2.0 * tc + tr);
            let i = y as usize * width as usize + x as usize;
            dx[i] = gx;
            dy[i] = gy;
            magnitude[i] = gx.hypot(gy);
        }
    }

    let max_magnitude = magnitude.iter().copied().fold(0.0f32, f32::max);
    if max_magnitude <= f32::EPSILON {
        return Ok(EdgeMap {
            width,
            height,
            strong: vec![false; n],
            weak: vec![false; n],
            dx,
            dy,
            magnitude,
        });
    }
    // Seuils normalisés : les paramètres de CCTag sont des fractions du gradient max.
    let high = max_magnitude * params.canny_thr_high;
    let low = max_magnitude * params.canny_thr_low;

    // Suppression de non-maximum : on compare avec les deux voisins dans la direction
    // du gradient (quantifiée en 4 directions).
    let mut candidates = vec![false; n];
    for y in 1..height - 1 {
        for x in 1..width - 1 {
            let i = y as usize * width as usize + x as usize;
            let mag = magnitude[i];
            if mag < low {
                continue;
            }
            let angle = dy[i].atan2(dx[i]).abs();
            let dir =
                ((angle + std::f32::consts::FRAC_PI_8) / std::f32::consts::FRAC_PI_4) as usize % 4;
            let (a, b) = match dir {
                0 => ((x + 1, y), (x - 1, y)),
                1 => ((x + 1, y + 1), (x - 1, y - 1)),
                2 => ((x, y + 1), (x, y - 1)),
                _ => ((x + 1, y - 1), (x - 1, y + 1)),
            };
            let ma = magnitude[a.1 as usize * width as usize + a.0 as usize];
            let mb = magnitude[b.1 as usize * width as usize + b.0 as usize];
            if mag >= ma && mag >= mb {
                candidates[i] = true;
            }
        }
    }

    let mut strong = vec![false; n];
    let mut weak = vec![false; n];
    let mut queue = Vec::new();
    for (i, &keep) in candidates.iter().enumerate() {
        if !keep {
            continue;
        }
        if magnitude[i] >= high {
            strong[i] = true;
            queue.push(i);
        } else {
            weak[i] = true;
        }
    }

    // Hystérésis : propagation déterministe par file d'attente, dans l'ordre des indices.
    let mut head = 0usize;
    while head < queue.len() {
        let i = queue[head];
        head += 1;
        let y = (i / width as usize) as u32;
        let x = (i % width as usize) as u32;
        for dyi in -1i32..=1 {
            for dxi in -1i32..=1 {
                if dxi == 0 && dyi == 0 {
                    continue;
                }
                let nx = x as i32 + dxi;
                let ny = y as i32 + dyi;
                if nx < 0 || ny < 0 || nx >= width as i32 || ny >= height as i32 {
                    continue;
                }
                let j = ny as usize * width as usize + nx as usize;
                if weak[j] {
                    weak[j] = false;
                    strong[j] = true;
                    queue.push(j);
                }
            }
        }
    }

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

    fn step_image() -> GrayImage {
        let mut img = GrayImage::new(32, 16);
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
        let img = GrayImage::from_pixel(32, 32, image::Luma([100]));
        let edges = canny(&img, &Params::default()).unwrap();
        assert_eq!(edges.count(), 0);
    }

    #[test]
    fn deterministic() {
        let img = step_image();
        let a = canny(&img, &Params::default()).unwrap();
        let b = canny(&img, &Params::default()).unwrap();
        assert_eq!(a.strong, b.strong);
        assert_eq!(a.weak, b.weak);
    }
}
