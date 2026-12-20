> **Note** : Documentation française (dernière synchronisation : 2026-12-20). La référence maintenue en priorité est le site anglais (`docs/en/`).

# DAT — Document d'Architecture Technique

**Projet** : CCTag Rust · **Version** : 0.5 · **Date** : 2026-12-19

## 1. Objet et périmètre

Ce document décrit l'architecture du portage Rust de CCTag (`alicevision/CCTag`, commit
`76f79a21d40cb311842947777b6dc59d3a9cc759`). Il couvre la structure du workspace, le flux de
données du pipeline de détection S1–S7, les structures de données, la stratégie de performance et
la validation étape par étape à ≥ 99,9 %. Les décisions ponctuelles sont détaillées dans les
[ADR](adr/README.md).

**Hors périmètre v1** : support CUDA/GPU, lecture vidéo temps réel (les bindings Python `cctag-py` / `cctag-rs` sont désormais fournis séparément hors workspace Cargo par défaut, cf. ADR-0038).

## 2. Contexte

CCTag identifie des marqueurs formés de `N` couronnes concentriques délimitées par `2N`
cercles. Sous perspective, ces cercles deviennent `2N` ellipses de **même centre image**.
L'identité est portée par les **ratios d'épaisseur** des couronnes, comparés à une banque
de signatures (32 entrées `0..31` pour 3 couronnes, 128 entrées `0..127` pour 4).

Le pipeline de référence (C++, `alicevision/CCTag`) est :

```
image grise
  → S1 : pyramide bilinéaire INTER_LINEAR (traitement du niveau grossier au niveau fin)
  → S2 : Canny 9x9 + thinning LUT → EdgePointCollection (x, y, dx, dy)
  → S3 : descente de champ Bresenham + vote sur 2N-1 sauts → seeds
  → S4 : liage convexe local + children + LMeDs (Pcg32) + ellipse growing + Fitzgibbon
  → S5 : assemblage (score max + isAnotherSegment) + addCandidateFlowtoCCTag strict + validation
  → S6 : rétro-projection pleine résolution (scan horizontal + LMeDs + Fitzgibbon)
  → S7 : coupes radiales (gradients Canny réels), grille conditionnée, Orazio log-sum-exp,
         ellipses concentriques normalisées, déduplication 2 passes isEqual → IDs 0-based
```

## 3. Principes directeurs

1. **Compatibilité fonctionnelle et amélioration assumée** : la banque, les seuils et les algorithmes S1–S7 sont
   reproduits à l'identique (`f32`) afin de décoder les marqueurs officiels (ADR-0003, ADR-0030–0033), avec une
   correction d'origine pixel cohérente à `L=0` (suppression du `+0.5` asymétrique de `CCTag.hpp:89`, ADR-0035)
   et les correctifs de parité S2–S7 et de validation `Params` (ADR-0039).
2. **Pur Rust** : `image`, `nalgebra`, `thiserror`, `serde` dans `cctag-core` (`Pcg32` embarqué sans
   dépendance `rand` — ADR-0031), avec parallélisme optionnel `rayon` (feature `parallel` activée par
   défaut, désactivable via `--no-default-features` — ADR-0036) ; `imageproc` uniquement en dev et dans la CLI (ADR-0002, ADR-0014).
3. **Déterminisme** : pas d'état global mutable, `Pcg32` local semé par `Params::seed = 271828`,
   ordre de traitement stable (ADR-0004, ADR-0005, ADR-0031).
4. **API stable et plate** : le `core` expose des structs de données et des tranches,
   jamais de types génériques ou de traits dans sa signature publique (ADR-0001).
5. **Isolation des héritages** : les heuristiques historiques nécessaires à la
   compatibilité sont conservées mais regroupées et nommées (ADR-0008).

## 4. Vue d'ensemble du workspace

| crate | rôle | dépendances notables |
|-------|------|----------------------|
| `cctag-core` | bibliothèque : types, paramètres, banque, générateur, pipeline S1–S7 | `image`, `nalgebra`, `thiserror`, `serde`, `rayon` (optionnel) ; feature `overlay` sans dépendance |
| `cctag-cli` | binaire : E/S image/batch, génération mires, JSON/CSV/overlay/stats | `cctag-core` (`overlay`), `clap`, `rayon`, `serde`, `serde_json` |
| `cctag-py` *(exclu du workspace par défaut)* | bindings Python `cctag` (PyO3 + `rust-numpy`, `abi3-py39`) | `cctag-core` (`parallel`, `overlay`), `pyo3`, `numpy`, `image` |

Dépendances inter-crates : `cctag-cli → cctag-core` et `cctag-py → cctag-core`. Le core ne connaît ni la CLI ni Python.

## 5. Architecture en couches

```
┌─────────────────────────────────────────────────────────────┐
│ API publique (lib.rs)  detect(GrayImage, &Params) -> Result │
├─────────────────────────────────────────────────────────────┤
│ identify/   coupes (OuterPoint) · grille · Orazio 0-based   │
│ detect/     vote · flow · fitting (Fitzgibbon/Pcg32) ·      │
│             assemble (LevelMarker) · reproject · pipeline   │
│ image/      pyramide INTER_LINEAR · Canny 9x9 · EdgePoints  │
├─────────────────────────────────────────────────────────────┤
│ geom/       Point2 · EdgePoint · Ellipse (from_conic norm.) │
│ bank.rs     tables de ratios + identify() (1-based)         │
│ params.rs   Paramètres (valeurs par défaut de Params.hpp)   │
└─────────────────────────────────────────────────────────────┘
```

Chaque couche ne dépend que des couches inférieures. Les étapes S1–S7 sont des modules
indépendants, inspectables via l'exemple `dump_stages`.

## 6. Structures de données clés

- `GrayImage` : `image::GrayImage` (`ImageBuffer<Luma<u8>, Vec<u8>>`).
- `Point2` : `{ x: f32, y: f32 }` — pas de coordonnée homogène `w` (ADR-0007).
- `EdgePoint` : position, gradient `(gx, gy)`, magnitude, votes reçus, longueur de champ.
  Stocké dans `EdgePointCollection` indexée à grille compacte `u32` (`u32::MAX` = vide, `4 o/px`, ADR-0010, ADR-0036).
- `Ellipse` : centre, demi-axes `a ≥ b`, angle, forme conique 3×3 dérivée, `from_conic`
  normalisée selon `computeParameters`, `rasterize_perimeter`, `is_in_ellipse` (ADR-0007, ADR-0030).
- `Candidate` / `LevelMarker` : état intermédiaire S4–S5 par niveau de pyramide.
- `OuterPoint` : `{ pos: Point2, grad: Point2 }` conservant le gradient Canny réel pour S7.
- `DetectedMarker` : ID **0-based** (`0..31` / `0..127`, ADR-0033), centre, 2N ellipses,
  homographie, qualité, statut typé (ADR-0009).
- `Params` : tous les paramètres de `Params.hpp` (`seed = 271828`), plus `num_threads: Option<usize>` et
  `max_concurrent_images: usize` (défaut `2`), sérialisables via `serde` (ADR-0004, ADR-0036).
- `MarkerBank` : `Vec<[f32; 5]>` / `Vec<[f32; 7]>` embarqués, `identify()` euclidien (1-based).

## 7. API publique

```rust
pub fn detect(image: &GrayImage, params: &Params) -> Result<Vec<DetectedMarker>>;
pub fn detect_with_bank(image: &GrayImage, params: &Params, bank: &MarkerBank)
    -> Result<Vec<DetectedMarker>>;
pub fn detect_file(path: impl AsRef<Path>, params: &Params) -> Result<Vec<DetectedMarker>>;
pub fn detect_image(image: &DynamicImage, params: &Params) -> Result<Vec<DetectedMarker>>;
pub fn detect_raw_gray(data: &[u8], width: u32, height: u32, stride: usize, params: &Params)
    -> Result<Vec<DetectedMarker>>;
pub fn detect_raw_rgb(data: &[u8], width: u32, height: u32, params: &Params)
    -> Result<Vec<DetectedMarker>>;
pub fn detect_raw_bgr(data: &[u8], width: u32, height: u32, params: &Params)
    -> Result<Vec<DetectedMarker>>;
pub fn detect_raw_rgba(data: &[u8], width: u32, height: u32, params: &Params)
    -> Result<Vec<DetectedMarker>>;
pub fn detect_raw_bgra(data: &[u8], width: u32, height: u32, params: &Params)
    -> Result<Vec<DetectedMarker>>;
pub fn color_buffer_to_gray(data: &[u8], width: u32, height: u32, channels: usize, bgr: bool)
    -> Result<GrayImage>;
pub fn detect_batch(images: &[&GrayImage], params: &Params)
    -> Result<Vec<Result<Vec<DetectedMarker>>>>;
pub fn detect_batch_with_bank(images: &[&GrayImage], params: &Params, bank: &MarkerBank)
    -> Result<Vec<Result<Vec<DetectedMarker>>>>;
pub fn render_marker_gray(id: usize, n_crowns: usize, size_px: u32, margin_ratio: f32)
    -> Result<GrayImage>;
pub fn render_marker_gray_with_cross(id: usize, n_crowns: usize, size_px: u32, margin_ratio: f32, add_cross: bool)
    -> Result<GrayImage>;
pub fn render_marker_svg(id: usize, n_crowns: usize, outer_radius_mm: f32, margin_mm: f32, show_id_label: bool)
    -> Result<String>;
pub fn render_marker_svg_with_cross(id: usize, n_crowns: usize, outer_radius_mm: f32, margin_mm: f32, show_id_label: bool, add_cross: bool)
    -> Result<String>;
```

Types publics : `Params`, `MarkerBank`, `DetectedMarker`, `DetectionStatus`, `CctagError`,
`Ellipse`, `Point2`. Aucun lifetime, generic ou trait object n'apparaît dans ces signatures :
une future crate `cctag-ffi` pourra exposer des fonctions `extern "C"` puis PyO3/extendr
sans modifier le core.

## 8. Performance

- `f32` partout : correspondance avec Eigen et SIMD efficace (ADR-0003).
- Canny 9x9 exact, descente de champ Bresenham et pyramide bilinéaire : fidélité exacte
  vis-à-vis de l'oracle (ADR-0014, ADR-0016).
- Outliers filtrés par LMeDs déterministe avec `Pcg32` local semé par `Params::seed`
  (ADR-0017, ADR-0031).
- Points référencés par indices `u32` dans des `Vec` contigus : pas de pointeurs nus,
  meilleure localité cache (ADR-0010).
- Parallélisme CPU déterministe (`rayon`, ADR-0036) activable/bornable via `Params::num_threads` et
  `Params::max_concurrent_images` (défaut `2`) : parallélisme par lignes sur S1 (`downsample_2`) et S2
  (`filter_9x9`, magnitude, thinning), parallèle + réduction ordonnée `0..n` en S3 (`vote`), et parallèle en
  S7 (`identify_prepared`), avec sortie bit-à-bit identique à l'exécution séquentielle.
- Maîtrise RAM 24 MP : grille `EdgePointCollection` `4 o/px`, traitement niveau par niveau sans clone d'image/carte,
  libération immédiate des tampons S2/pyramide → pic RSS `~760 MiB` sur une photo 24 MP (`2,10 s` vs `7,06 s` en `-j 1`,
  `3,37×`) et `~2,45 GiB` en batch 24 MP (`~1,45 s/image`).
- Les seuils et constantes sont des associés nommés de `Params` (ADR-0008).

## 9. Tests et validation

- **Tests unitaires** (`cctag-core`) : banque, normalisation conique, Fitzgibbon (rejet des ellipses imaginaires),
  `Pcg32`, LMeDs (y compris ellipses parfaites), Canny (bordure amincie), vote (`field_descent`, `angle_ok`, chaînes
  partielles rejetées, seeds uniques), liage convexe, rétro-projection S6, coupes/`sample_cut_length`, Orazio,
  déduplication `update_markers` (dont mode localisation seule), `Params::validate` et `overlay` (ADR-0039).
- **Tests synthétiques** (`crates/cctag-core/tests/synthetic.rs`) : génération exacte `r_i = r_outer / ratio`,
  vérification ID 0-based, centre `< 0,6 px`, 6 ellipses, et vérité terrain sur-échantillonnée `8×8`
  (`L=0` `< 0,16 px` et multi-niveaux `< 0,20 px`, ADR-0035, ADR-0039).
- **Golden tests** (`crates/cctag-core/tests/golden_images.rs`) : validation sur `fixtures/golden/01.png`
  (5/5 marqueurs : IDs `[0, 15, 16, 19, 20]`, erreur moyenne `0,2074 px`) et `02.png` (6/6 marqueurs :
  IDs `[6, 11, 16, 17, 22, 25]`, erreur moyenne `0,2436 px`), ainsi que parité bit à bit séquentiel/parallèle.
- **Oracle étape par étape** (ADR-0012, ADR-0015, ADR-0034, `docs/fr/ORACLE.md`) :
  `scripts/compare_stages.py` et `scripts/compare.py` vérifient :
  - S1 (pyramide) : `1.00000` sur tous les niveaux (`01.png` et `02.png`) ;
  - S2 (Canny `dx`/`dy`/`edges`) : `1.00000` sur tous les niveaux ;
  - S3 (`before`/`after`/`votes`/`seeds`) : `1.0000` sur tous les niveaux ;
  - S5 (marqueurs par niveau) : décomptes identiques (`4,5,0,0` et `6,3,1,0`) ;
  - S7 (marqueurs fiables) : précision `1.0000`, rappel `1.0000`, erreur centre max `0,35 px` (`01.png`)
    et `0,38 px` (`02.png`, intégrant l'écart volontaire `-0,5 px` à `L=0` de l'ADR-0035).

## 10. Évolutions futures

1. Bindings `cctag-ffi` (C) / `extendr` (R), en complément du binding Python `cctag-py` (ADR-0038).
2. Paramètres de détection exposés via `serde` (CLI → fichier de config).
3. Backend GPU optionnel, branché derrière le module `image/` sans toucher au pipeline.

## 11. Feuille de route de fidélisation

| Phase | Contenu | État |
|-------|---------|------|
| 0 | Oracle et métriques (`scripts/compare.py`, `docs/fr/ORACLE.md`, fixtures officielles) | ✅ |
| 1 | Canny 9x9 exact, magnitude L2, seuils `*256`, thinning LUT, pyramide `INTER_LINEAR` | ✅ |
| 2 | Vote fidèle : `gradientDirectionDescent` / `updateXY`, chaînes complètes | ✅ |
| 3 | Flow components : `Pcg32`, LMeDs, Fitzgibbon, ellipse growing, `addCandidateFlowtoCCTag` | ✅ |
| 4 | Rétro-projection pleine résolution fidèle (`select_edge_points_in_hull`) | ✅ |
| 5 | Coupes exactes (`OuterPoint`), grille conditionnée, `from_conic` normalisée, Orazio | ✅ |
| 6 | Assemblage (`score max`), déduplication 2 passes `isEqual`, IDs 0-based | ✅ |
| 7 | Calibration ≥ 99,9 % étape par étape (`compare_stages.py`, `compare.py`, golden tests) | ✅ |
| 8 | Parallélisme CPU déterministe (`rayon`), API batch, CLI multi-fichiers et maîtrise RAM | ✅ |

## 12. ADR et documentation associée

- Index des décisions d'architecture : [docs/adr/README.md](adr/README.md).
- Documentation utilisateur & CLI : [docs/fr/GUIDE_UTILISATEUR.md](GUIDE_UTILISATEUR.md).
- Guide développeur Rust : [docs/fr/GUIDE_API_RUST.md](GUIDE_API_RUST.md).
- Guide développeur Python : [docs/fr/GUIDE_API_PYTHON.md](GUIDE_API_PYTHON.md).
- Référence des 33 paramètres : [docs/fr/REFERENCE_PARAMETRES.md](REFERENCE_PARAMETRES.md).
- Détail mathématique & ingénierie S1–S7 : [docs/fr/ALGORITHME_ET_TECHNIQUE.md](ALGORITHME_ET_TECHNIQUE.md).
- Documentation web générable via `cargo doc --no-deps --workspace --open`.
