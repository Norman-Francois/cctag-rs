//! Pyramide d'images (S1). Traitement du niveau grossier au niveau fin.

use image::imageops::{resize, FilterType};
use image::GrayImage;

use crate::error::{CctagError, Result};
use crate::params::Params;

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
            let width = (previous.width() / 2).max(1);
            let height = (previous.height() / 2).max(1);
            let image = resize(previous, width, height, FilterType::Gaussian);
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
