# ADR-0004 — Configuration explicite au lieu de singletons globaux

- **Statut** : Accepté
- **Date** : 2026-12-17

## Contexte

Le C++ original utilise plusieurs états globaux : `CCTagVisualDebug::instance()`,
`CCTagFileDebug::instance()`, `Parameters::OverrideLoaded/Override` (paramètres
surchargeant ceux passés en argument) et `std::srand(1)`. Ces singletons rendent les
tests non isolés et le comportement dépendant de l'ordre d'exécution.

## Décision

- `Params` est un struct owned, construit explicitement, passé par référence à `detect`.
  Aucune surcharge globale : ce que l'appelant passe est ce qui est utilisé.
- Le debug/visualisation est un module optionnel de la CLI, jamais un singleton du core.
- Aucun aléa global dans le core.

## Conséquences

- Positif : deux appels avec les mêmes paramètres donnent le même résultat, quel que
  soit l'état du processus.
- Positif : tests parallèles sûrs.
- Négatif : les applications qui s'appuyaient sur la surcharge globale devront passer
  leurs paramètres explicitement (migration simple).

## Alternatives écartées

- **Conserver `Parameters::Override`** : fidélité mais anti-pattern dangereux pour une
  bibliothèque.
- **Thread-local** : meilleur pour la compatibilité mais toujours invisible dans la
  signature, donc difficile à tester.
