//! Pyramide d'images (S1). Traitement du niveau grossier au niveau fin.

use image::GrayImage;

use crate::error::Result;
use crate::params::Params;

/// Réduction par 2 avec interpolation bilinéaire OpenCV `INTER_LINEAR`.
fn downsample_2(source: &GrayImage, parallel: bool) -> GrayImage {
    let sw = source.width() as usize;
    let sh = source.height() as usize;
    let width = (source.width() / 2).max(1);
    let height = (source.height() / 2).max(1);
    let w = width as usize;
    let h = height as usize;
    let scale_x = sw as f64 / w as f64;
    let scale_y = sh as f64 / h as f64;
    let src = source.as_raw();

    let fx_table: Vec<(usize, usize, f64)> = (0..w)
        .map(|x| {
            let mut fx = (x as f64 + 0.5) * scale_x - 0.5;
            let mut sx = fx.floor() as i32;
            fx -= sx as f64;
            if sx < 0 {
                fx = 0.0;
                sx = 0;
            }
            if sx >= sw as i32 - 1 {
                fx = 0.0;
                sx = sw as i32 - 1;
            }
            let sx0 = sx as usize;
            let sx1 = (sx0 + 1).min(sw - 1);
            (sx0, sx1, fx)
        })
        .collect();

    let compute_row = |y: usize, row_out: &mut [u8]| {
        let mut fy = (y as f64 + 0.5) * scale_y - 0.5;
        let mut sy = fy.floor() as i32;
        fy -= sy as f64;
        if sy < 0 {
            fy = 0.0;
            sy = 0;
        }
        if sy >= sh as i32 - 1 {
            fy = 0.0;
            sy = sh as i32 - 1;
        }
        let sy0 = sy as usize;
        let sy1 = (sy0 + 1).min(sh - 1);
        let row0 = &src[sy0 * sw..(sy0 + 1) * sw];
        let row1 = &src[sy1 * sw..(sy1 + 1) * sw];
        let one_minus_fy = 1.0 - fy;
        for (out_px, &(sx0, sx1, fx)) in row_out.iter_mut().zip(&fx_table) {
            let one_minus_fx = 1.0 - fx;
            let top = row0[sx0] as f64 * one_minus_fx + row0[sx1] as f64 * fx;
            let bot = row1[sx0] as f64 * one_minus_fx + row1[sx1] as f64 * fx;
            let value = top * one_minus_fy + bot * fy;
            *out_px = value.round_ties_even().clamp(0.0, 255.0) as u8;
        }
    };

    let mut out = vec![0u8; w * h];
    #[cfg(feature = "parallel")]
    if parallel {
        use rayon::prelude::*;
        out.par_chunks_mut(w)
            .enumerate()
            .for_each(|(y, row)| compute_row(y, row));
        return GrayImage::from_raw(width, height, out).expect("taille tampon pyramide valide");
    }
    let _ = parallel;
    for (y, row) in out.chunks_exact_mut(w).enumerate() {
        compute_row(y, row);
    }
    GrayImage::from_raw(width, height, out).expect("taille tampon pyramide valide")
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
        crate::validate_image_dimensions(src.width(), src.height())?;
        let parallel = params.use_parallel();
        let count = params.number_of_multires_layers.max(1);
        let mut levels = Vec::with_capacity(count);
        levels.push(PyramidLevel {
            image: src.clone(),
            level: 0,
            scale: 1.0,
        });
        for level in 1..count {
            let previous = &levels[level - 1].image;
            let image = downsample_2(previous, parallel);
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

    /// Returns `true` if the pyramid contains no levels.
    #[inline]
    pub fn is_empty(&self) -> bool {
        self.levels.is_empty()
    }

    /// Niveau `i` (panic si hors limites, usage interne).
    #[inline]
    pub fn level(&self, i: usize) -> &PyramidLevel {
        &self.levels[i]
    }

    /// Returns all constructed pyramid levels from finest (`0`) to coarsest.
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
