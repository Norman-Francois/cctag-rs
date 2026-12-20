# ADR-0017 — LMeDs déterministe pour l'élimination d'outliers

- **Statut** : Accepté
- **Date** : 2026-12-17

> **Mise à jour (2026-12-20)** — `SmallRng`/`rand` et la graine `1` ont été remplacés par un `Pcg32` local avec graine `271828` (ADR-0031). `Params::seed` vaut `271828` par défaut et `rand` n'est plus une dépendance.

## Contexte

`outlierRemoval` de CCTag utilise un LMeDs : 70 tirages aléatoires de 5
points, ajustement de conique, médiane des distances polaires, puis filtrage
des points dont la distance pondérée est inférieure à `threshold * Sm`.
Notre ancien filtre par distance médiane itérative produisait des ellipses
externes trop éloignées des anneaux réels.

## Décision

- Porter l'algorithme LMeDs : sous-échantillonnage régulier (60 points),
  70 itérations, matrice 5x5 exacte, conique contrainte `Q33 = 1`, distance
  polaire `conic(p)^2 / |grad|`, poids `255 / |gradient|`.
- Utiliser un `SmallRng` local semé par `Params::seed` (défaut 1) au lieu
  du RNG global du C++ (`srand(1)`) : reproductibilité garantie (ADR-0005).
- Ajouter `rand` comme dépendance du core.

## Conséquences

- Positif : ellipse externe robuste, compatible avec les seuils CCTag.
- Positif : déterminisme même avec plusieurs détections dans le même processus.
- Négatif : coût CPU supplémentaire (70 resolutions 5x5 par candidat), à
  mesurer dans `benches/`.
