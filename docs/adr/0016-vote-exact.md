# ADR-0016 — Vote fidèle (remplace l'approximation de l'ADR-0013)

- **Statut** : Accepté
- **Date** : 2026-12-17

## Contexte

L'ADR-0013 acceptait les deux polarités de gradients lors du vote pour
compenser un Canny approximatif. Avec le Canny exact de l'ADR-0014, les
gradients 9x9 ont la même convention que le C++ : les anneaux consécutifs
ont des gradients opposés. L'assouplissement masquait les faux candidats.

## Décision

- Porter `gradientDirectionDescent` exactement : marche de Bresenham
  (`updateXY`), deux premiers pas avant contrôle de cohérence, inversion du
  gradient via `sign(g·g_ref)`, recherche du voisin sur l'axe dominant.
- Rétablir le test strict `-dot(g1, g2) >= angleVoting` (0 par défaut).
- Conserver l'ordre déterministe des seeds (ADR-0005).

## Conséquences

- Positif : `before`/`after` correspondent aux liens du C++, ce qui rend
  possible `addCandidateFlowtoCCTag`.
- Négatif : la chaîne de vote rejette les marqueurs dont la polarité ne suit
  pas la convention CCTag ; c'est le comportement de référence.
