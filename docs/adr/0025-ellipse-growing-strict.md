# ADR-0025 — Ellipse growing strict

- **Statut** : Accepté — remplace le secours de l'ADR-0018
- **Date** : 2026-12-18

## Contexte

L'ADR-0018 tolérait des arcs partiels et utilisait une croissance par balayage
global. Cela conservait des candidats qui n'auraient jamais traversé les
contrôles de CCTag.

## Décision

- Porter `isGoodEGPoints`/`innerProdMin`, `computeHull`, `isInHull` (signe des
  coniques interne/externe) et `connectedPoint` (parcours en profondeur dans le
  hull avec masque de traitement par run).
- Reproduire les deux phases de `ellipseGrowing2` :
  1. si l'initialisation n'est pas bonne, croître un cercle et conserver le
     meilleur jeu de points sur 6 itérations ;
  2. ajuster l'ellipse sur le jeu retenu puis croître jusqu'à stabilisation.
- Rétablir la qualité `points / périmètre` et l'heuristique `realSize` de
  `Params`.

## Conséquences

- Positif : comportement conforme à `Detection.cpp`/`EllipseGrowing.cpp`.
- Négatif : moins de candidats survivent ; c'est attendu.
