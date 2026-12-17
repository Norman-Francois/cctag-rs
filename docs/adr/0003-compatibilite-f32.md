# ADR-0003 — Compatibilité exacte de la banque et calcul f32

- **Statut** : Accepté
- **Date** : 2026-12-17

## Contexte

Des marqueurs CCTag sont déjà imprimés. Le port doit les reconnaissance avec les mêmes
IDs. La banque de l'original n'est pas générée à l'exécution : elle est encodée en dur
dans `CCTagMarkersBank.cpp` (`idThreeCrowns[32][5]`, `idFourCrowns[128][7]`), avec un
matching par distance euclidienne et un rejet si `norm > 0.6f`. L'original calcule en
`float` (Eigen::Vector3f).

## Décision

- Embarquer les tables de ratios **telles quelles** (littéraux f32) dans `bank.rs`.
- Reproduire `identify()` : somme des carrés des différences, racine carrée, seuil
  `0.6f`, `ID = index + 1`.
- Utiliser `f32` comme type scalaire public et interne, avec un alias `Scalar = f32`.

## Conséquences

- Positif : compatibilité binaire avec les marqueurs existants et les seuils publiés.
- Positif : performances SIMD et mémoire réduite.
- Négatif : la précision de l'ajustement d'ellipse reste limitée ; les tests de
  régression doivent utiliser des tolérances explicites.
- Négatif : un passage ultérieur au f64 nécessitera de recalibrer les seuils.

## Alternatives écartées

- **f64 partout** : meilleure stabilité numérique mais rupture de compatibilité avec
  les seuils et les résultats attendus.
- **Générique f32/f64 dès v1** : complexifie l'API publique et les futurs bindings.
