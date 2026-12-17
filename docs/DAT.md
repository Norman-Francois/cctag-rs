# DAT — Document d'Architecture Technique

**Projet** : CCTag Rust · **Version** : 0.1 · **Date** : 2026-12-17

## 1. Objet et périmètre

Ce document décrit l'architecture du portage Rust de CCTag. Il couvre la structure du
workspace, le flux de données du pipeline de détection, les structures de données, la
stratégie de performance et de validation. Les décisions ponctuelles sont détaillées dans
les [ADR](adr/README.md).

**Hors périmètre v1** : bindings Python/R (l'API est conçue pour les accueillir), support
CUDA/GPU, lecture vidéo temps réel.

## 2. Contexte

CCTag identifie des marqueurs formés de `N` couronnes concentriques délimitées par `2N`
cercles. Sous perspective, ces cercles deviennent `2N` ellipses de **même centre image**.
L'identité est portée par les **ratios d'épaisseur** des couronnes, comparés à une banque
de signatures (32 entrées pour 3 couronnes, 128 pour 4).

Le pipeline de référence (C++, `alicevision/CCTag`) est :

```
image grise
  → pyramide gaussienne (traitement du niveau grossier au niveau fin)
  → Canny (contours + gradients)
  → vote sur les lignes de champ du gradient → seeds
  → liage convexe depuis chaque seed (flow component)
  → growing + ajustement d'ellipse externe + élimination d'outliers
  → assemblage de deux segments complémentaires (→ 2N arcs)
  → rétro-projection pleine résolution + déduplication
  → coupes radiales, optimisation sous-pixel du centre, matching banque → ID
```

## 3. Principes directeurs

1. **Compatibilité fonctionnelle** : la banque et les seuils sont reproduits à l'identique
   (f32), afin de décoder les marqueurs déjà imprimés (ADR-0003).
2. **Pur Rust** : `image`, `nalgebra`, `rayon`, `thiserror`, `serde`, `rand` ; `imageproc` uniquement en dev (ADR-0002, ADR-0014, ADR-0017).
3. **Déterminisme** : pas d'état global mutable, pas de `srand`, ordre de traitement stable
   (ADR-0004, ADR-0005).
4. **API stable et plate** : le `core` expose des structs de données et des tranches,
   jamais de types génériques ou de traits dans sa signature publique (ADR-0001).
5. **Isolation des héritages** : les heuristiques historiques nécessaires à la
   compatibilité sont conservées mais regroupées et nommées (ADR-0008).

## 4. Vue d'ensemble du workspace

| crate | rôle | dépendances notables |
|-------|------|----------------------|
| `cctag-core` | bibliothèque : types, paramètres, banque, pipeline S1–S7 | `image`, `nalgebra`, `rayon`, `thiserror`, `rand` |
| `cctag-cli` | binaire : E/S image, CLI, sorties JSON/CSV, overlay | `cctag-core`, `clap`, `serde_json` |

Dépendances inter-crates : `cctag-cli → cctag-core` uniquement. Le core ne connaît pas la CLI.

## 5. Architecture en couches

```
┌─────────────────────────────────────────────────────────────┐
│ API publique (lib.rs)  detect(GrayImage, &Params) -> Result │
├─────────────────────────────────────────────────────────────┤
│ identify/   coupes radiales · sous-pixel · matching banque │
│ detect/     vote · linking · growing · fitting · assembling │
│ image/      pyramide · Canny · collection de points        │
├─────────────────────────────────────────────────────────────┤
│ geom/       Point2 · EdgePoint · Ellipse · Homography      │
│ bank.rs     tables de ratios + identify()                   │
│ params.rs   Paramètres (valeurs par défaut de Params.hpp)  │
└─────────────────────────────────────────────────────────────┘
```

Chaque couche ne dépend que des couches inférieures. Les étapes S1–S7 sont des modules
indépendants, testables isolément avec des images synthétiques.

## 6. Structures de données clés

- `GrayImage` : `image::GrayImage` (`ImageBuffer<Luma<u8>, Vec<u8>>`).
- `Point2` : `{ x: f32, y: f32 }` — pas de coordonnée homogène `w` (ADR-0007).
- `EdgePoint` : position sous-pixel, gradient `(gx, gy)`, magnitude, votes reçus,
  appartenance à un segment. Stocké dans une collection indexée (ADR-0010).
- `Ellipse` : centre, demi-axes `a ≥ b`, angle, forme conique 3×3 dérivée. Les
  invariants sont garantis par le constructeur (ADR-0007).
- `Candidate` : seed, segment convexe, enfants filtrés, ellipse externe, score, label.
- `DetectedMarker` : ID, centre, ellipses, homographie, qualité, statut typé (ADR-0009).
- `Params` : tous les paramètres de `Params.hpp`, sérialisables via `serde` (ADR-0004).
- `MarkerBank` : `Vec<[f32; 5]>` / `Vec<[f32; 7]>` embarqués, `identify()` euclidien.

## 7. API publique

```rust
pub fn detect(image: &GrayImage, params: &Params) -> Result<Vec<DetectedMarker>>;
pub fn detect_with_bank(image: &GrayImage, params: &Params, bank: &MarkerBank)
    -> Result<Vec<DetectedMarker>>;
```

Types publics : `Params`, `MarkerBank`, `DetectedMarker`, `DetectionStatus`, `CctagError`,
`Ellipse`, `Point2`. Aucun lifetime, generic ou trait object n'apparaît dans ces signatures :
une future crate `cctag-ffi` pourra exposer des fonctions `extern "C"` puis PyO3/extendr
sans modifier le core.

## 8. Performance

- `f32` partout : correspondance avec Eigen et SIMD efficace (ADR-0003).
- `rayon` réservé aux futures boucles indépendantes (seeds, candidats), avec réductions
  explicites et **sans mutex global** (ADR-0005).
- Canny 9x9 exact, descente de champ Bresenham et pyramide bilinéaire : priorité
  à la fidélité vis-à-vis de l'oracle (ADR-0014, ADR-0016).
- Outliers filtrés par LMeDs déterministe semé par `Params::seed` (ADR-0017).
- Points référencés par indices `u32` dans des `Vec` contigus : pas de pointeurs nus,
  meilleure localité cache (ADR-0010).
- La pyramide traite les niveaux du plus grossier au plus fin ; les candidats retenus
  sont réévalués en pleine résolution uniquement à la fin (S6).
- Les seuils et constantes sont des associés nommés de `Params`, jamais des littéraux
  éparpillés (ADR-0008).

## 9. Tests et validation

- **Tests unitaires** par module (banque, ellipse fitting, Canny, vote) sur données
  synthétiques contrôlées.
- **Golden tests** : images de `fixtures/` avec résultats attendus (nombre de marqueurs,
  IDs, centres à tolérance px).
- **Oracle de développement** : l'implémentation C++ peut être exécutée à part pour
  comparer les sorties ; elle n'est **jamais** une dépendance du core ni des tests CI
  (ADR-0012). Le script `scripts/compare.py` calcule précision, rappel, IDs et erreur
  de centre (ADR-0015, `docs/ORACLE.md`).
- **Propriétés** : déterminisme (deux exécutions identiques), invariance à l'ordre des
  seeds pour le résultat final, IDs de la banque exacts.

## 10. Évolutions futures

1. `cctag-ffi` : API C abstraite → PyO3/maturin (Python) et extendr (R).
2. Paramètres de détection exposés via `serde` (CLI → fichier de config).
3. Backend GPU optionnel, branché derrière le module `image/` sans toucher au pipeline.
4. Générateur de marqueurs (impression) réutilisant la banque.

## 11. Feuille de route de fidélisation

| Phase | Contenu | État |
|-------|---------|------|
| 0 | Oracle et métriques (`scripts/compare.py`, `docs/ORACLE.md`) | ✅ |
| 1 | Canny 9x9 exact, magnitude L2, seuils `*256`, thinning LUT, pyramide bilinéaire | ✅ |
| 2 | Vote fidèle : `gradientDirectionDescent` / `updateXY`, test d'angle strict | ✅ |
| 3 | Flow components : LMeDs déterministe, assemblage des `2N` anneaux, croissance circulaire de secours | ✅ (contrôles assouplis, ADR-0018) |
| 4 | Rétro-projection pleine résolution fidèle (`selectEdgePointInEllipticHull`) | ✅ |
| 5 | Homographie exacte, grille réelle, Orazio probabiliste | ✅ (`outerEdgeRefinement` et golden tests restants) |
| 6 | Post-traitement `update()`/`isEqual`, statuts | ✅ |
| 7 | Calibration à 99,9 % sur les images officielles | ⬜ |
| 8 | Benchmarks, `rayon`, nettoyage des ADR historiques | ⬜ |

Correctifs majeurs : les points de contour ne sont plus tronqués spatialement
(ADR-0021), l'optimisation du centre suit la grille réelle du C++ et non un LM
inexistant (ADR-0022), la décision d'ID est probabiliste (ADR-0023) et la CLI
n'affiche que les marqueurs fiables par défaut (ADR-0024).

## 12. ADR

Voir [docs/adr/README.md](adr/README.md).
