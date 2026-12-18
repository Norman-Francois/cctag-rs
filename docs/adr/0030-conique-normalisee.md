# ADR-0030 — Normalisation conique complète dans `Ellipse::from_conic`

- **Statut** : Accepté
- **Date** : 2026-12-18

## Contexte

`Ellipse::from_conic` calculait les demi-axes uniquement à partir des valeurs propres de la sous-matrice quadratique 2×2 `(c11, c12, c22)` sans normaliser par le terme constant centré `wCentre` (`c13*cx + c23*cy + c33`). Dès que la matrice conique portait un facteur d'échelle arbitraire ou un signe négatif — notamment lors de la rétro-projection `M^T C_plan M` des ellipses concentriques et dans le LMeDs — les demi-axes étaient faux d'un facteur `~100×`.

## Décision

Porter exactement `Ellipse::computeParameters` de `alicevision/CCTag` (`Ellipse.cpp:103-156`) :
- calculer `thetarad = 0.5 * atan2(2*c12, c11 - c22)`, `tuCentre`, `tvCentre` et `wCentre = Ao - Auu*tu^2 - Avv*tv^2` ;
- dériver `Ru = -wCentre / Auu` et `Rv = -wCentre / Avv`, puis `a = sqrt(Ru)`, `b = sqrt(Rv)` ;
- conserver les invariants `a >= b` et `angle ∈ (-π/2, π/2]` via `Ellipse::new` (ADR-0007).

## Conséquences

- Positif : invariance totale au facteur d'échelle et au signe de la conique ; les 6 ellipses des marqueurs détectés retrouvent leurs dimensions exactes en pixels.
- Négatif : aucun ; le calcul reste clos en quelques opérations `f32`.
