# ADR-0006 — Canny recomposé à partir de primitives `imageproc`

- **Statut** : Remplacé par [ADR-0014](0014-canny-exact.md)
- **Date** : 2026-12-17

## Contexte

CCTag utilise un Canny dérivé d'OpenCV avec des seuils normalisés
(`cannyThrLow = 0.01`, `cannyThrHigh = 0.04`) et travaille ensuite directement sur les
gradients `dx`/`dy` pour le vote. `imageproc` fournit un `canny` prêt à l'emploi mais
avec une sémantique de seuils et une suppression de non-maximum différentes.

## Décision

Ne pas appeler aveuglément `imageproc::canny`. Composer l'étape S2 à partir des
primitives `imageproc` (`filter::gaussian_blur`, `gradients::sobel_gradients`,
`contrast` / morphologie) avec :

1. lissage gaussien contrôlé ;
2. gradient de Sobel → magnitude et orientation ;
3. suppression de non-maximum directionnelle explicite ;
4. hystérésis avec les deux seuils de `Params`, convertis en valeurs de gradient.

Les seuils sont **calibrés sur l'oracle** (ADR-0012) et stockés dans `Params`, jamais
en dur dans le code.

## Conséquences

- Positif : comportement ajustable et testable étape par étape.
- Positif : pas de dépendance OpenCV (ADR-0002).
- Négatif : code de Canny à maintenir (~150 lignes), isolé dans `image/canny.rs`.

## Alternatives écartées

- **`imageproc::canny` direct** : seuils incompatibles et gradients non exposés tels
  quels pour le vote.
- **Copier le Canny OpenCV** : dépendance native et licence différente.
