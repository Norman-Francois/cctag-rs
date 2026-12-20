# ADR-0020 — Déduplication par recouvrement d'ellipses centrales

- **Statut** : Accepté
- **Date** : 2026-12-17

> **Mise à jour (2026-12-20)** — l'implémentation finale (ADR-0032) applique `update_markers` en **deux passes** avec `markers_equal` (rayon `0.5 × axe majeur`), puis trie par `id` et centre ; il n'y a pas de tri préalable par qualité. La qualité `1/residual` est désormais branchée (ADR-0022, 0039).

## Contexte

CCTag appelle `update()` deux fois : `CCTag::isEqual` compare deux petites
ellipses centrales (demi-axes égaux à la moitié du petit axe de l'ellipse
externe) et garde le marqueur de meilleure qualité. Notre ancienne dédup
(`id` identique et centre à moins de 2 px) ne supprimait pas les doublons
d'IDs différents ni les détections multiples sur un même marqueur.

## Décision

- Trier les marqueurs par qualité décroissante, puis ID et centre (ordre
   déterministe).
- Considérer deux marqueurs comme égaux si le centre de l'un est dans la
  petite ellipse centrale de l'autre, ou inversement.
- Conserver le premier (meilleure qualité).

## Conséquences

- Positif : comportement conforme à `CCTag::isEqual`, sans seuil arbitraire
  en pixels.
- Négatif : la qualité doit être comparable entre niveaux de pyramide ; la
  valeur CCTag (`1/residual`) reste à brancher après la phase 5.
