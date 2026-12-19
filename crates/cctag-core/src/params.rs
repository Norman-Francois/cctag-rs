//! Paramètres de détection ([`Params`]) et constantes heuristiques.
//!
//! Les valeurs par défaut reproduisent `cctag::Parameters` (`Params.hpp`), enrichies
//! des réglages de parallélisme et de mémoire ([`Params::num_threads`],
//! [`Params::max_concurrent_images`]). Aucune surcharge globale mutable n'existe (ADR-0004).
//!
//! Pour le détail complet des 33 champs et des profils recommandés, voir aussi le guide
//! [`guides::parametres`](crate::guides::parametres) (en mode doc).
//!
//! # Exemple et validation
//!
//! ```rust
//! use cctag_core::Params;
//!
//! let params = Params {
//!     n_crowns: 3,
//!     num_threads: Some(4),
//!     max_concurrent_images: 2,
//!     ..Params::default()
//! };
//! assert!(params.validate().is_ok());
//!
//! let invalid = Params { num_threads: Some(0), ..Params::default() };
//! assert!(invalid.validate().is_err());
//! ```

#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

/// Paramètres complets du pipeline. Aucune surcharge globale (ADR-0004).
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "serde", serde(default))]
pub struct Params {
    /// Seuil bas de Canny, normalisé.
    pub canny_thr_low: f32,
    /// Seuil haut de Canny, normalisé.
    pub canny_thr_high: f32,
    /// Distance maximale de recherche le long d'une ligne de champ, en pixels.
    pub dist_search: usize,
    /// Magnitude de gradient minimale pendant le vote.
    pub thr_gradient_mag_in_vote: i32,
    /// Angle maximal entre deux gradients consécutifs (0 = défaut CCTag).
    pub angle_voting: f32,
    /// Ratio de distance maximal entre deux points consécutifs du vote.
    pub ratio_voting: f32,
    /// Vote moyen minimal.
    pub average_vote_min: f32,
    /// Distance médiane maximale au contour pour accepter une ellipse.
    pub thr_median_distance_ellipse: f32,
    /// Nombre de seeds traités.
    pub maximum_nb_seeds: usize,
    /// Nombre de candidats retenus après la première boucle.
    pub maximum_nb_candidates_loop_two: usize,
    /// Nombre de couronnes du marqueur (3 ou 4).
    pub n_crowns: usize,
    /// Nombre minimal de points pour retenir un segment.
    pub min_points_segment_candidate: usize,
    /// Nombre minimal de votes pour devenir seed.
    pub min_votes_to_select_candidate: usize,
    /// Seuil d'élimination d'outliers (LMeDs).
    pub thresh_robust_estimation_of_outer_ellipse: f32,
    /// Largeur du hull elliptique pendant l'ellipse growing.
    pub ellipse_growing_elliptic_hull_width: f32,
    /// Fenêtre de liage sur le segment elliptique interne.
    pub window_size_on_inner_elliptic_segment: usize,
    /// Nombre de niveaux de la pyramide.
    pub number_of_multires_layers: usize,
    /// Nombre de niveaux traités.
    pub number_of_processed_multires_layers: usize,
    /// Nombre de points échantillonnés sur l'ellipse externe.
    pub n_samples_outer_ellipse: usize,
    /// Nombre de coupes radiales lors de l'identification.
    pub num_cuts_in_ident_step: usize,
    /// Nombre d'échantillons pour l'affinement sous-pixel.
    pub num_samples_outer_edge_points_refinement: usize,
    /// Nombre d'essais de sélection des coupes.
    ///
    /// Conservé pour compatibilité JSON/API avec CCTag ; sans effet dans
    /// l'implémentation actuelle.
    pub cuts_selection_trials: usize,
    /// Longueur d'une coupe en échantillons (`>= 2`, défaut `100`).
    pub sample_cut_length: usize,
    /// Taille du côté de la grille de recherche du centre (impair et `>= 5`).
    pub imaged_center_n_grid_sample: usize,
    /// Taille relative de la grille par rapport au grand axe (`> 0.0`, fini).
    pub imaged_center_neighbour_size: f32,
    /// Probabilité d'identification minimale.
    pub min_ident_proba: f32,
    /// Utilise Levenberg-Marquardt pour l'optimisation du centre.
    ///
    /// Conservé pour compatibilité JSON/API avec CCTag ; sans effet dans
    /// l'implémentation actuelle.
    pub use_lm_dif: bool,
    /// Recherche un second segment complémentaire.
    pub search_for_another_segment: bool,
    /// Effectue l'étape d'identification.
    pub do_identification: bool,
    /// Nombre maximal de points de contour alloués.
    ///
    /// Conservé pour compatibilité JSON/API avec CCTag ; sans effet dans
    /// l'implémentation actuelle.
    pub max_edges: u32,
    /// Graine du RNG local : garantit le déterminisme (ADR-0005).
    pub seed: u64,
    /// Nombre de threads CPU (`None` = automatique, `Some(1)` = séquentiel, `Some(n)` = `n` threads).
    pub num_threads: Option<usize>,
    /// Nombre maximal d'images décodées/traitées simultanément en mode batch (`>= 1`).
    pub max_concurrent_images: usize,
}

impl Default for Params {
    fn default() -> Self {
        Self {
            canny_thr_low: 0.01,
            canny_thr_high: 0.04,
            dist_search: 30,
            thr_gradient_mag_in_vote: 2500,
            angle_voting: 0.0,
            ratio_voting: 4.0,
            average_vote_min: 0.0,
            thr_median_distance_ellipse: 3.0,
            maximum_nb_seeds: 500,
            maximum_nb_candidates_loop_two: 40,
            n_crowns: 3,
            min_points_segment_candidate: 10,
            min_votes_to_select_candidate: 3,
            thresh_robust_estimation_of_outer_ellipse: 30.0,
            ellipse_growing_elliptic_hull_width: 2.3,
            window_size_on_inner_elliptic_segment: 20,
            number_of_multires_layers: 4,
            number_of_processed_multires_layers: 4,
            n_samples_outer_ellipse: 150,
            num_cuts_in_ident_step: 22,
            num_samples_outer_edge_points_refinement: 20,
            cuts_selection_trials: 500,
            sample_cut_length: 100,
            imaged_center_n_grid_sample: 5,
            imaged_center_neighbour_size: 0.20,
            min_ident_proba: 1e-6,
            use_lm_dif: true,
            search_for_another_segment: true,
            do_identification: true,
            max_edges: 20_000,
            seed: 271_828,
            num_threads: None,
            max_concurrent_images: 2,
        }
    }
}

impl Params {
    /// Crée une configuration standard pour `n_crowns` couronnes (`3` ou `4`).
    pub fn new(n_crowns: usize) -> Self {
        Self {
            n_crowns,
            ..Self::default()
        }
    }

    /// Configuration par défaut pour marqueurs 3 couronnes (`32` IDs `0..=31`).
    pub fn three_crowns() -> Self {
        Self::new(3)
    }

    /// Configuration par défaut pour marqueurs 4 couronnes (`128` IDs `0..=127`).
    pub fn four_crowns() -> Self {
        Self::new(4)
    }

    /// Profil pour très grands marqueurs proches de la caméra (`5` niveaux de pyramide).
    pub fn for_large_markers(n_crowns: usize) -> Self {
        Self {
            n_crowns,
            number_of_multires_layers: 5,
            number_of_processed_multires_layers: 5,
            ..Self::default()
        }
    }

    /// Profil pour images faiblement contrastées ou sous-exposées (seuils Canny abaissés).
    pub fn for_low_contrast(n_crowns: usize) -> Self {
        Self {
            n_crowns,
            canny_thr_low: 0.005,
            canny_thr_high: 0.02,
            thr_gradient_mag_in_vote: 1200,
            ..Self::default()
        }
    }

    /// Profil sobre en RAM (`max_concurrent_images = 1`) pour machines contraintes.
    pub fn low_memory(n_crowns: usize) -> Self {
        Self {
            n_crowns,
            max_concurrent_images: 1,
            ..Self::default()
        }
    }

    /// Profil de localisation géométrique pure sans identification Orazio.
    pub fn localize_only(n_crowns: usize) -> Self {
        Self {
            n_crowns,
            do_identification: false,
            ..Self::default()
        }
    }

    /// Définit le nombre de threads CPU (`None` = auto, `Some(1)` = séquentiel).
    pub fn with_threads(mut self, num_threads: Option<usize>) -> Self {
        self.num_threads = num_threads;
        self
    }

    /// Définit le nombre maximal d'images traitées simultanément en mode batch.
    pub fn with_max_concurrent_images(mut self, max_concurrent_images: usize) -> Self {
        self.max_concurrent_images = max_concurrent_images;
        self
    }

    /// Définit le nombre de niveaux construits et traités dans la pyramide.
    pub fn with_layers(mut self, layers: usize) -> Self {
        self.number_of_multires_layers = layers;
        self.number_of_processed_multires_layers = layers;
        self
    }

    /// Définit la graine du PRNG local `Pcg32`.
    pub fn with_seed(mut self, seed: u64) -> Self {
        self.seed = seed;
        self
    }

    /// Active ou désactive l'étape d'identification Orazio.
    pub fn with_identification(mut self, do_identification: bool) -> Self {
        self.do_identification = do_identification;
        self
    }

    /// Nombre de cercles concentriques = 2 × couronnes.
    #[inline]
    pub fn n_circles(&self) -> usize {
        2 * self.n_crowns
    }

    /// Indique si le parallélisme CPU intra-image est actif pour cette configuration.
    #[inline]
    pub(crate) fn use_parallel(&self) -> bool {
        cfg!(feature = "parallel") && self.num_threads != Some(1)
    }

    /// Vérifie la cohérence des paramètres.
    pub fn validate(&self) -> std::result::Result<(), crate::error::CctagError> {
        if self.num_threads == Some(0) {
            return Err(crate::error::CctagError::Config(
                "num_threads doit être >= 1".into(),
            ));
        }
        if self.max_concurrent_images == 0 {
            return Err(crate::error::CctagError::Config(
                "max_concurrent_images doit être >= 1".into(),
            ));
        }
        if self.n_crowns == 0 || (self.n_crowns != 3 && self.n_crowns != 4) {
            return Err(crate::error::CctagError::Config(
                "n_crowns doit valoir 3 ou 4".into(),
            ));
        }
        if self.number_of_multires_layers == 0 {
            return Err(crate::error::CctagError::Config(
                "number_of_multires_layers doit être >= 1".into(),
            ));
        }
        if self.number_of_processed_multires_layers == 0 {
            return Err(crate::error::CctagError::Config(
                "number_of_processed_multires_layers doit être >= 1".into(),
            ));
        }
        if self.number_of_processed_multires_layers > self.number_of_multires_layers {
            return Err(crate::error::CctagError::Config(
                "trop de niveaux traités".into(),
            ));
        }
        if self.imaged_center_n_grid_sample < 5 || self.imaged_center_n_grid_sample % 2 == 0 {
            return Err(crate::error::CctagError::Config(
                "imaged_center_n_grid_sample doit être impair et >= 5".into(),
            ));
        }
        if !self.canny_thr_low.is_finite()
            || !self.canny_thr_high.is_finite()
            || self.canny_thr_low < 0.0
        {
            return Err(crate::error::CctagError::Config(
                "les seuils Canny doivent être finis et >= 0.0".into(),
            ));
        }
        if self.canny_thr_low.partial_cmp(&self.canny_thr_high) != Some(std::cmp::Ordering::Less) {
            return Err(crate::error::CctagError::Config(
                "les seuils Canny doivent être croissants".into(),
            ));
        }
        if self.sample_cut_length < 2 {
            return Err(crate::error::CctagError::Config(
                "sample_cut_length doit être >= 2".into(),
            ));
        }
        if self.num_samples_outer_edge_points_refinement < 2 {
            return Err(crate::error::CctagError::Config(
                "num_samples_outer_edge_points_refinement doit être >= 2".into(),
            ));
        }
        if !self.imaged_center_neighbour_size.is_finite()
            || self.imaged_center_neighbour_size <= 0.0
        {
            return Err(crate::error::CctagError::Config(
                "imaged_center_neighbour_size doit être fini et > 0.0".into(),
            ));
        }
        Ok(())
    }

    // --- Heuristiques conservées pour compatibilité (ADR-0008) -----------------

    /// Rejet historique : `(qualite_max, points_reels_min, points_reels_max)`.
    /// Une dernière borne à `+inf` signifie « pas de borne supérieure ».
    pub const REAL_SIZE_REJECTION: [(f32, f32, f32); 5] = [
        (0.35, 300.0, f32::INFINITY),
        (0.45, 200.0, 300.0),
        (0.50, 100.0, 200.0),
        (0.50, 70.0, 100.0),
        (0.96, 50.0, 70.0),
    ];
    /// En dessous de ce nombre de points réels, le candidat est rejeté.
    pub const ABSOLUTE_MIN_REAL_SIZE: f32 = 50.0;

    /// Vrai si le candidat doit être rejeté faute de points sur l'ellipse externe.
    pub fn rejects_for_insufficient_outer_points(quality: f32, real_points: f32) -> bool {
        if real_points < Self::ABSOLUTE_MIN_REAL_SIZE {
            return true;
        }
        Self::REAL_SIZE_REJECTION
            .iter()
            .any(|&(qmax, lo, hi)| quality <= qmax && real_points >= lo && real_points < hi)
    }

    /// Facteur du rayon de recherche lors de l'assemblage de deux segments.
    pub const ASSEMBLY_SEARCH_RADIUS_FACTOR: f32 = 2.5;
    /// Bornes du rapport de longueur entre deux segments assemblables.
    pub const ASSEMBLY_FLOW_LENGTH_MIN_RATIO: f32 = 0.666;
    pub const ASSEMBLY_FLOW_LENGTH_MAX_RATIO: f32 = 1.5;
    /// Fenêtre de qualité où l'on cherche un second segment.
    pub const ASSEMBLY_QUALITY_MIN: f32 = 0.25;
    pub const ASSEMBLY_QUALITY_MAX: f32 = 0.70;

    /// Bornes du rapport demi-axes (étape de création des candidats).
    pub const AXIS_RATIO_LOOSE_MIN: f32 = 0.05;
    pub const AXIS_RATIO_LOOSE_MAX: f32 = 20.0;
    /// Bornes du rapport demi-axes (validation finale).
    pub const AXIS_RATIO_STRICT_MIN: f32 = 0.125;
    pub const AXIS_RATIO_STRICT_MAX: f32 = 8.0;

    /// Largeur du hull elliptique utilisé pour la rétro-projection.
    pub const RETRO_HULL_WIDTH: f32 = 3.6;
    /// Nombre maximal d'itérations de l'élimination d'outliers.
    pub const OUTLIER_MAX_ITERATIONS: usize = 60;
    /// Seuil utilisé lors de la rétro-projection pleine résolution.
    pub const RETRO_OUTLIER_THRESHOLD: f32 = 20.0;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_match_cctag() {
        let p = Params::default();
        assert_eq!(p.n_crowns, 3);
        assert_eq!(p.n_circles(), 6);
        assert_eq!(p.thr_gradient_mag_in_vote, 2500);
        assert!((p.canny_thr_high - 0.04).abs() < 1e-7);
        assert_eq!(p.maximum_nb_candidates_loop_two, 40);
        assert!(p.validate().is_ok());
    }

    #[test]
    fn legacy_quality_heuristic() {
        assert!(Params::rejects_for_insufficient_outer_points(0.30, 300.0));
        // Palier historique : qualité <= 0.96 et 50 <= points < 70 → rejet.
        assert!(Params::rejects_for_insufficient_outer_points(0.95, 60.0));
        // Au-delà de 0.96, ce palier ne s'applique plus.
        assert!(!Params::rejects_for_insufficient_outer_points(0.97, 60.0));
        assert!(Params::rejects_for_insufficient_outer_points(0.95, 40.0));
    }

    #[cfg(feature = "serde")]
    #[test]
    fn serde_roundtrip() {
        let p = Params::default();
        let json = serde_json::to_string(&p).unwrap();
        let back: Params = serde_json::from_str(&json).unwrap();
        assert_eq!(p, back);
    }

    #[test]
    fn presets_and_builders_validate_cleanly() {
        for p in [
            Params::three_crowns(),
            Params::four_crowns(),
            Params::for_large_markers(3),
            Params::for_low_contrast(3),
            Params::low_memory(4),
            Params::localize_only(3),
            Params::three_crowns()
                .with_threads(Some(2))
                .with_max_concurrent_images(1)
                .with_layers(5)
                .with_seed(42)
                .with_identification(false),
        ] {
            assert!(p.validate().is_ok());
        }
    }

    #[test]
    fn validate_rejects_invalid_boundaries() {
        let invalid_cases = [
            Params {
                number_of_multires_layers: 0,
                number_of_processed_multires_layers: 0,
                ..Params::default()
            },
            Params {
                number_of_multires_layers: 4,
                number_of_processed_multires_layers: 0,
                ..Params::default()
            },
            Params {
                imaged_center_n_grid_sample: 1,
                ..Params::default()
            },
            Params {
                imaged_center_n_grid_sample: 3,
                ..Params::default()
            },
            Params {
                imaged_center_n_grid_sample: 4,
                ..Params::default()
            },
            Params {
                canny_thr_low: -0.01,
                ..Params::default()
            },
            Params {
                canny_thr_low: f32::NAN,
                ..Params::default()
            },
            Params {
                canny_thr_low: f32::NEG_INFINITY,
                ..Params::default()
            },
            Params {
                canny_thr_high: f32::INFINITY,
                ..Params::default()
            },
            Params {
                sample_cut_length: 0,
                ..Params::default()
            },
            Params {
                sample_cut_length: 1,
                ..Params::default()
            },
            Params {
                num_samples_outer_edge_points_refinement: 0,
                ..Params::default()
            },
            Params {
                num_samples_outer_edge_points_refinement: 1,
                ..Params::default()
            },
            Params {
                imaged_center_neighbour_size: 0.0,
                ..Params::default()
            },
            Params {
                imaged_center_neighbour_size: -0.1,
                ..Params::default()
            },
            Params {
                imaged_center_neighbour_size: f32::NAN,
                ..Params::default()
            },
            Params {
                imaged_center_neighbour_size: f32::INFINITY,
                ..Params::default()
            },
        ];
        for (idx, p) in invalid_cases.iter().enumerate() {
            assert!(
                p.validate().is_err(),
                "invalid case #{idx} unexpectedly validated: {p:?}"
            );
        }

        let valid_min = Params {
            number_of_multires_layers: 1,
            number_of_processed_multires_layers: 1,
            imaged_center_n_grid_sample: 5,
            canny_thr_low: 0.0,
            canny_thr_high: 0.01,
            sample_cut_length: 2,
            num_samples_outer_edge_points_refinement: 2,
            imaged_center_neighbour_size: 0.01,
            ..Params::default()
        };
        assert!(valid_min.validate().is_ok());
    }
}
