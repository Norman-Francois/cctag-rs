# ADR-0008 — Heuristiques historiques isolées et nommées

- **Statut** : Accepté
- **Date** : 2026-12-17

> **Mise à jour (2026-12-20)** — les noms `Params::ELLIPSE_QUALITY_STEPS` n'existent pas. Les heuristiques sont exposées via `Params::rejects_for_insufficient_outer_points` et `Params::ASSEMBLY_SEARCH_RADIUS_FACTOR` (`params.rs`). L'heuristique de rejet est **appliquée** dans `detect/assemble.rs` (ADR-0025).

## Contexte

Le pipeline C++ contient de nombreuses heuristiques explicitement marquées `TODO` par
les auteurs eux-mêmes (`// todo@Lilian: remove this heuristic`, `// TODO@stian: remove
allocation from loop iteration`). Exemples :

- qualité de l'ellipse comparée à des paliers `0.35 / 0.45 / 0.5 / 0.96` croisés avec
  des nombres de pixels `50 / 70 / 100 / 200 / 300` ;
- rayon de recherche `2.5 × flowLength` et filtre de longueur `0.666–1.5` ;
- ratio de demi-axes borné à `[0.05, 20]` puis `[0.125, 8]` selon l'étape.

Ces valeurs font partie du comportement observé : les supprimer casserait la
compatibilité. Les copier en littéraux éparpillés rendrait le code non maintenable.

## Décision

- Toutes ces constantes sont regroupées dans `Params` ou dans des associés nommés
  (`Params::ELLIPSE_QUALITY_STEPS`, `Params::ASSEMBLY_SEARCH_RADIUS_FACTOR`, …) avec un
  commentaire indiquant qu'elles sont conservées pour compatibilité.
- Les heuristiques qui ne sont pas nécessaires au résultat final ne sont **pas**
  reproduites (par exemple les copies de `outerEllipsePoints` dans les boucles, ou les
  blocs de debug conditionnés par `CCTAG_SERIALIZE`).
- Chaque heuristique conservée possède un test documentant son effet (fixture ou
  commentaire de test).

## Conséquences

- Positif : compatibilité préservée sans « code archéologique » dispersé.
- Positif : possibilité de désactiver un groupe d'heuristiques dans une version future
  via un paramètre explicite.
- Négatif : un certain volume de constantes reste visible dans `params.rs`.

## Alternatives écartées

- **Suppression pure et simple** : casserait la détection sur les images de référence.
- **Copie littérale** : dette technique et seuils impossible à auditer.
