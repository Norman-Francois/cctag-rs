# ADR-0012 — Tests synthétiques + oracle C++ hors production

- **Statut** : Accepté
- **Date** : 2026-12-17

## Contexte

La validation d'un détecteur geométrique exige des cas contrôlés (ellipses parfaites,
bruit, occlusion) et des cas réels (images de `sample/` du projet C++). L'implémentation
C++ sert de référence mais ne doit pas devenir une dépendance du projet Rust.

## Décision

- Tests unitaires sur images synthétiques générées dans les tests (ellipses dessinées
  avec `imageproc::draw`), avec valeurs analytiques attendues.
- Golden tests sur des images de `fixtures/` : nombre de marqueurs, IDs, tolérances
  sur les centres.
- L'oracle C++ est exécuté manuellement en développement pour calibrer les seuils et
  comparer les métriques ; il n'est pas dans `Cargo.toml`, pas dans la CI, et ses
  sorties ne sont pas des fichiers attendus rigides (les tolérances sont documentées).
- Un test de déterminisme compare deux exécutions du core avec les mêmes entrées.

## Conséquences

- Positif : CI 100 % Rust, rapide, sans installation d'OpenCV/CUDA.
- Positif : les écarts connus sont documentés comme tolérances plutôt que masqués.
- Négatif : nécessite de maintenir quelques images de fixtures versionnées.

## Alternatives écartées

- **Tests uniquement golden sur images réelles** : diagnostics pauvres quand une étape
  échoue.
- **Dépendance à l'exécutable C++ dans la CI** : fragile et contraire à ADR-0002.
