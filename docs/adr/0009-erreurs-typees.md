# ADR-0009 — Erreurs typées au lieu d'exceptions et de codes

- **Statut** : Accepté
- **Date** : 2026-12-17

## Contexte

Le C++ mélange `throw std::runtime_error("Unable to identify marker")`,
`cv::Exception`, des `catch (...)` silencieux et un `status` entier porté par `CCTag`
(`id_reliable`, `no_selected_cuts`, …). Les appels ne peuvent pas distinguer
programmatiquement les causes d'échec, et les erreurs sont souvent avalées.

## Décision

- `CctagError` (via `thiserror`) enumère les erreurs publiques : `InvalidImage`,
  `Bank`, `EllipseFitting`, `Identification`, `Io`, `Config`.
- Le statut d'un marqueur est un enum `DetectionStatus` (`Reliable`, `Rejected`,
  `NoSelectedCuts`, `Unidentified`) et fait partie de `DetectedMarker`.
- Aucun `catch (...)` équivalent : les erreurs remontent jusqu'à l'appelant, sauf les
  échecs attendus d'un candidat (mauvais fitting) qui sont des valeurs `Result` internes
  et non des exceptions.

## Conséquences

- Positif : l'appelant (CLI, Python, R) peut réagir finement.
- Positif : les candidats rejetés sont comptabilisés dans les métriques de debug au
  lieu d'être silencieusement ignorés.
- Négatif : plus de `?`/`map_err` à écrire dans le pipeline.

## Alternatives écartées

- **Conserver un code d'erreur entier** : fidélité au C++ mais API pauvre pour des
  bindings typés.
