# ADR-0011 — Pas de GPU en v1, architecture découplée

- **Statut** : Accepté
- **Date** : 2026-12-17

## Contexte

CCTag fournit un pipeline CUDA temps réel en plus du pipeline CPU, avec des
`TagPipe`, des buffers épinglés et des variables globales `cudaPipelines`. Le port
actuel vise d'abord la robustesse, la compatibilité et des bindings propres.

## Décision

La v1 n'implémente que le pipeline CPU. Les étapes S1–S7 sont des modules séparés
prenant des buffers en entrée/sortie, de sorte qu'un backend GPU puisse être
substitué derrière `image/` sans modifier `detect/` ni `identify/`.

## Conséquences

- Positif : aucun SDK CUDA, builds reproductibles, tests simples.
- Positif : la frontière backend/algorithm est explicite.
- Négatif : pas de temps réel Full HD en v1 ; `rayon` offre néanmoins un parallélisme
  CPU sur les étapes indépendantes.

## Alternatives écartées

- **Intégrer CUDA dès v1** : explosion de la complexité (gestion mémoire, synchronisation,
  tests) et incompatibilité avec l'objectif bindings.
