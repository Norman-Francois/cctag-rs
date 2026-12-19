//! # CCTag Rust (`cctag-core`)
//!
//! Portage **100 % Rust**, déterministe et parallélisé d'[`alicevision/CCTag`](https://github.com/alicevision/CCTag)
//! — détecteur et identificateur de marqueurs fiduciaires circulaires concentriques
//! (Calvet et al., CVPR 2016) pour la photogrammétrie, la robotique et la métrologie.
//!
//! - **Zéro dépendance C++** : ni OpenCV, ni Eigen, ni Boost, ni CUDA requis.
//! - **Déterministe bit à bit** : sorties identiques quel que soit le nombre de threads
//!   ([`Params::num_threads`]), avec réduction ordonnée sous `rayon`.
//! - **Maîtrise RAM sur 24+ MP** : grille compacte `4 o/px`, traitement niveau par niveau sans
//!   clones redondants et paquets bornés par [`Params::max_concurrent_images`].
//! - **API plate prête FFI** : aucun générique, trait ou lifetime dans les signatures publiques.
//!
//! ## Documentation et guides complets (format web)
//!
//! Parcourez le manuel complet intégré dans [`guides`] :
//! - [`guides::utilisateur`] : marqueurs 3/4 couronnes, bonnes pratiques terrain, manuel CLI, recettes, RAM/CPU ;
//! - [`guides::api_rust`] : intégration Rust, batch, banques personnalisées, ellipses, homographie, FFI ;
//! - [`guides::parametres`] : les 33 champs de [`Params`], règles de validation et profils ;
//! - [`guides::algorithme`] : pipeline mathématique S1–S7, conventions et déterminisme Rayon ;
//! - [`guides::architecture`] : couches, validation oracle C++ et benchmarks mesurés.
//!
//! ## Exemple rapide
//!
//! ```rust
//! use cctag_core::{detect, DetectionStatus, Params};
//! use image::{GrayImage, Luma};
//!
//! // Image de test minimale (une image réelle contient des marqueurs 3 ou 4 couronnes).
//! let img = GrayImage::from_pixel(64, 64, Luma([255]));
//! let params = Params {
//!     n_crowns: 3,
//!     num_threads: Some(1), // ou None pour utiliser tous les cœurs
//!     ..Params::default()
//! };
//!
//! let markers = detect(&img, &params)?;
//! let reliable_count = markers
//!     .iter()
//!     .filter(|m| m.status == DetectionStatus::Reliable)
//!     .count();
//! assert_eq!(reliable_count, 0);
//! # Ok::<(), cctag_core::CctagError>(())
//! ```
//!
//! ## Features Cargo
//!
//! - **`parallel`** *(activée par défaut)* : parallélisme CPU intra-image et batch via `rayon`.
//!   Désactivez-la avec `default-features = false` pour compiler sans `rayon`.
//! - **`serde`** *(activée par défaut)* : dérives `Serialize` / `Deserialize` sur les types publics.
//! - **`image-io`** *(activée par défaut)* : active les codecs PNG/JPEG/TIFF/BMP et `detect_file`.
//! - **`overlay`** : helpers de rendu graphique sur images/tampons bruts.
//! - **`internals`** : expose les modules internes `imaging`, `detection` et `identify`.

#![forbid(unsafe_code)]

pub mod bank;
pub mod error;
pub mod generator;
pub mod geom;
#[cfg(doc)]
pub mod guides;
#[cfg(feature = "overlay")]
pub mod overlay;
mod parallel;
pub mod params;

/// Couche image (le nom `imaging` évite un conflit avec la crate `image`).
#[cfg(feature = "internals")]
#[path = "image/mod.rs"]
pub mod imaging;
#[cfg(not(feature = "internals"))]
#[allow(unused_imports, dead_code)]
#[path = "image/mod.rs"]
pub(crate) mod imaging;

#[cfg(feature = "internals")]
#[path = "detect/mod.rs"]
pub mod detection;
#[cfg(not(feature = "internals"))]
#[allow(unused_imports, dead_code)]
#[path = "detect/mod.rs"]
pub(crate) mod detection;

#[cfg(feature = "internals")]
#[path = "identify/mod.rs"]
pub mod identify;
#[cfg(not(feature = "internals"))]
#[allow(unused_imports, dead_code)]
#[path = "identify/mod.rs"]
pub(crate) mod identify;

pub use bank::{MarkerBank, MAX_IDENTIFICATION_DISTANCE};
pub use error::{CctagError, Result};
pub use generator::{
    render_marker_gray, render_marker_gray_with_cross, render_marker_svg,
    render_marker_svg_with_cross,
};
pub use geom::{EdgeId, EdgePoint, Ellipse, Point2};
pub use params::Params;

#[cfg(feature = "serde")]
use serde::Serialize;

/// Type scalaire utilisé dans tout le pipeline (ADR-0003).
pub type Scalar = f32;

/// Statut d'un marqueur détecté (ADR-0009).
#[non_exhaustive]
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize))]
pub enum DetectionStatus {
    /// Identification fiable : seul cas considéré comme valide par CCTag.
    Reliable,
    /// Localisé mais non identifié.
    Unidentified,
    /// Aucune coupe selectable lors de l'identification.
    NoSelectedCuts,
    /// Rejeté par les contrôles géométriques.
    Rejected,
}

/// Marqueur détecté : API publique plate, sans lifetime ni generic (ADR-0001).
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize))]
pub struct DetectedMarker {
    /// Identifiant 0-based issu de la banque (`0..31` pour 3 couronnes, `0..127` pour 4),
    /// identique à `CCTag::id()` dans l'implémentation C++.
    pub id: Option<usize>,
    /// Centre image estimé.
    pub center: Point2,
    /// Ellipses concentriques, de la plus interne à la plus externe.
    pub ellipses: Vec<Ellipse>,
    /// Homographie image → plan du marqueur, ligne par ligne (row-major).
    pub homography: [f32; 9],
    /// Indice du niveau de pyramide où le marqueur a été détecté.
    pub pyramid_level: usize,
    /// Facteur d'échelle entre ce niveau et l'image d'origine.
    pub scale: f32,
    /// Qualité du marqueur : `1.0 / residual` (avec `residual >= 1e-6`) lorsque
    /// l'identification est exécutée (`do_identification == true`), ou
    /// `scale * sum(normGradient)` en mode localisation seule (`do_identification == false`).
    pub quality: f32,
    pub status: DetectionStatus,
}

impl DetectedMarker {
    /// Vrai si le marqueur a été identifié de façon fiable (`DetectionStatus::Reliable`).
    #[inline]
    pub fn is_reliable(&self) -> bool {
        self.status == DetectionStatus::Reliable
    }

    /// Ellipse la plus externe (cercle frontière de référence).
    #[inline]
    pub fn outer_ellipse(&self) -> Option<&Ellipse> {
        self.ellipses.last()
    }

    /// Ellipse la plus interne détectée ou rétro-projetée.
    #[inline]
    pub fn inner_ellipse(&self) -> Option<&Ellipse> {
        self.ellipses.first()
    }

    /// Projette un point image `(x, y)` (pixels) dans le plan normalisé du marqueur
    /// (où l'ellipse externe devient le cercle unité centré en `(0, 0)`).
    pub fn image_to_plane(&self, p: Point2) -> Option<Point2> {
        let h = &self.homography;
        let x = h[0] * p.x + h[1] * p.y + h[2];
        let y = h[3] * p.x + h[4] * p.y + h[5];
        let w = h[6] * p.x + h[7] * p.y + h[8];
        if !w.is_finite() || w.abs() <= f32::EPSILON {
            None
        } else {
            Some(Point2::new(x / w, y / w))
        }
    }

    /// Projette un point du plan du marqueur vers les coordonnées image (pixels).
    pub fn plane_to_image(&self, p: Point2) -> Option<Point2> {
        let h = nalgebra::Matrix3::from_row_slice(&self.homography);
        let inv = h.try_inverse()?;
        let x = inv[(0, 0)] * p.x + inv[(0, 1)] * p.y + inv[(0, 2)];
        let y = inv[(1, 0)] * p.x + inv[(1, 1)] * p.y + inv[(1, 2)];
        let w = inv[(2, 0)] * p.x + inv[(2, 1)] * p.y + inv[(2, 2)];
        if !w.is_finite() || w.abs() <= f32::EPSILON {
            None
        } else {
            Some(Point2::new(x / w, y / w))
        }
    }

    /// Projette les 4 coins du carré circonscrit `[-1, 1]²` du plan marqueur vers l'image.
    pub fn quad_corners(&self) -> Option<[Point2; 4]> {
        Some([
            self.plane_to_image(Point2::new(-1.0, -1.0))?,
            self.plane_to_image(Point2::new(1.0, -1.0))?,
            self.plane_to_image(Point2::new(1.0, 1.0))?,
            self.plane_to_image(Point2::new(-1.0, 1.0))?,
        ])
    }

    /// Boîte englobante alignée aux axes de l'ellipse externe : `(min, max)`.
    pub fn bounding_box(&self) -> Option<(Point2, Point2)> {
        self.outer_ellipse().map(Ellipse::bounding_box)
    }
}

/// Point d'entrée principal : détecte les marqueurs d'une image en niveaux de gris.
///
/// La banque utilisée est celle intégrée pour `params.n_crowns`.
pub fn detect(image: &image::GrayImage, params: &Params) -> Result<Vec<DetectedMarker>> {
    let bank = MarkerBank::new(params.n_crowns)?;
    detect_with_bank(image, params, &bank)
}

/// Variante avec banque explicite (fichier ou personnalisée).
pub fn detect_with_bank(
    image: &image::GrayImage,
    params: &Params,
    bank: &MarkerBank,
) -> Result<Vec<DetectedMarker>> {
    params.validate()?;
    if bank.is_empty() {
        return Err(CctagError::Bank("banque vide".into()));
    }
    detection::detect_pipeline(image, params, bank)
}

/// Charge une image depuis un fichier disque (PNG, JPEG, TIFF, BMP) et détecte les marqueurs.
#[cfg(feature = "image-io")]
pub fn detect_file(
    path: impl AsRef<std::path::Path>,
    params: &Params,
) -> Result<Vec<DetectedMarker>> {
    params.validate()?;
    let img = image::open(path.as_ref())
        .map_err(|e| CctagError::InvalidImage(e.to_string()))?
        .to_luma8();
    detect(&img, params)
}

/// Détecte les marqueurs depuis une [`image::DynamicImage`] (convertie en luminance).
pub fn detect_image(image: &image::DynamicImage, params: &Params) -> Result<Vec<DetectedMarker>> {
    detect(&image.to_luma8(), params)
}

fn raw_gray_to_image(
    data: &[u8],
    width: u32,
    height: u32,
    stride: usize,
) -> Result<image::GrayImage> {
    let w = width as usize;
    let h = height as usize;
    if w == 0 || h == 0 {
        return Err(CctagError::InvalidImage("dimensions nulles".into()));
    }
    if stride < w {
        return Err(CctagError::InvalidImage(format!(
            "stride ({stride}) inférieur à la largeur ({w})"
        )));
    }
    let required = (h - 1)
        .checked_mul(stride)
        .and_then(|off| off.checked_add(w))
        .ok_or_else(|| CctagError::InvalidImage("dépassement de taille tampon".into()))?;
    if data.len() < required {
        return Err(CctagError::InvalidImage(format!(
            "tampon trop petit ({} octets < {required} requis)",
            data.len()
        )));
    }
    if stride == w {
        image::GrayImage::from_raw(width, height, data[..w * h].to_vec())
    } else {
        let mut buf = Vec::with_capacity(w * h);
        for row in 0..h {
            let start = row * stride;
            buf.extend_from_slice(&data[start..start + w]);
        }
        image::GrayImage::from_raw(width, height, buf)
    }
    .ok_or_else(|| CctagError::InvalidImage("tampon gris invalide".into()))
}

/// Détecte les marqueurs depuis un tampon brut 8 bits par pixel (`u8`), en gérant le `stride`
/// (nombre d'octets entre deux lignes consécutives, utile pour caméras/GStreamer/FFI).
pub fn detect_raw_gray(
    data: &[u8],
    width: u32,
    height: u32,
    stride: usize,
    params: &Params,
) -> Result<Vec<DetectedMarker>> {
    params.validate()?;
    let gray = raw_gray_to_image(data, width, height, stride)?;
    detect(&gray, params)
}

#[inline]
fn rgb_to_luma(r: u8, g: u8, b: u8) -> u8 {
    // Coefficients fixes BT.601 (identiques à OpenCV cvtColor BGR2GRAY / RGB2GRAY).
    // Somme exacte : 19595 + 38470 + 7471 = 65536, préservant r == g == b -> v bit à bit.
    ((19_595 * r as u32 + 38_470 * g as u32 + 7_471 * b as u32 + 32_768) >> 16) as u8
}

/// Convertit un tampon brut entrelacé (1, 3 ou 4 canaux, RGB ou BGR) en image luminance 8 bits
/// sans allouer de copie couleur intermédiaire (luminance BT.601 compatible OpenCV).
pub fn color_buffer_to_gray(
    data: &[u8],
    width: u32,
    height: u32,
    channels: usize,
    bgr: bool,
) -> Result<image::GrayImage> {
    if !matches!(channels, 1 | 3 | 4) {
        return Err(CctagError::InvalidImage(format!(
            "nombre de canaux non supporté ({channels}, attendu 1, 3 ou 4)"
        )));
    }
    let expected = (width as usize)
        .checked_mul(height as usize)
        .and_then(|px| px.checked_mul(channels))
        .ok_or_else(|| CctagError::InvalidImage("dépassement de taille image".into()))?;
    if width == 0 || height == 0 || data.len() != expected {
        return Err(CctagError::InvalidImage(format!(
            "tampon image invalide ({} octets pour {width}x{height}x{channels})",
            data.len()
        )));
    }
    let gray_buf: Vec<u8> = match channels {
        1 => data.to_vec(),
        3 => data
            .chunks_exact(3)
            .map(|c| {
                if bgr {
                    rgb_to_luma(c[2], c[1], c[0])
                } else {
                    rgb_to_luma(c[0], c[1], c[2])
                }
            })
            .collect(),
        4 => data
            .chunks_exact(4)
            .map(|c| {
                if bgr {
                    rgb_to_luma(c[2], c[1], c[0])
                } else {
                    rgb_to_luma(c[0], c[1], c[2])
                }
            })
            .collect(),
        _ => unreachable!(),
    };
    image::GrayImage::from_raw(width, height, gray_buf)
        .ok_or_else(|| CctagError::InvalidImage("tampon luminance invalide".into()))
}

fn detect_raw_color(
    data: &[u8],
    width: u32,
    height: u32,
    channels: usize,
    bgr: bool,
    params: &Params,
) -> Result<Vec<DetectedMarker>> {
    params.validate()?;
    let gray = color_buffer_to_gray(data, width, height, channels, bgr)?;
    detect(&gray, params)
}

/// Détecte les marqueurs depuis un tampon brut RGB24 (`width * height * 3` octets).
pub fn detect_raw_rgb(
    data: &[u8],
    width: u32,
    height: u32,
    params: &Params,
) -> Result<Vec<DetectedMarker>> {
    detect_raw_color(data, width, height, 3, false, params)
}

/// Détecte les marqueurs depuis un tampon brut BGR24 (ordre OpenCV, `width * height * 3` octets).
pub fn detect_raw_bgr(
    data: &[u8],
    width: u32,
    height: u32,
    params: &Params,
) -> Result<Vec<DetectedMarker>> {
    detect_raw_color(data, width, height, 3, true, params)
}

/// Détecte les marqueurs depuis un tampon brut RGBA32 (`width * height * 4` octets, alpha ignoré).
pub fn detect_raw_rgba(
    data: &[u8],
    width: u32,
    height: u32,
    params: &Params,
) -> Result<Vec<DetectedMarker>> {
    detect_raw_color(data, width, height, 4, false, params)
}

/// Détecte les marqueurs depuis un tampon brut BGRA32 (ordre OpenCV avec alpha, `width * height * 4` octets).
pub fn detect_raw_bgra(
    data: &[u8],
    width: u32,
    height: u32,
    params: &Params,
) -> Result<Vec<DetectedMarker>> {
    detect_raw_color(data, width, height, 4, true, params)
}

/// Détecte les marqueurs sur un lot d'images en parallèle (ordre d'entrée préservé).
///
/// La banque utilisée est celle intégrée pour `params.n_crowns`. Le parallélisme
/// est piloté par `params.num_threads` et la feature Cargo `parallel`.
pub fn detect_batch(
    images: &[&image::GrayImage],
    params: &Params,
) -> Result<Vec<Result<Vec<DetectedMarker>>>> {
    let bank = MarkerBank::new(params.n_crowns)?;
    detect_batch_with_bank(images, params, &bank)
}

/// Variante batch avec banque explicite (ordre d'entrée préservé).
pub fn detect_batch_with_bank(
    images: &[&image::GrayImage],
    params: &Params,
    bank: &MarkerBank,
) -> Result<Vec<Result<Vec<DetectedMarker>>>> {
    params.validate()?;
    if bank.is_empty() {
        return Err(CctagError::Bank("banque vide".into()));
    }
    parallel::run_with_threads(params.num_threads, || {
        #[cfg(feature = "parallel")]
        if params.use_parallel() {
            use rayon::prelude::*;
            let mut out = Vec::with_capacity(images.len());
            for chunk in images.chunks(params.max_concurrent_images) {
                let mut chunk_res: Vec<Result<Vec<DetectedMarker>>> = chunk
                    .par_iter()
                    .map(|image| detection::detect_pipeline_in_pool(image, params, bank))
                    .collect();
                out.append(&mut chunk_res);
            }
            return Ok(out);
        }
        Ok(images
            .iter()
            .map(|image| detection::detect_pipeline_in_pool(image, params, bank))
            .collect())
    })
}

/// Détecteur réutilisable conservant des [`Params`] validés et une [`MarkerBank`] préchargée.
#[derive(Clone, Debug)]
pub struct Detector {
    params: Params,
    bank: MarkerBank,
}

impl Detector {
    /// Crée un détecteur validé avec la banque intégrée correspondant à `params.n_crowns`.
    pub fn new(params: Params) -> Result<Self> {
        params.validate()?;
        let bank = MarkerBank::new(params.n_crowns)?;
        Ok(Self { params, bank })
    }

    /// Crée un détecteur validé avec une banque explicite (fichier ou personnalisée).
    pub fn with_bank(params: Params, bank: MarkerBank) -> Result<Self> {
        params.validate()?;
        if bank.is_empty() {
            return Err(CctagError::Bank("banque vide".into()));
        }
        Ok(Self { params, bank })
    }

    /// Retourne les paramètres validés utilisés par ce détecteur.
    #[inline]
    pub fn params(&self) -> &Params {
        &self.params
    }

    /// Retourne la banque de marqueurs utilisée par ce détecteur.
    #[inline]
    pub fn bank(&self) -> &MarkerBank {
        &self.bank
    }

    /// Détecte les marqueurs d'une image en niveaux de gris.
    pub fn detect(&self, image: &image::GrayImage) -> Result<Vec<DetectedMarker>> {
        detect_with_bank(image, &self.params, &self.bank)
    }

    /// Charge une image depuis un fichier disque (PNG, JPEG, TIFF, BMP) et détecte les marqueurs.
    #[cfg(feature = "image-io")]
    pub fn detect_file(&self, path: impl AsRef<std::path::Path>) -> Result<Vec<DetectedMarker>> {
        let img = image::open(path.as_ref())
            .map_err(|e| CctagError::InvalidImage(e.to_string()))?
            .to_luma8();
        self.detect(&img)
    }

    /// Détecte les marqueurs depuis une [`image::DynamicImage`] (convertie en luminance).
    pub fn detect_image(&self, image: &image::DynamicImage) -> Result<Vec<DetectedMarker>> {
        self.detect(&image.to_luma8())
    }

    /// Détecte les marqueurs depuis un tampon brut 8 bits par pixel (`u8`) avec `stride`.
    pub fn detect_raw_gray(
        &self,
        data: &[u8],
        width: u32,
        height: u32,
        stride: usize,
    ) -> Result<Vec<DetectedMarker>> {
        let gray = raw_gray_to_image(data, width, height, stride)?;
        self.detect(&gray)
    }

    fn detect_raw_color(
        &self,
        data: &[u8],
        width: u32,
        height: u32,
        channels: usize,
        bgr: bool,
    ) -> Result<Vec<DetectedMarker>> {
        let gray = color_buffer_to_gray(data, width, height, channels, bgr)?;
        self.detect(&gray)
    }

    /// Détecte les marqueurs depuis un tampon brut RGB24 (`width * height * 3` octets).
    pub fn detect_raw_rgb(
        &self,
        data: &[u8],
        width: u32,
        height: u32,
    ) -> Result<Vec<DetectedMarker>> {
        self.detect_raw_color(data, width, height, 3, false)
    }

    /// Détecte les marqueurs depuis un tampon brut BGR24 (ordre OpenCV, `width * height * 3` octets).
    pub fn detect_raw_bgr(
        &self,
        data: &[u8],
        width: u32,
        height: u32,
    ) -> Result<Vec<DetectedMarker>> {
        self.detect_raw_color(data, width, height, 3, true)
    }

    /// Détecte les marqueurs depuis un tampon brut RGBA32 (`width * height * 4` octets, alpha ignoré).
    pub fn detect_raw_rgba(
        &self,
        data: &[u8],
        width: u32,
        height: u32,
    ) -> Result<Vec<DetectedMarker>> {
        self.detect_raw_color(data, width, height, 4, false)
    }

    /// Détecte les marqueurs depuis un tampon brut BGRA32 (ordre OpenCV avec alpha, `width * height * 4` octets).
    pub fn detect_raw_bgra(
        &self,
        data: &[u8],
        width: u32,
        height: u32,
    ) -> Result<Vec<DetectedMarker>> {
        self.detect_raw_color(data, width, height, 4, true)
    }

    /// Détecte les marqueurs sur un lot d'images en parallèle (ordre d'entrée préservé).
    pub fn detect_batch(
        &self,
        images: &[&image::GrayImage],
    ) -> Result<Vec<Result<Vec<DetectedMarker>>>> {
        detect_batch_with_bank(images, &self.params, &self.bank)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn public_api_is_deterministic() {
        let img = image::GrayImage::new(8, 8);
        let params = Params::default();
        assert_eq!(
            detect(&img, &params).unwrap(),
            detect(&img, &params).unwrap()
        );
    }

    #[test]
    fn invalid_params_are_rejected() {
        let img = image::GrayImage::new(8, 8);
        let params = Params {
            n_crowns: 5,
            ..Params::default()
        };
        assert!(detect(&img, &params).is_err());

        let zero_threads = Params {
            num_threads: Some(0),
            ..Params::default()
        };
        assert!(zero_threads.validate().is_err());
        assert!(detect(&img, &zero_threads).is_err());

        let zero_concurrent = Params {
            max_concurrent_images: 0,
            ..Params::default()
        };
        assert!(zero_concurrent.validate().is_err());
        assert!(detect(&img, &zero_concurrent).is_err());
    }

    #[test]
    fn raw_gray_and_rgb_and_marker_helpers_work() {
        let gray = render_marker_gray(5, 3, 256, 0.15).unwrap();
        let params = Params::three_crowns().with_layers(2);

        // Stride avec padding explicite
        let w = gray.width() as usize;
        let h = gray.height() as usize;
        let stride = w + 17;
        let mut padded = vec![123u8; h * stride];
        for y in 0..h {
            padded[y * stride..y * stride + w].copy_from_slice(&gray.as_raw()[y * w..(y + 1) * w]);
        }
        let m_stride = detect_raw_gray(&padded, w as u32, h as u32, stride, &params).unwrap();
        let m_ref = detect(&gray, &params).unwrap();
        assert_eq!(m_stride, m_ref);

        // Tampon RGB24 (R=G=B=gray)
        let mut rgb_buf = Vec::with_capacity(w * h * 3);
        for &px in gray.as_raw() {
            rgb_buf.extend_from_slice(&[px, px, px]);
        }
        let m_rgb = detect_raw_rgb(&rgb_buf, w as u32, h as u32, &params).unwrap();
        assert_eq!(m_rgb, m_ref);

        // Helpers DetectedMarker
        let marker = m_ref.iter().find(|m| m.is_reliable()).unwrap();
        assert_eq!(marker.id, Some(5));
        assert!(marker.outer_ellipse().is_some());
        assert!(marker.inner_ellipse().is_some());
        let p_plane = marker.image_to_plane(marker.center).unwrap();
        assert!(p_plane.norm() < 0.05);
        let p_back = marker.plane_to_image(p_plane).unwrap();
        assert!((p_back - marker.center).norm() < 1e-3);
        assert!(marker.quad_corners().is_some());
        let (bmin, bmax) = marker.bounding_box().unwrap();
        assert!(bmin.x < marker.center.x && bmax.x > marker.center.x);
        assert!(detect_raw_gray(&[0u8; 4], 4, 4, 4, &params).is_err());
        assert!(detect_raw_rgb(&[0u8; 4], 4, 4, &params).is_err());
        assert!(detect_raw_bgr(&[0u8; 4], 4, 4, &params).is_err());
        assert!(color_buffer_to_gray(&[0u8; 8], 2, 2, 2, false).is_err());
    }

    #[test]
    fn rgb_bgr_rgba_bgra_parity_is_exact() {
        let gray = render_marker_gray(3, 3, 256, 0.15).unwrap();
        let params = Params::three_crowns().with_layers(2);
        let w = gray.width();
        let h = gray.height();

        // Image couleur teintée asymétrique (R != G != B) pour prouver le respect strict de l'ordre des canaux
        let mut rgb = Vec::with_capacity(w as usize * h as usize * 3);
        let mut bgr = Vec::with_capacity(w as usize * h as usize * 3);
        let mut rgba = Vec::with_capacity(w as usize * h as usize * 4);
        let mut bgra = Vec::with_capacity(w as usize * h as usize * 4);
        for &g in gray.as_raw() {
            let r = g;
            let gr = (g as f32 * 0.90) as u8;
            let b = (g as f32 * 0.55) as u8;
            rgb.extend_from_slice(&[r, gr, b]);
            bgr.extend_from_slice(&[b, gr, r]);
            rgba.extend_from_slice(&[r, gr, b, 200]);
            bgra.extend_from_slice(&[b, gr, r, 42]);
        }

        // Vérifie la formule BT.601 et l'égalité stricte RGB / BGR / RGBA / BGRA
        let expected_bt601: Vec<u8> = rgb
            .chunks_exact(3)
            .map(|c| {
                (0.299 * c[0] as f64 + 0.587 * c[1] as f64 + 0.114 * c[2] as f64).round() as u8
            })
            .collect();
        let fast_rgb_gray = color_buffer_to_gray(&rgb, w, h, 3, false).unwrap();
        let fast_bgr_gray = color_buffer_to_gray(&bgr, w, h, 3, true).unwrap();
        let fast_rgba_gray = color_buffer_to_gray(&rgba, w, h, 4, false).unwrap();
        let fast_bgra_gray = color_buffer_to_gray(&bgra, w, h, 4, true).unwrap();
        for (a, b) in fast_rgb_gray.as_raw().iter().zip(&expected_bt601) {
            assert!((*a as i32 - *b as i32).abs() <= 1);
        }
        assert_eq!(fast_rgb_gray.as_raw(), fast_bgr_gray.as_raw());
        assert_eq!(fast_rgb_gray.as_raw(), fast_rgba_gray.as_raw());
        assert_eq!(fast_rgb_gray.as_raw(), fast_bgra_gray.as_raw());

        // Et vérifie l'équivalence exacte des détections
        let m_rgb = detect_raw_rgb(&rgb, w, h, &params).unwrap();
        let m_bgr = detect_raw_bgr(&bgr, w, h, &params).unwrap();
        let m_rgba = detect_raw_rgba(&rgba, w, h, &params).unwrap();
        let m_bgra = detect_raw_bgra(&bgra, w, h, &params).unwrap();
        assert_eq!(m_rgb, m_bgr);
        assert_eq!(m_rgb, m_rgba);
        assert_eq!(m_rgb, m_bgra);
        assert_eq!(m_rgb.iter().find(|m| m.is_reliable()).unwrap().id, Some(3));
    }

    #[test]
    fn detector_reuses_validated_params_and_bank() {
        let gray = render_marker_gray(5, 3, 256, 0.15).unwrap();
        let params = Params::three_crowns().with_layers(2);
        let bank = MarkerBank::new(3).unwrap();

        let detector = Detector::new(params.clone()).unwrap();
        assert_eq!(detector.params(), &params);
        assert_eq!(detector.bank(), &bank);

        let detector_bank = Detector::with_bank(params.clone(), bank).unwrap();
        let expected = detect(&gray, &params).unwrap();
        assert_eq!(detector.detect(&gray).unwrap(), expected);
        assert_eq!(detector_bank.detect(&gray).unwrap(), expected);

        let dyn_img = image::DynamicImage::ImageLuma8(gray.clone());
        assert_eq!(detector.detect_image(&dyn_img).unwrap(), expected);

        let w = gray.width();
        let h = gray.height();
        assert_eq!(
            detector
                .detect_raw_gray(gray.as_raw(), w, h, w as usize)
                .unwrap(),
            expected
        );

        let rgb: Vec<u8> = gray.as_raw().iter().flat_map(|&g| [g, g, g]).collect();
        let rgba: Vec<u8> = gray.as_raw().iter().flat_map(|&g| [g, g, g, 255]).collect();
        assert_eq!(detector.detect_raw_rgb(&rgb, w, h).unwrap(), expected);
        assert_eq!(detector.detect_raw_bgr(&rgb, w, h).unwrap(), expected);
        assert_eq!(detector.detect_raw_rgba(&rgba, w, h).unwrap(), expected);
        assert_eq!(detector.detect_raw_bgra(&rgba, w, h).unwrap(), expected);

        let batch = detector.detect_batch(&[&gray, &gray]).unwrap();
        assert_eq!(batch.len(), 2);
        assert_eq!(batch[0].as_ref().unwrap(), &expected);
        assert_eq!(batch[1].as_ref().unwrap(), &expected);

        assert!(Detector::new(Params::new(5)).is_err());
    }
}
