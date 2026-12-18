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

pub mod bank;
pub mod error;
pub mod geom;
#[cfg(doc)]
pub mod guides;
mod parallel;
pub mod params;

/// Couche image (le nom `imaging` évite un conflit avec la crate `image`).
#[path = "image/mod.rs"]
pub mod imaging;

#[path = "detect/mod.rs"]
pub mod detection;

#[path = "identify/mod.rs"]
pub mod identify;

pub use bank::{MarkerBank, MAX_IDENTIFICATION_DISTANCE};
pub use error::{CctagError, Result};
pub use geom::{EdgeId, EdgePoint, Ellipse, Point2};
pub use params::Params;

use serde::Serialize;

/// Type scalaire utilisé dans tout le pipeline (ADR-0003).
pub type Scalar = f32;

/// Statut d'un marqueur détecté (ADR-0009).
#[derive(Copy, Clone, Debug, PartialEq, Eq, Serialize)]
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
#[derive(Clone, Debug, PartialEq, Serialize)]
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
    /// Qualité (fraction du périmètre de l'ellipse externe couverte).
    pub quality: f32,
    pub status: DetectionStatus,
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
}
