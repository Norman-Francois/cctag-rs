# ADR-0022 — Optimisation du centre par grille (pas de LM)

- **Statut** : Accepté — corrige la décision « LM exact » du plan
- **Date** : 2026-12-18

## Contexte

Le plan initial prévoyait un Levenberg-Marquardt exact pour
`refineConicFamilyGlob`, sur la foi du paramètre `_useLMDif = true`. L'analyse
des sources CCTag montre que ce paramètre et la déclaration
`refineConicFamily(..., bool useLmDif)` sont **vestigiaux** : aucune
implémentation LM n'existe dans le code actif. Le chemin CPU utilise une
recherche en grille grossière→fine (`imageCenterOptimizationGlob`) dans un
espace conditionné par l'ellipse, avec réduction de `neighbourSize` de moitié
jusqu'à 0,02 px.

## Décision

- Implémenter la recherche en grille réelle de CCTag, pas un LM.
- Utiliser le coût `costFunctionGlob` (différences au carré entre paires de
  coupes rectifiées).
- Arrêt quand `neighbourSize × max(a,b) <= 0.02` px.
- Residual final normalisé par l'amplitude du barcode médian ;
  échec si `residual > 2.7`, qualité = `1 / residual`.

## Conséquences

- Positif : fidélité au comportement réel de l'outil C++.
- Positif : pas de dépendance d'optimisation supplémentaire.
- Négatif : le paramètre `_useLMDif` reste exposé pour compatibilité mais est
  sans effet, comme dans le C++.
