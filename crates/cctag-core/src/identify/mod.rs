//! S7 — Identification par rectification conique, coupes radiales et distance d'Orazio.
//!
//! 1. Sous-échantillonnage angulaire des [`OuterPoint`] (avec leurs vrais gradients Canny).
//! 2. Affinement sous-pixel des bords externes et sélection des coupes radiales.
//! 3. Optimisation conjointe du centre imagé et de l'homographie plan → image sur grille conditionnée.
//! 4. Vote des coupes par distance d'Orazio asymétrique (`log-sum-exp`) et rétro-projection des `2N` ellipses.

mod cut;
mod optimize;
mod orazio;

use image::GrayImage;
use nalgebra::Matrix3;

use crate::error::{CctagError, Result};
use crate::geom::{Ellipse, Point2};
use crate::params::Params;
use crate::{DetectedMarker, DetectionStatus, MarkerBank};

pub use cut::OuterPoint;

/// Données d'identification préparées en pleine résolution (S6).
#[derive(Clone, Debug)]
pub struct PreparedMarker {
    /// Ellipse externe ré-ajustée au niveau 0.
    pub ellipse: Ellipse,
    /// Centre initial (`centerImg` du C++, sans le décalage `+0.5` de l'ellipse).
    pub initial_center: Point2,
    /// Points de contour sur l'ellipse externe, en coordonnées image d'origine.
    pub outer_points: Vec<OuterPoint>,
    /// Qualité du candidat initial.
    pub quality: f32,
    /// Facteur d'échelle entre le niveau de détection et l'image d'origine (`2^level`).
    pub scale: f32,
}

/// Début du signal : 25 % du rayon unité pour 3 couronnes, 26 % pour 4.
fn begin_signal(params: &Params) -> f32 {
    if params.n_crowns == 4 {
        0.26
    } else {
        0.25
    }
}

/// Ellipses images des cercles du plan : `C_image = M^T C_plan M`, où `M`
/// envoie l'image vers le plan (`M = H^-1` avec `H` plan → image).
fn ellipses_from_homography(h: &Matrix3<f32>, signature: &[f32]) -> Result<Vec<Ellipse>> {
    let m = h
        .try_inverse()
        .ok_or_else(|| CctagError::Identification("homographie singulière".into()))?;
    let mut ellipses = Vec::with_capacity(signature.len() + 1);
    for &ratio in signature {
        let radius = 1.0 / ratio;
        if !radius.is_finite() || radius <= 0.0 {
            continue;
        }
        let k = 1.0 / (radius * radius);
        let circle = Matrix3::new(k, 0.0, 0.0, 0.0, k, 0.0, 0.0, 0.0, -1.0);
        let conic = m.transpose() * circle * m;
        ellipses.push(Ellipse::from_conic(&conic)?);
    }
    // Le C++ pousse l'ellipse externe d'origine après les ellipses issues
    // de l'homographie.
    Ok(ellipses)
}

/// Construit un marqueur identifié à partir de données préparées au niveau 0.
pub fn identify_prepared(
    prepared: &PreparedMarker,
    image: &GrayImage,
    bank: &MarkerBank,
    params: &Params,
) -> Result<DetectedMarker> {
    let ellipse = prepared.ellipse;
    let begin_sig = begin_signal(params);

    // A. Sous-échantillonnage angulaire des points externes.
    let outer = cut::sorted_outer_points(
        &prepared.outer_points,
        ellipse.center,
        params.n_samples_outer_ellipse,
    );
    if outer.len() < 5 {
        return Err(CctagError::Identification("pas assez de coupes".into()));
    }

    // B. Signaux initiaux (plan image) puis sélection des coupes.
    let collected = cut::collect_cuts(
        image,
        ellipse.center,
        &outer,
        begin_sig,
        params.sample_cut_length,
    );
    if collected.is_empty() {
        return Err(CctagError::Identification("aucune coupe collectée".into()));
    }
    let mut selected = cut::select_cuts(image, &ellipse, collected, params, prepared.scale);
    if selected.is_empty() {
        return Err(CctagError::Identification(
            "aucune coupe sélectionnée".into(),
        ));
    }

    // C. Optimisation du centre imagé et de l'homographie.
    let (center, homography, residual) = optimize::refine_conic_family(
        &ellipse,
        &mut selected,
        image,
        params,
        prepared.initial_center,
    )
    .ok_or_else(|| CctagError::Identification("optimisation du centre échouée".into()))?;

    // D. Distance d'Orazio : chaque coupe vote pour un ID (0-based, comme CCTag::id()).
    let (index, score) = orazio::vote(&selected, bank, params, begin_sig)
        .ok_or_else(|| CctagError::Identification("aucun vote d'identification".into()))?;
    let id = if score > params.min_ident_proba {
        Some(index)
    } else {
        None
    };

    // E. Ellipses concentriques (les plus internes en premier).
    let mut ellipses = ellipses_from_homography(&homography, bank.signature(index).unwrap_or(&[]))?;
    ellipses.push(ellipse);

    let m = homography
        .try_inverse()
        .ok_or_else(|| CctagError::Identification("homographie singulière".into()))?;
    let homography_row_major = [
        m[(0, 0)],
        m[(0, 1)],
        m[(0, 2)],
        m[(1, 0)],
        m[(1, 1)],
        m[(1, 2)],
        m[(2, 0)],
        m[(2, 1)],
        m[(2, 2)],
    ];

    Ok(DetectedMarker {
        id,
        center,
        ellipses,
        homography: homography_row_major,
        pyramid_level: 0,
        scale: 1.0,
        quality: 1.0 / residual.max(1e-6),
        status: if id.is_some() {
            DetectionStatus::Reliable
        } else {
            DetectionStatus::Unidentified
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prepared_marker_keeps_scale() {
        let prepared = PreparedMarker {
            ellipse: Ellipse::circle(Point2::new(1.0, 1.0), 10.0).unwrap(),
            initial_center: Point2::new(1.0, 1.0),
            outer_points: vec![OuterPoint {
                pos: Point2::new(11.0, 1.0),
                grad: Point2::new(1.0, 0.0),
            }],
            quality: 0.5,
            scale: 2.0,
        };
        assert_eq!(prepared.scale, 2.0);
        assert_eq!(prepared.outer_points.len(), 1);
    }

    #[test]
    fn begin_signal_matches_crowns() {
        let mut params = Params::default();
        assert_eq!(begin_signal(&params), 0.25);
        params.n_crowns = 4;
        assert_eq!(begin_signal(&params), 0.26);
        assert_eq!(Params::default().sample_cut_length, 100);
    }
}
