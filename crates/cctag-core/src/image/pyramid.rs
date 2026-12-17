//! Pyramide d'images (S1). Traitement du niveau grossier au niveau fin.

use image::GrayImage;

use crate::error::{CctagError, Result};
use crate::params::Params;

/// Réduction par 2 avec interpolation bilinéaire OpenCV `INTER_LINEAR`.
///
/// Pour une sortie `(x, y)`, OpenCV échantillonne l'entrée en `(2x + 0.5,
/// 2y + 0.5)`, soit quatre voisins pondérés 0.25 (ADR-0014).
fn downsample_2(source: &GrayImage) -> GrayImage {
    let width = (source.width() / 2).max(1);
    let height = (source.height() / 2).max(1);
    let mut output = GrayImage::new(width, height);
    for y in 0..height {
        for x in 0..width {
            let sx = (2 * x) as i32;
            let sy = (2 * y) as i32;
            let at = |xx: i32, yy: i32| -> f32 {
                let cx = xx.clamp(0, source.width() as i32 - 1) as u32;
                let cy = yy.clamp(0, source.height() as i32 - 1) as u32;
                source.get_pixel(cx, cy).0[0] as f32
            };
            let value = 0.25 * (at(sx, sy) + at(sx + 1, sy) + at(sx, sy + 1) + at(sx + 1, sy + 1));
            output.put_pixel(x, y, image::Luma([value.round_ties_even() as u8]));
        }
    }
    output
}

/// Un niveau de la pyramide.
#[derive(Clone, Debug)]
pub struct PyramidLevel {
    /// Image en niveaux de gris à ce niveau.
    pub image: GrayImage,
    /// Indice du niveau (0 = image d'origine).
    pub level: usize,
    /// Facteur d'échelle entre l'image d'origine et ce niveau (`2^level`).
    pub scale: f32,
}

/// Pyramide gaussienne. Construite une fois par détection.
#[derive(Clone, Debug)]
pub struct Pyramid {
    levels: Vec<PyramidLevel>,
}

impl Pyramid {
    /// Construit la pyramide. Le niveau 0 est une copie de l'image source.
    pub fn build(src: &GrayImage, params: &Params) -> Result<Self> {
        params.validate()?;
        if src.width() == 0 || src.height() == 0 {
            return Err(CctagError::InvalidImage("image vide".into()));
        }
        let count = params.number_of_multires_layers.max(1);
        let mut levels = Vec::with_capacity(count);
        levels.push(PyramidLevel {
            image: src.clone(),
            level: 0,
            scale: 1.0,
        });
        for level in 1..count {
            let previous = &levels[level - 1].image;
            let image = downsample_2(previous);
            levels.push(PyramidLevel {
                image,
                level,
                scale: 2.0f32.powi(level as i32),
            });
        }
        Ok(Self { levels })
    }

    /// Nombre de niveaux construits.
    #[inline]
    pub fn len(&self) -> usize {
        self.levels.len()
    }

    #[inline]
    pub fn is_empty(&self) -> bool {
        self.levels.is_empty()
    }

    /// Niveau `i` (panic si hors limites, usage interne).
    #[inline]
    pub fn level(&self, i: usize) -> &PyramidLevel {
        &self.levels[i]
    }

    #[inline]
    pub fn levels(&self) -> &[PyramidLevel] {
        &self.levels
    }

    /// Niveaux réellement traités selon les paramètres.
    pub fn processed_levels(&self, params: &Params) -> &[PyramidLevel] {
        let n = params
            .number_of_processed_multires_layers
            .min(self.levels.len());
        &self.levels[..n]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dimensions_and_scales() {
        let img = GrayImage::new(64, 48);
        let params = Params::default();
        let pyramid = Pyramid::build(&img, &params).unwrap();
        assert_eq!(pyramid.len(), 4);
        assert_eq!(
            (
                pyramid.level(0).image.width(),
                pyramid.level(0).image.height()
            ),
            (64, 48)
        );
        assert_eq!(
            (
                pyramid.level(1).image.width(),
                pyramid.level(1).image.height()
            ),
            (32, 24)
        );
        assert_eq!(
            (
                pyramid.level(3).image.width(),
                pyramid.level(3).image.height()
            ),
            (8, 6)
        );
        assert_eq!(pyramid.level(3).scale, 8.0);
    }

    #[test]
    fn level_zero_is_the_source() {
        let mut img = GrayImage::new(8, 8);
        img.put_pixel(3, 4, image::Luma([200]));
        let pyramid = Pyramid::build(&img, &Params::default()).unwrap();
        assert_eq!(pyramid.level(0).image.get_pixel(3, 4), img.get_pixel(3, 4));
    }

    #[test]
    fn rejects_empty() {
        assert!(Pyramid::build(&GrayImage::new(0, 0), &Params::default()).is_err());
    }
}
