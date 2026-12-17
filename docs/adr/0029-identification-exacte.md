# ADR-0029 — Identification exacte (remplace l'approximation de l'ADR-0023)

- **Statut** : Accepté — remplace ADR-0023
- **Date** : 2026-12-18

## Contexte

L'ADR-0023 normalisait la distance d'Orazio par le nombre d'échantillons pour
éviter un sous-dépassement de `exp`. Cela changeait l'échelle des probabilités
et donc le seuil `minIdentProba`. La chaîne de coupes était également
approximative (16 coupes, pas de variance, pas d'affinage sous-pixel).

## Décision

- Porter exactement :
  - `getSortedOuterPoints` (tri angulaire, 150 points) ;
  - `collectCuts` / `cutInterpolated` (100 échantillons, `beginSig = 0.25/0.26`) ;
  - `selectCutCheapUniform` (variance > 50 % de la variance max, 22 coupes) ;
  - `outerEdgeRefinement` (3 noyaux gaussiens σ = 0.5/1/1.5, 20 échantillons) ;
  - `getCanonicForm` depuis la conique, homographie canonique, grille
    conditionnée par l'ellipse, `costFunctionGlob` ;
  - `orazioDistanceRobust` avec `exp(-distance)` non normalisée, calculée en
    log-sum-exp pour préserver l'ordre et éviter l'underflow ;
  - décision : ID le plus voté, score = moyenne des probabilités gagnantes,
    fiable si `score > minIdentProba` (1e-6) ;
  - ellipses = images des cercles `1/ratio` par l'homographie inverse.
- Le paramètre `_useLMDif` reste sans effet, comme dans le C++ (ADR-0022).

## Conséquences

- Positif : l'identification suit le code de référence, pas une heuristique.
- Négatif : davantage de calculs par marqueur ; la calibration golden reste
  nécessaire pour valider les constantes numériques.
