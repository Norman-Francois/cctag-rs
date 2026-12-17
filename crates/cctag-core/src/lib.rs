//! Détection de marqueurs CCTag en Rust pur.
//!
//! Voir [`docs/DAT.md`](../../docs/DAT.md) pour l'architecture et
//! [`docs/adr`](../../docs/adr) pour les décisions.

pub mod bank;
pub mod error;
pub mod geom;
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
    /// Identifiant 1-based issu de la banque.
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
        let mut params = Params::default();
        params.n_crowns = 5;
        assert!(detect(&img, &params).is_err());
    }
}
