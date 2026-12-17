# ADR-0010 — Collection de points indexée au lieu de pointeurs nus

- **Statut** : Accepté
- **Date** : 2026-12-17

## Contexte

`EdgePointCollection` du C++ est un tableau 2D de `EdgePoint*`, avec des listes de
pointeurs manipulées dans toutes les étapes (`std::list<EdgePoint*>`,
`std::vector<EdgePoint*>`). Le code contient des commentaires
`// TODO@stian: remove copying` et des copies de vecteurs entiers dans les boucles.
Cette representation est sujette aux erreurs de durée de vie et mauvaise pour le cache.

## Décision

- Les points sont stockés dans un `Vec<EdgePoint>` ; les relations utilisent des
  indices `u32` (`EdgeId`) et non des références.
- Les sorties de chaque étape sont des `Vec<EdgeId>` contigus (ou des `SmallVec` si
  le profiling le justifie), jamais des listes chaînées.
- Les étapes empruntent la collection par `&` / `&mut` ; aucun pointeur brut, aucune
  allocation par point.

## Conséquences

- Positif : sécurité mémoire garantie, ownership clair, localité cache améliorée.
- Positif : les candidats peuvent être clonés par copie d'indices plutôt que de
  structures complètes.
- Négatif : accès indirect (`collection[id]`) — compensé par la linéarité des buffers.

## Alternatives écartées

- **Références Rust (`&EdgePoint`)** : élégant mais rend les emprunts mutables
  impossibles à travers les étapes (vote puis linking).
- **Arc<Mutex<…>> par point** : coût atomique prohibitif pour des dizaines de milliers
  de points.
