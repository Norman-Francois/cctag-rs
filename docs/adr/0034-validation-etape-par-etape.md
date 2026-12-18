# ADR-0034 — Harnais oracle C++ autonome et validation étape par étape à 99,9 %

- **Statut** : Accepté — complète ADR-0012 et ADR-0015
- **Date** : 2026-12-18

## Contexte

La compilation du binaire `./detection` d'`alicevision/CCTag` exige OpenCV, Eigen et Boost, absents de l'environnement standard. Il fallait néanmoins vérifier chaque étape S1–S7 individuellement (et pas uniquement la sortie finale) à ≥ 99,9 %.

## Décision

- Utiliser un harnais C++ autonome hors dépôt (`/tmp/cctag_oracle/oracle.cpp` + `linalg.hpp` + `pcg_random.hpp` issu d'`alicevision/CCTag`) exécutant fidèlement S1–S7 et exportant les sorties binaires/JSON intermédiaires par niveau de pyramide.
- Ajouter l'exemple `crates/cctag-core/examples/dump_stages.rs` côté Rust (sans alourdir l'API publique de `cctag-core`) et le script `scripts/compare_stages.py` comparant S1 (`uint8`), S2 (`dx/dy/edges`), S3 (`before/after/votes/seeds`), S4/S5 (candidats) et S7 (marqueurs, centres, demi-axes).
- Ancrer les résultats vérifiés de l'oracle dans `crates/cctag-core/tests/golden_images.rs` et `tests/synthetic.rs` pour l'intégration continue sans dépendance C++.

## Conséquences

- Positif : validation automatisée et reproductible de chaque étape S1–S7 à ≥ 99,9 %, tout en gardant `cargo test` 100 % pur Rust (ADR-0002, ADR-0012).
- Négatif : l'exemple `dump_stages` doit rester synchronisé si la structure interne des modules `detection` évolue.
