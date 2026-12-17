# ADR-0021 — Pas de troncature spatiale des points de contour

- **Statut** : Accepté
- **Date** : 2026-12-17

## Contexte

`Params::_maxEdges = 20000` est une limite d'allocation CUDA, pas une limite
du nombre de points CPU : `EdgePointCollection::add_point` n'ajoute qu'un point
par pixel de contour et sa limite réelle est `MAX_POINTS = 2^24`.

Notre `EdgePointCollection::from_edge_map` interrompait la lecture dès 20000
points, dans l'ordre ligne par ligne. Sur une image 6016x4000, seules les
premières lignes étaient conservées : les marqueurs situés plus bas ne
pouvaient pas être détectés, et la rétro-projection niveau 0 ne trouvait aucun
point dans le hull.

## Décision

- Conserver tous les pixels de contour détectés par Canny.
- Ignorer `max_edges` dans `from_edge_map` (conservé dans `Params` pour
  compatibilité de configuration).

## Conséquences

- Positif : détection sur toute l'image, rétro-projection fonctionnelle.
- Négatif : mémoire CPU plus élevée sur les grandes images ; à surveiller dans
  les benchmarks.
