# ADR-0035 — Origine pixel cohérente au niveau 0 (suppression du `+0.5` à `L=0`)

- **Statut** : Accepté
- **Date** : 2026-12-18

## Contexte

Dans `alicevision/CCTag` (`CCTag.hpp:89`), lors de l'instanciation d'un marqueur candidat :

```cpp
_outerEllipse.setCenter( Point2d<Eigen::Vector3f>(_outerEllipse.center().x()+0.5f, _outerEllipse.center().y()+0.5f ) ); // todo@Lilian: + 0.5f
cctag::numerical::geometry::scale(_outerEllipse, _rescaledOuterEllipse, scale);
```

Ce `+0.5f` (`todo@Lilian: + 0.5f`) engendre une asymétrie géométrique entre niveaux de pyramide :

1. **Niveaux `L > 0`** : `rescaledOuterEllipse` avec `+0.5 * scale` ne sert qu'à initialiser la fenêtre de recherche de la rétro-projection S6 (`Multiresolution.cpp:336`, `selectEdgePointInEllipticHull`), puis `ellipseFitting` (`Multiresolution.cpp:374`) **remplace** `_rescaledOuterEllipse` à partir des points Canny entiers du niveau 0 (`0..W-1`), **sans** `+0.5`.
2. **Niveau `L = 0` (`scale = 1.0`)** : S6 ne s'exécute pas ; le décalage `+0.5f` reste donc appliqué de manière permanente sur l'ellipse externe utilisée pour l'optimisation de centre et l'identification S7, alors que `canny` (`filter_9x9`) et `bilinear` opèrent tous deux en coordonnées OpenCV centrées sur l'entier.

Conséquence observée sur les données réelles (`46` photos DSLR `6016×4000`, `268` marqueurs appariés) :
- Quand Rust et l'oracle C++ retiennent le **même niveau** (`200/268` cas), l'écart médian de centre est de **`0.0341 px`**.
- Quand l'un retient `L=0` et l'autre `L>0` (`68/268` cas), l'écart médian saute à **`0.2950 px`** (max `0.7063 px`), systématiquement orienté vers `(+0.20, +0.12) px` du côté `L=0` — y compris à l'intérieur du code C++ lui-même (`DSC_0368.JPG`, `id=0` à S5 identique : `L=0` donne `(946.625, 1079.546)` vs `L=1` `(946.336, 1079.102)`).

Mesure contrôlée sur mires synthétiques sur-échantillonnées `8×8` à vérité terrain exacte (centre connu en convention OpenCV, 3 couronnes) :

| Mire (vérité terrain) | C++ / Avant (`L=0`) | Après Rust (`L=0`) | Multi-niveaux (`layers=2`) Rust |
|-----------------------|--------------------:|-------------------:|--------------------------------:|
| Cercle `id=0` en `(128.0, 128.0)` | `0.2163 px` (C++ `0.2022 px`) | **`0.0537 px`** | `0.1470 px` (`L=1`) |
| Cercle `id=5` en `(128.3, 127.7)` | `0.2051 px` | **`0.1307 px`** | **`0.1307 px`** (`L=0`) |
| Ellipse `id=20` (`tilt=0.65, θ=0.4`) en `(128.3, 127.7)` | `0.2672 px` | **`0.0214 px`** | **`0.0214 px`** (`L=0`) |

De plus, `outer_ellipse.center` mesuré à `L=0` et à `L=1` concorde désormais à **`0.001 px`** près (`127.835` vs `127.836` sur `id=0`).

## Décision

Dans `crates/cctag-core/src/detect/assemble.rs` (`finalize_level_markers_with_rng`) :

- **Supprimer le décalage `+0.5`** lorsque `pyramid_level == 0` (`shift = 0.0`).
- **Conserver `+0.5`** uniquement lorsque `pyramid_level > 0` (`shift = 0.5`), où il sert de recentrage avant mise à l'échelle pour la recherche S6 sur le niveau 0 (après quoi S6 ré-ajuste l'ellipse sur les points Canny du niveau 0 sans décalage).

## Conséquences

- **Positif** :
  - Précision géométrique du centre nettement améliorée à `L=0` (erreur divisée par `4×` à `12×` sur vérité terrain).
  - Cohérence stricte du repère pixel entre `L=0` et `L>0` (suppression du biais `~0.2–0.5 px` entre niveaux pour la photogrammétrie).
- **Négatif / Écart assumé** :
  - Écart délibéré de `~0.15–0.38 px` par rapport à `alicevision/CCTag` sur les marqueurs retenus au niveau `L=0` (les golden tests `01.png` et `02.png` restent néanmoins sous `0.38 px` face à l'oracle).
  - Les étapes S1–S5 restent à 100 % identiques excepté la translation `rescaled` de `L=0` dans S5.
