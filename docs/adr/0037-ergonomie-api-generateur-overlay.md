# ADR-0037 — Ergonomie API (helpers, presets, entrées brutes), générateur SVG/PNG, CSV et feature `overlay`

- **Statut** : Accepté
- **Date** : 2026-12-18

> **Mise à jour (2026-12-20)** — la feature par défaut de `cctag-core` est aujourd'hui `default = ["parallel", "serde", "image-io", "pdf"]` (et non `["parallel"]`). `overlay` reste désactivée par défaut et activée par la CLI.

## Contexte

L'API initiale de `cctag-core` (`detect(&GrayImage, &Params)`) et de `cctag-cli` exigeait des appelants de manipuler manuellement :
- les détails internes de `DetectedMarker` (`ellipses.last()`, multiplication homogène `3×3` de `homography`) ;
- les 33 champs de `Params` sans profils métier ni méthodes *builder* ;
- des `image::GrayImage` déjà décodés (pas d'accès direct depuis un fichier, `DynamicImage`, ou tampon brut caméra `&[u8]` avec *stride* / RGB) ;
- un script externe pour générer des mires imprimables ou convertir les résultats en CSV ;
- un traceur d'overlay couleur codé uniquement dans `cctag-cli` (via `imageproc`).

## Décision

1. **Helpers sans dépendance (Pack 1)** :
   - `Ellipse` : `area()`, `eccentricity()`, `sample_points(n)`, `bounding_box()`.
   - `DetectedMarker` : `is_reliable()`, `outer_ellipse()`, `inner_ellipse()`, `image_to_plane()`, `plane_to_image()`, `quad_corners()`, `bounding_box()`.
   - `MarkerBank::identify_zero_based()` en complément de `identify()` (1-based conservé pour compatibilité C++).
2. **Presets & *builders* fluides sur `Params` (Pack 2)** :
   `new`, `three_crowns`, `four_crowns`, `for_large_markers`, `for_low_contrast`, `low_memory`, `localize_only` et `with_threads`, `with_max_concurrent_images`, `with_layers`, `with_seed`, `with_identification`.
3. **Entrées image flexibles (Pack 3)** :
   `detect_file`, `detect_image`, `detect_raw_gray` (supporte le `stride` caméra/FFI), `detect_raw_rgb`.
4. **Générateur de mires (Pack 4, `generator.rs`)** :
   `render_marker_gray` (sur-échantillonné `8×8`) et `render_marker_svg` (vectoriel en millimètres, 0 dépendance).
5. **Feature optionnelle `overlay` et améliorations CLI (Pack 5)** :
   - `overlay = []` dans `crates/cctag-core/Cargo.toml` (désactivée par défaut, 0 dépendance externe : Bresenham pur Rust + croix centrée + police bitmap `5×7` sur `image::RgbImage`).
   - `cctag-cli` active `features = ["overlay"]` (suppression de la dépendance `imageproc` dans la CLI), ajoute `--csv` et la sous-commande `cctag generate`.

## Conséquences

- **Positif** : API ergonomique comparable à AprilTag/ArUco tout en gardant `cctag-core` minimal par défaut (`default = ["parallel"]`), prêt pour un futur binding Python/C, et un binaire CLI autonome pour générer des cibles SVG/PNG et exporter en CSV/overlay couleur.
- **Négatif** : léger enrichissement de la surface publique de `cctag-core` (rétro-compatible à 100 % avec tout le code existant).
