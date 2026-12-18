# ADR-0031 — Ajustement direct de Fitzgibbon et PRNG `Pcg32` local

- **Statut** : Accepté — complète ADR-0013 et ADR-0017
- **Date** : 2026-12-18

## Contexte

1. L'ajustement d'ellipse utilisait une SVD algébrique 6 colonnes sans contrainte `4ac - b² > 0`, divergeant sur des arcs partiels et lors de l'ellipse growing.
2. Le LMeDs et `isAnotherSegment` utilisaient `SmallRng` (crate `rand`) avec `seed = 1`, alors que `alicevision/CCTag` utilise `pcg32` (`Statistic.cpp:18`, graine `271828`) avec la médiane `medianRef(v) = v[v.len() / 2]`.

## Décision

- Porter l'ajustement direct de Fitzgibbon / Halir-Flusser (`Fitting.cpp:43-204` : matrices `S1, S2, S3`, `M = C1⁻¹ (S1 + S2 T)`, vecteurs propres réels 3×3 avec `4 a₀ a₂ - a₁² > 0`, puis `to_ellipse` par SVD symétrique 2×2).
- Implémenter `Pcg32` (`setseq_xsh_rr_64_32`) en pur Rust sans dépendance externe (`rand` retiré de `cctag-core`) et sans état global mutable (ADR-0005), instancié par détection à partir de `Params::seed` (défaut `271828`).
- Aligner `robust_outlier_removal` et `is_another_segment` sur `medianRef` et le sous-échantillonnage flottant du C++.

## Conséquences

- Positif : suppression d'une dépendance externe (`rand`), parité exacte des tirages LMeDs et de la géométrie d'ellipse sur arcs partiels.
- Négatif : le solveur 3×3 propre est maintenu dans `detect/fitting.rs`.
