# ADR-0001 — Workspace `core` + `cli`, API publique plate

- **Statut** : Accepté
- **Date** : 2026-12-17

> **Mise à jour (2026-12-20)** — les « futurs bindings » ont été livrés sous forme de crates `cctag-c` (FFI C), `cctag-py` (PyO3) et `cctag-wasm`, tous **hors workspace** (voir ADR-0038). Il n'existe pas de crate `cctag-ffi` ni de binding R. Le workspace contient `cctag-core` et `cctag-cli`.

## Contexte

Le portage doit servir à terme de bibliothèque pour des bindings Python et R, tout en
offrant dès maintenant un outil en ligne de commande. Le C++ original mélange bibliothèque
(`src/cctag`) et applicatif (`application/detection/main.cpp`) et expose une API C++
avec pointeurs, itérateurs et types internes (Eigen).

## Décision

Créer un workspace Cargo à deux crates :

- `cctag-core` : bibliothèque seule, sans binaire, sans dépendance vers la CLI ;
- `cctag-cli` : binaire mince (clap + E/S image + sérialisation).

L'API publique de `cctag-core` se limite à des structs de données owned et des tranches :
pas de generic, pas de trait object, pas de lifetime explicite dans les signatures
publiques. Les types internes (collections indexées, coniques, états intermédiaires)
restent `pub(crate)`.

## Conséquences

- Positif : boundary FFI naturelle — une future crate `cctag-ffi` peut convertir
  `DetectedMarker` en structs C puis en objets Python/R sans toucher à l'algorithme.
- Positif : la CLI ne pollue pas la bibliothèque (pas de `clap` dans le core).
- Négatif : quelques allocations de copie aux frontières (acceptables, cf. ADR-0010).

## Alternatives écartées

- **Crate unique avec feature `cli`** : simpler mais mélange responsabilités et rend
  l'API moins claire pour les bindings.
- **Exposer l'API interne telle quelle** : Fortran-like, mais rend les bindings
  Python/R très coûteux à écrire.
