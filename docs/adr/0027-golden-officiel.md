# ADR-0027 — Fixtures officielles versionnées

- **Statut** : Accepté
- **Date** : 2026-12-18

> **Mise à jour (2026-12-20)** — les sorties de l'oracle C++ sont désormais exploitées : parité 11/11 sur `01.png`/`02.png` (ADR-0032, 0034, 0039). `golden_images.rs` reste sans dépendance C++.

## Contexte

Le banc de l'ADR-0015 ne pouvait pas être utilisé faute d'images et de sorties
de référence.

## Décision

- Versionner `fixtures/golden/01.png` et `02.png`, extraites du commit
  `76f79a21d40cb311842947777b6dc59d3a9cc759` du dépôt CCTag.
- Ajouter des tests qui exécutent le pipeline sur ces images et vérifient la
  finitude des géométries et le déterminisme.
- Les sorties C++ (`x y id status`) doivent être générées à part et placées à
  côté pour le script `scripts/compare.py` ; elles ne sont pas encore fournies.

## Conséquences

- Positif : non-régression sur les scènes de référence.
- Négatif : calibration chiffrée à 99,9 % toujours tributaire de l'oracle C++.
