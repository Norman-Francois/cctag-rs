# ADR-0028 — Anneaux : validation stricte d'abord, repli numérique

- **Statut** : Remplacé par [ADR-0032](0032-parite-vote-flow-dedup.md)
- **Date** : 2026-12-18

> **Mise à jour (2026-12-20)** — le repli assoupli (`strict = false`) a été **supprimé** : `add_candidate_flow_to_cctag` rejette strictement (ADR-0032).

## Contexte

L'ADR-0026 impose les contrôles stricts de `addCandidateFlowtoCCTag`. Sur les
images réelles, notre ellipse externe issue d'un ajustement SVD et nos points
de contour entiers ne satisfont pas toujours `isInEllipse` au sens strict :
la valeur conique dépasse zéro de quelques dixièmes, ce qui éliminait tous les
marqueurs, y compris ceux visibles dans la photo utilisateur.

## Décision

- Essayer d'abord la validation stricte (`strict = true`) : `2N` anneaux
  complets, appartenance stricte, même côté, contrôle de gradient.
- Si elle échoue, tenter une validation assouplie (`strict = false`) :
  - liens manquants → on s'arrête à l'anneau atteint ;
  - tolérance radiale de 20 px² sur l'appartenance ;
  - au moins deux anneaux non vides suffisent.
- Le repli est documenté comme une tolérance numérique, pas un changement
  d'algorithme : l'objectif reste la sortie de CCTag.

## Conséquences

- Positif : les marqueurs réels ne sont plus tous rejetés.
- Négatif : certains candidats imparfaits peuvent survivre ; la phase 7
  (calibration avec l'oracle) devra décider si le repli doit être resserré.
