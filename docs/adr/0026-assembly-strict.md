# ADR-0026 — Assemblage et anneaux stricts

- **Statut** : Accepté
- **Date** : 2026-12-18

## Contexte

Notre assemblage se limitait à refitter une ellipse sur l'union des points et
notre construction des anneaux acceptait des groupes incomplets. CCTag rejette
le candidat entier si un point sort de l'ellipse, n'est pas du même côté de la
droite centre→point, ou si le sens du gradient est incohérent.

## Décision

- Porter `isAnotherSegment` : survie uniquement si `S1 + S2 < 6 × SRef`,
  qualité < 1.1, distance médiane finale < seuil, et validation des anneaux du
  second candidat avec l'ellipse assemblée.
- Rétablir `addCandidateFlowtoCCTag` strict dans `build_rings` : lien
  `before`/`after` obligatoire, appartenance à l'ellipse, même côté, contrôle
  de gradient `-dir·dot < -0.5`, et présence des `2N` anneaux.

## Conséquences

- Positif : fin des faux marqueurs issus de textures.
- Négatif : les cibles très occluses peuvent être rejetées, comme dans CCTag.
