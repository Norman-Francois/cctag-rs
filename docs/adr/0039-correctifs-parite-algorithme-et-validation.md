# ADR-0039 — Correctifs de parité algorithmique S2–S7 et durcissement de la validation

- **Statut** : Accepté
- **Date** : 2026-12-19

## Contexte

Un audit complet du pipeline S2–S7, de la configuration `Params`, de la documentation API et du rendu `overlay` a identifié plusieurs écarts résiduels par rapport à `alicevision/CCTag` ainsi que des cas limites numériques et géométriques :

- **S2 (`canny.rs`)** : l'amincissement (*thinning*) ne remettait pas à zéro la bordure de `1 px` sur `edges`, laissant des contours de bord non amincis incohérents avec le tampon `temp`.
- **S3 (`vote.rs`)** : `field_descent` ne relisait pas le gradient au nouveau pixel `(x, y)` après le premier `update_xy` et ne vérifiait pas les bornes ni un éventuel produit scalaire nul ; `angle_ok` ne multipliait pas `threshold` non nul par `pa.magnitude * pb.magnitude`.
- **S4 (`flow.rs`, `fitting.rs`)** : `link_direction` calculait `average_vote` sur `segment.len()` après insertion au lieu de la longueur de branche avant incrémentation, et tronquait la mauvaise extrémité en `dir < 0` (`push_front`) ; le calcul `received * received` risquait un débordement `i32` ; `svd_2x2_sym` / `fit_ellipse_points` masquaient les valeurs propres négatives via `.abs()` au lieu de rejeter les ellipses imaginaires ; LMeDs rejetait les ellipses parfaites lorsque `best_median == 0.0`.
- **S5–S6 (`assemble.rs`, `reproject.rs`, `pipeline.rs`)** : `assemble` était un no-op non déprécié ; `select_edge_points_in_hull` visitait deux fois la ligne centrale `y = y_center` ; `prepare_marker` ne remettait pas à l'échelle niveau 0 `center_img` et `fallback_outer_points` en cas d'échec de `refine_outer_ellipse` à `pyramid_level > 0` ; `update_markers` ne dédupliquait pas les marqueurs `Unidentified` recouvrants en mode localisation seule (`!do_identification`).
- **S7 (`identify/*`)** : `rectify_signal` ne réinitialisait pas `cut.out_of_bounds`, si bien qu'un candidat de grille hors cadre pouvait invalider définitivement une coupe ; `orazio::vote` votait pour l'ID `0` quand `max_logp` était non fini ; `SIGNAL_LENGTH = 100` était codé en dur au lieu d'honorer `params.sample_cut_length`.
- **Validation & API (`params.rs`, `lib.rs`, `overlay.rs`)** : `Params::validate` acceptait des bornes dégénérées (`0` couche pyramide, grille `< 5`, `canny_thr_low < 0` ou non fini, `sample_cut_length < 2`, etc.) ; la documentation de `DetectedMarker::quality` était imprécise ; `overlay::draw_markers` paniquait sur les très petites images (`max_x < 2` ou `max_y < 2`).

## Décision

Corriger l'ensemble de ces points selon une démarche TDD stricte (un test de régression dédié par anomalie) :

1. **S2 (`image/canny.rs`)** : dans `thin`, mettre à zéro la bordure de `1 px` (lignes `0` et `h - 1`, colonnes `0` et `w - 1`) après la passe 2.
2. **S3 (`detect/vote.rs`)** :
   - Dans `field_descent`, après le premier `update_xy`, vérifier `0 <= x < w && 0 <= y < h` (retour `None` hors limites), lire `(dx2, dy2)` au nouveau pixel `cur = y * width + x`, tester `dx2² + dy2² > threshold_squared`, et ne mettre à jour `(dx, dy)` que si `flip != 0` et la composante majeure est non nulle (évite `0/0` → `NaN` et `/0` → `Inf`).
   - Dans `angle_ok`, conserver `-(pa.gx * pb.gx + pa.gy * pb.gy) >= 0.0` quand `threshold == 0.0`, et comparer à `threshold * pa.magnitude * pb.magnitude` sinon.
3. **S4 (`detect/flow.rs`, `detect/fitting.rs`)** :
   - Dans `link_direction`, suivre `branch_len` (initialisé à `1` pour le *seed*) pour calculer `average_vote` avant incrémentation ; pour `iterations == MAX_LENGTH || stop == -2`, marquer `take(len - window)` si `dir > 0` et `skip(window)` si `dir < 0`.
   - Dans `build_candidates_with_rng`, accumuler `received: usize` et calculer `(received as f32) * (received as f32) / voted as f32`.
   - Dans `svd_2x2_sym` / `fit_ellipse_points`, supprimer `.abs()` sur les valeurs propres et rejeter toute valeur propre non finie ou `<= 0.0` avec `Err(CctagError::EllipseFitting(...))`.
   - Dans `robust_outlier_removal_with_rng`, utiliser `distance <= threshold * best_median.max(f32::EPSILON)`.
4. **S5–S6 (`detect/assemble.rs`, `detect/reproject.rs`, `detect/pipeline.rs`)** :
   - Marquer `assemble` comme `#[deprecated(note = "no-op conservé pour compatibilité; utiliser finalize_level_markers_with_rng")]`.
   - Dans `select_edge_points_in_hull`, démarrer la boucle descendante à `y_center - 1` quand `y_center < h` (ou `h - 1` quand `y_center >= h`).
   - Dans `prepare_marker`, si `pyramid_level > 0` et que `refine_outer_ellipse` renvoie `None`, multiplier `center_img` et chaque `OuterPoint::pos` de `fallback_outer_points` par `level_marker.scale`.
   - Dans `update_markers`, dédupliquer aussi les marqueurs `Unidentified` qui se recouvrent lorsque `!params.do_identification`, tout en conservant la déduplication `Reliable` uniquement lorsque `params.do_identification == true`.
5. **S7 (`identify/cut.rs`, `identify/optimize.rs`, `identify/orazio.rs`)** :
   - Réinitialiser `cut.out_of_bounds = false` au début de `rectify_signal`.
   - Ignorer la coupe (`continue`) dans `orazio::vote` lorsque `!max_logp.is_finite()`.
   - Remplacer la constante figée `SIGNAL_LENGTH = 100` par `params.sample_cut_length` (défaut conservé à `100`) dans `collect_cuts`, `rectify_signal`, `rectify_all`, `cost_function`, `optimize_one_step` et `refine_conic_family`.
6. **Configuration, API et overlay (`params.rs`, `lib.rs`, `overlay.rs`)** :
   - Durcir `Params::validate` : rejeter `number_of_multires_layers == 0`, `number_of_processed_multires_layers == 0`, `imaged_center_n_grid_sample < 5` (toujours impair), `canny_thr_low < 0.0` ou non fini, `canny_thr_high` non fini, `sample_cut_length < 2`, `num_samples_outer_edge_points_refinement < 2`, et `imaged_center_neighbour_size <= 0.0` ou non fini.
   - Documenter explicitement `use_lm_dif`, `cuts_selection_trials` et `max_edges` comme champs conservés pour compatibilité JSON/API sans effet actif.
   - Corriger la documentation de `DetectedMarker::quality` (`1.0 / residual` si identifié, `scale * sum(normGradient)` si `!do_identification`).
   - Dans `overlay.rs`, borner `min_x = 2.min(max_x)` et `min_y = 2.min(max_y)` avant `.clamp(...)`.

## Conséquences

- **Positif** :
  - Parité améliorée face à l'oracle C++ sur les fixtures officielles (`golden_images.rs`, `11/11` marqueurs fiables, parité bit à bit séquentiel/parallèle préservée) :
    - `01.png` (`5/5`) : erreur moyenne de centre réduite de **`0,3075 px` → `0,2074 px` (`-33 %`)** (`id 0`: `0,1776 → 0,0998 px`, `id 15`: `0,2126 → 0,0917 px`, `id 16`: `0,5444 → 0,1676 px`, `id 19`: `0,3831 → 0,2865 px`, `id 20`: `0,2197 → 0,3914 px`).
    - `02.png` (`6/6`) : erreur moyenne de centre réduite de **`0,2597 px` → `0,2436 px`** (`id 16`: `0,2315 → 0,1044 px`).
  - Élimination des risques de `NaN`, débordement `i32`, ellipses imaginaires, votes ID `0` parasites, empoisonnement de coupes hors cadre et panic `overlay` sur petites images.
  - `params.sample_cut_length` est désormais réellement pris en compte et `Params::validate` bloque les configurations dégénérées en amont.
- **Négatif / Points d'attention** :
  - `Params::validate` rejette désormais certaines configurations limites (ex. `imaged_center_n_grid_sample = 3`, `number_of_multires_layers = 0`, `sample_cut_length < 2`).
  - Sur la mire synthétique multi-niveaux `id = 5` (`layers = 2`), après correction conjointe de `field_descent` et de la non-duplication S6, le niveau `L=1` (`quality = 2,0975`, erreur `0,1888 px`) devance de `0,15 %` le niveau `L=0` (`quality = 2,0943`, erreur `0,1308 px`), tout en restant sous `0,20 px`.
