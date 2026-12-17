# ADR-0024 — Sortie CLI fiable par défaut

- **Statut** : Accepté
- **Date** : 2026-12-18

## Contexte

CCTag ne considère comme valides que les marqueurs dont le statut est
`id_reliable` (`status == 1`). Notre CLI affichait tous les candidats, y compris
les `Unidentified` détectés sur des textures, ce qui donnait l'impression que
l'outil détectait des marqueurs là où il n'y en avait pas.

## Décision

- Par défaut, la CLI ne sort que les marqueurs `DetectionStatus::Reliable`.
- L'option `--all` affiche tous les candidats pour le debug.
- Le core continue de renvoyer tous les statuts : la politique d'affichage
  appartient à la CLI.

## Conséquences

- Positif : comportement aligné sur `./detection` de CCTag.
- Positif : les candidats intéressants restent accessibles avec `--all`.
