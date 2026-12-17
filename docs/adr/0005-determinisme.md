# ADR-0005 — Déterminisme : RNG local et ordre de traitement stable

- **Statut** : Accepté
- **Date** : 2026-12-17

## Contexte

Le C++ utilise `tbb::parallel_for` avec des mutex statiques (`G_SortMutex`,
`G_InsertMutex`, `G_UpdateMutex`) pour insérer des candidats et attribuer des labels.
L'ordre d'insertion dépend donc du scheduling. Un `std::srand(1)` global est aussi appelé
au début de la détection. Deux exécutions peuvent produire des listes différemment
ordonnées, voire des labels différents.

## Décision

- Aucun RNG global : si une étape a besoin d'aléa (sélection de coupes), elle reçoit un
  générateur local semé explicitement (graine dérivée de `Params` ou fournie).
- Les candidats sont collectés dans un `Vec`, puis **triés de façon déterministe** par
  score décroissant avec des critères de départage explicites (position du seed).
- Le parallélisme `rayon` est limité aux calculs sans effet de bord ; toute réduction
  est ordonnée par index de seed, pas par ordre d'achèvement.
- Les labels de segments sont attribués dans l'ordre déterministe des candidats retenus.

## Conséquences

- Positif : reproductibilité bit-à-bit des résultats, indispensable pour les tests.
- Positif : suppression des mutex globaux et de la contention associée.
- Négatif : léger surcoût de tri (négligeable devant l'ajustement d'ellipse).

## Alternatives écartées

- **Reproduire TBB + mutex** : comportement non reproductible et contraire à
  l'objectif de robustesse.
