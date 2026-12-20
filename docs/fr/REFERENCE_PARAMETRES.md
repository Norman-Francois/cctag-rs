> **Note** : Documentation française (dernière synchronisation : 2026-12-20). La référence maintenue en priorité est le site anglais (`docs/en/`).

# Référence des paramètres (`Params`) et profils de réglage

Tous les paramètres du pipeline sont regroupés dans la structure [`Params`](../crates/cctag-core/src/params.rs) (aucun état global mutable, sérialisable via `serde` avec `#[serde(default)]`).

---

## 1. Les 33 champs de `Params` par étape

### S1 — Pyramide multi-résolution & géométrie cible

| Champ | Type | Défaut | Équivalent C++ | Rôle et impact |
| :--- | :---: | :---: | :--- | :--- |
| `n_crowns` | `usize` | `3` | `_nCrowns` | Nombre de couronnes (`3` ou `4` uniquement). Détermine `n_circles() = 2 * n_crowns` (`6` ou `8`) et la banque intégrée (`32` ou `128` IDs). |
| `number_of_multires_layers` | `usize` | `4` | `_numberOfMultiresLayers` | Nombre total de niveaux construits dans la pyramide (niveau `0` = image d'origine, niveau `k` réduit d'un facteur `2^k`). |
| `number_of_processed_multires_layers` | `usize` | `4` | `_numberOfProcessedMultiresLayers` | Nombre de niveaux effectivement traités (`0..k`, du plus grossier au plus fin). Augmenter à `5` ou `6` pour détecter de très grands marqueurs proches de la caméra. |

### S2 — Détection de contours (Canny 9×9 + thinning)

| Champ | Type | Défaut | Équivalent C++ | Rôle et impact |
| :--- | :---: | :---: | :--- | :--- |
| `canny_thr_low` | `f32` | `0.01` | `_cannyThrLow` | Seuil bas d'hystérésis Canny normalisé (multiplié par `256.0` dans S2). Abaisser (ex. `0.005`) pour les images très peu contrastées ; augmenter sur images bruitées. |
| `canny_thr_high` | `f32` | `0.04` | `_cannyThrHigh` | Seuil haut Canny normalisé (doit vérifier `canny_thr_low < canny_thr_high`). |
| `max_edges` | `u32` | `20_000` | `MAX_POINTS` | Champ conservé pour compatibilité JSON/API C++ (sans effet actif). En Rust pur, `EdgePointCollection` est dynamique et ne tronque pas les points de contour (ADR-0021). |

### S3 — Vote sur les lignes de champ (`Bresenham` + sauts radiaux)

| Champ | Type | Défaut | Équivalent C++ | Rôle et impact |
| :--- | :---: | :---: | :--- | :--- |
| `dist_search` | `usize` | `30` | `_distSearch` | Distance maximale (en pixels au niveau courant) d'un saut de descente de champ le long du gradient. |
| `thr_gradient_mag_in_vote` | `i32` | `2500` | `_thrGradientMagInVote` | Seuil sur la magnitude au carré (`dx² + dy²`) conditionnant la ré-actualisation locale du gradient après le premier pas dans `field_descent`. |
| `angle_voting` | `f32` | `0.0` | `_angleVoting` | Seuil minimal sur `-g_a · g_b >= 0` si `0.0`, ou `-g_a · g_b >= angle_voting * ||g_a|| * ||g_b||` sinon, pour valider un saut aller/retour le long d'une ligne de champ (ADR-0039). |
| `ratio_voting` | `f32` | `4.0` | `_ratioVoting` | Facteur maximal autorisé entre deux largeurs de couronnes consécutives le long d'une chaîne de `2N - 1` sauts. |
| `min_votes_to_select_candidate` | `usize` | `3` | `_minVotesToSelectCandidate` | Nombre minimal de votes reçus par un point interne pour être retenu comme *seed*. |
| `maximum_nb_seeds` | `usize` | `500` | `_maximumNbSeeds` | Plafond minimal de *seeds* parcourus dans la boucle 1 (le plafond effectif vaut `max(height / 2, maximum_nb_seeds)`). |
| `average_vote_min` | `f32` | `0.0` | `_averageVoteMin` | Champ conservé pour compatibilité de configuration C++ (`Parameters`). |

### S4 — Liage convexe, LMeDs, `Pcg32` et croissance d'ellipse

| Champ | Type | Défaut | Équivalent C++ | Rôle et impact |
| :--- | :---: | :---: | :--- | :--- |
| `window_size_on_inner_elliptic_segment` | `usize` | `20` | `_windowSizeOnInnerEllipticSegment` | Taille de fenêtre angulaire lors du suivi local convexe de bord (`edge_linking`). |
| `maximum_nb_candidates_loop_two` | `usize` | `40` | `_maximumNbCandidatesLoopTwo` | Nombre maximal de segments issus de la boucle 1 examinés en boucle 2 (ajustement robuste + croissance d'ellipse). |
| `min_points_segment_candidate` | `usize` | `10` | `_minPointsSegmentCandidate` | Nombre minimal de points votants (*children*) requis pour tenter un ajustement LMeDs. |
| `thresh_robust_estimation_of_outer_ellipse` | `f32` | `30.0` | `_threshRobustEstimationOfOuterEllipse` | Multiplicateur sur la médiane LMeDs pour filtrer les points *inliers* de l'ellipse externe candidate. |
| `ellipse_growing_elliptic_hull_width` | `f32` | `2.3` | `_ellipseGrowingEllipticHullWidth` | Largeur (demi-épaisseur en pixels) du corridor elliptique pendant `ellipse_growing`. |
| `thr_median_distance_ellipse` | `f32` | `3.0` | `_thrMedianDistanceEllipse` | Distance polaire médiane maximale tolérée entre les points retenus et l'ellipse ajustée par Fitzgibbon. |
| `seed` | `u64` | `271_828` | `pcg32(271828)` | Graine du PRNG local `Pcg32` utilisée pour LMeDs (garantit le déterminisme strict, ADR-0005 / ADR-0031). |

### S5 — Assemblage et validation multi-couronnes

| Champ | Type | Défaut | Équivalent C++ | Rôle et impact |
| :--- | :---: | :---: | :--- | :--- |
| `search_for_another_segment` | `bool` | `true` | `_searchForAnotherSegment` | Active `is_another_segment` pour fusionner deux arcs complémentaires lorsque `0.25 < quality < 0.70`. |

### S7 — Coupes radiales, optimisation de centre et Orazio

| Champ | Type | Défaut | Équivalent C++ | Rôle et impact |
| :--- | :---: | :---: | :--- | :--- |
| `do_identification` | `bool` | `true` | `_doIdentification` | Si `false`, renvoie la localisation géométrique (`Unidentified`, ellipse externe et centre initial, dédupliquée inter-niveaux) sans rectification ni vote Orazio (ADR-0039). |
| `n_samples_outer_ellipse` | `usize` | `150` | `_nSamplesOuterEllipse` | Nombre maximal de points externes ordonnés angulairement retenus pour générer les coupes initiales. |
| `num_cuts_in_ident_step` | `usize` | `22` | `_numCutsInIdentStep` | Nombre maximal de coupes radiales sélectionnées uniformément (parmi celles ayant `var / var_max > 0.5`). |
| `num_samples_outer_edge_points_refinement` | `usize` | `20` | `_numSamplesOuterEdgePointsRefinement` | Nombre d'échantillons le long de la normale lors de l'affinement sous-pixel (`outer_edge_refinement`, `>= 2`). |
| `imaged_center_n_grid_sample` | `usize` | `5` | `_imagedCenterNGridSample` | Côté de la grille de recherche du centre imagé (doit être **impair et `>= 5`**, ex. `5`, `7`, `9`). |
| `imaged_center_neighbour_size` | `f32` | `0.20` | `_imagedCenterNeighbourSize` | Demi-largeur initiale de la fenêtre de recherche du centre dans le repère conditionné (fini et `> 0.0`). |
| `min_ident_proba` | `f32` | `1e-6` | `_minIdentProba` | Probabilité Orazio minimale pour classer le marqueur en `DetectionStatus::Reliable` (sinon `Unidentified`). |
| `sample_cut_length` | `usize` | `100` | `_sampleCutLength` | Nombre d'échantillons par coupe radiale rectifiée (`>= 2`, défaut `100`, ADR-0039). |
| `cuts_selection_trials` | `usize` | `500` | `_cutsSelectionTrials` | Champ conservé pour compatibilité JSON/API C++ sans effet actif (`select_cuts` utilise une sélection déterministe uniforme). |
| `use_lm_dif` | `bool` | `true` | `_useLMDIF` | Champ conservé pour compatibilité JSON/API C++ sans effet actif (l'optimisation utilise la grille multi-échelle fidèle au C++, ADR-0022). |

### Exécution CPU & maîtrise mémoire (extensions Rust)

| Champ | Type | Défaut | Rôle et impact |
| :--- | :---: | :---: | :--- |
| `num_threads` | `Option<usize>` | `None` | `None` = auto (pool global Rayon, tous les cœurs) ; `Some(1)` = exécution strictement séquentielle ; `Some(n)` = pool dédié de `n` threads. |
| `max_concurrent_images` | `usize` | `2` | En mode batch (`detect_batch` / CLI dossier), borne le nombre d'images en vol simultanément (`>= 1`) afin de limiter le pic RAM sur les images 24+ MP. |

---

## 2. Règles de validation (`Params::validate()`)

Les invariants suivants sont vérifiés avant toute détection (renvoie `CctagError::Config` en cas d'échec, ADR-0039) :

1. `num_threads != Some(0)` (utiliser `None` pour auto).
2. `max_concurrent_images >= 1`.
3. `n_crowns == 3 || n_crowns == 4`.
4. `number_of_multires_layers >= 1`, `number_of_processed_multires_layers >= 1` et `number_of_processed_multires_layers <= number_of_multires_layers`.
5. `imaged_center_n_grid_sample >= 5` et impair (`% 2 == 1`).
6. `canny_thr_low` et `canny_thr_high` finis, `canny_thr_low >= 0.0` et `canny_thr_low < canny_thr_high`.
7. `sample_cut_length >= 2`.
8. `num_samples_outer_edge_points_refinement >= 2`.
9. `imaged_center_neighbour_size` fini et `> 0.0`.

---

## 3. Constantes heuristiques nommées (héritées d'`alicevision/CCTag`)

Regroupées sur `Params` conformément à [ADR-0008](adr/0008-heuristiques-isolees.md) :

| Constante | Valeur | Signification |
| :--- | :---: | :--- |
| `Params::ABSOLUTE_MIN_REAL_SIZE` | `50.0` | Périmètre minimal absolu en pixels pleine résolution (`quality * real_perim`) en dessous duquel un candidat est rejeté. |
| `Params::REAL_SIZE_REJECTION` | 5 paliers `(qmax, lo, hi)` | Rejet progressif selon la qualité de couverture (`<= 0.35` si `>= 300`, `<= 0.45` si `[200, 300[`, `<= 0.50` si `[70, 200[`, `<= 0.96` si `[50, 70[`). |
| `Params::AXIS_RATIO_LOOSE_MIN / MAX` | `0.05` / `20.0` | Bornes du rapport `a / b` à l'étape S4 (création des candidats). |
| `Params::AXIS_RATIO_STRICT_MIN / MAX` | `0.125` / `8.0` | Bornes du rapport `a / b` en validation finale S5 (perspective max ~82°). |
| `Params::ASSEMBLY_SEARCH_RADIUS_FACTOR` | `2.5` | Rayon de recherche `flow_length * 2.5` pour assembler un second segment. |
| `Params::ASSEMBLY_FLOW_LENGTH_MIN / MAX_RATIO` | `0.666` / `1.5` | Tolérance de longueur de champ entre deux segments complémentaires. |
| `Params::ASSEMBLY_QUALITY_MIN / MAX` | `0.25` / `0.70` | Plage de qualité déclenchant la recherche d'un segment complémentaire. |
| `Params::RETRO_HULL_WIDTH` | `3.6` | Largeur du corridor elliptique lors de la validation S5 finale. |
| `Params::OUTLIER_MAX_ITERATIONS` | `60` | Sous-échantillonnage maximal (`max_size`) passé à LMeDs. |
| `Params::RETRO_OUTLIER_THRESHOLD` | `20.0` | Multiplicateur LMeDs lors de la rétro-projection S6 au niveau 0. |

---

## 4. Profils prêts à l'emploi

### Profil 1 — Défaut photogrammétrique (24 MP, 16 Go RAM)
- `Params::default()` : `n_crowns = 3`, `layers = 4`, `num_threads = None`, `max_concurrent_images = 2`.
- Ordre de grandeur en 24 MP : `~1,45 s/image`, pic RAM `~2,45 GiB` avec `max_concurrent_images = 2`.

### Profil 2 — Grands marqueurs proches de la caméra (`> 250 px` de rayon)
```json
{
  "n_crowns": 3,
  "number_of_multires_layers": 5,
  "number_of_processed_multires_layers": 5
}
```

### Profil 3 — Images peu contrastées ou sous-exposées
```json
{
  "canny_thr_low": 0.005,
  "canny_thr_high": 0.02,
  "thr_gradient_mag_in_vote": 1200
}
```
*(Attention : abaisser les seuils Canny augmente le nombre de points de contour et donc le temps de vote S3.)*

### Profil 4 — Machine contrainte en mémoire (8 Go RAM, photos 24–48 MP)
```json
{
  "num_threads": 4,
  "max_concurrent_images": 1
}
```

### Profil 5 — Localisation géométrique pure sans identification
```json
{
  "do_identification": false
}
```
Renvoie tous les candidats géométriques en `DetectionStatus::Unidentified` avec leur ellipse externe et centre initial.
