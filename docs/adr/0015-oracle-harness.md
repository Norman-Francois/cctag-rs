# ADR-0015 — Banc de comparaison piloté par l'oracle

- **Statut** : Accepté
- **Date** : 2026-12-17

## Contexte

Pour viser une réponse similaire à 99,9 % à CCTag, il faut mesurer l'écart de
façon reproductible. L'utilisateur ne fournit pas la sortie C++ sur sa photo ;
le jeu de validation est donc composé des images officielles `sample/*.png` et
de marqueurs synthétiques générés depuis la banque exacte.

## Décision

- Ajouter `scripts/compare.py` qui parse :
  - les lignes `x y id status` de l'outil C++ (`status == 1` = fiable) ;
  - le JSON de `cctag-cli --json`.
- Métriques : précision, rappel, concordance des IDs, erreur maximale de
  centre avec tolérance configurable (5 px par défaut).
- L'outil C++ reste externe au workspace et n'est jamais appelé par les tests
  CI (cohérent avec ADR-0012).

## Conséquences

- Positif : chaque phase peut être validée par une mesure avant/après.
- Positif : le script fonctionne sans dépendance Python autre que la bibliothèque
  standard.
- Négatif : nécessite de construire l'outil C++ à part pour produire l'oracle.

## Alternatives écartées

- **Comparer visuellement les overlays** : non mesurable et non reproductible.
- **Intégrer l'exécutable C++ dans les tests** : dépendance native interdite.
