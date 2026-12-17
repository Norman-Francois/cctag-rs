# ADR-0002 — Dépendances 100 % Rust, pas d'OpenCV natif dans le core

- **Statut** : Accepté
- **Date** : 2026-12-17

## Contexte

Le C++ original dépend d'OpenCV (`cv::Mat`, Canny, morphology), de Boost, TBB et
optionnellement CUDA. Ces dépendances natives compliquent le déploiement, les bindings
et renoncent aux garanties de Rust (sécurité mémoire, reproductibilité des builds).

## Décision

Le core n'utilise **que** des crates Rust :

- `image` : décodage/encodage et buffers d'image ;
- `imageproc` : primitives de filtrage, gradient, morphologie, NMS ;
- `nalgebra` : algèbre linéaire (SVD, eigen, systèmes) ;
- `rayon` : parallélisme data ;
- `thiserror`, `serde`, `rand` : erreurs, configuration, RNG local.

OpenCV n'est autorisé **que comme oracle de développement**, hors du workspace et hors
CI (ADR-0012).

## Conséquences

- Positif : `cargo build` suffit, aucun SDK système, Cross-compilation et WASM possibles.
- Positif : bindings Python/R sans dépendance native croisée.
- Négatif : le Canny d'`imageproc` n'est pas bit-identique à OpenCV ; seuils à recalibrer
  (ADR-0006).
- Négatif : certaines primitives (LM, fitting de conique contraint) restent à écrire,
  isolées dans des modules dédiés.

## Alternatives écartées

- **Crate `opencv` (bindings)** : fidélité maximale mais dépendance système lourde et
  incompatible avec l'objectif de portabilité.
- **Réécrire toutes les primitives** : coût élevé et risque d'erreurs ; les crates
  choisies sont mûres et testées.
