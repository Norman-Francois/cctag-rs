# ADR-0023 — Décision d'identification probabiliste

- **Statut** : Remplacé par [ADR-0029](0029-identification-exacte.md)
- **Date** : 2026-12-18

## Contexte

Notre ancienne décision utilisait des seuils artisanaux (`score < 3`, coût
normalisé `< 0.25`, majorité 3/4) et produisait des faux IDs sur la terre.
CCTag calcule une probabilité `exp(-distance d'Orazio)` par coupe et par ID,
garde l'ID gagnant par coupe, puis moyenne les probabilités de l'ID ayant
remporté le plus de coupes ; l'ID est fiable si cette moyenne dépasse
`minIdentProba = 1e-6`.

## Décision

- Remplacer les seuils artisanaux par la décision probabiliste de CCTag.
- Normaliser la distance d'Orazio par le nombre d'échantillons avant
  l'exponentielle : la somme brute sur 100 échantillons provoquait un
  sous-dépassement flottant systématique (`exp(-180) ≈ 0`).
- Utiliser le résidual normalisé de l'ADR-0022 comme contrôle secondaire
  (`<= 2.7`).

## Conséquences

- Positif : sortie conforme à l'outil C++ (plus de `id=Some` sur la terre).
- Négatif : la normalisation n'est pas bit-à-bit identique au C++ ; à
  réévaluer quand les golden tests officiels seront disponibles.
