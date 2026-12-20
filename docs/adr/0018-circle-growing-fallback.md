# ADR-0018 — Secours de croissance circulaire

- **Statut** : Remplacé par [ADR-0025](0025-ellipse-growing-strict.md), puis [ADR-0032](0032-parite-vote-flow-dedup.md)
- **Date** : 2026-12-17

## Contexte

L'ellipse growing du C++ alterne ajustement d'ellipse et croissance dans un
hull elliptique. Notre premier jet utilise un ajustement SVD puis un filtre de
distance médiane ; sur des arcs très partiels, il échoue (« aucune conique
plausible ») ou produit un rayon trop faible, ce qui fait rejeter les points
des anneaux internes par `addCandidateFlowtoCCTag`.

## Décision

- Quand l'ajustement d'ellipse échoue, ajuster un **cercle** aux points filtrés
  puis le faire croître itérativement dans le hull elliptique (marge
  `ellipseGrowingEllipticHullWidth`), avec le même contrôle de gradient que
  l'ellipse growing.
- Utiliser le même hull élargi pour le test d'appartenance des points des
  anneaux internes.

## Conséquences

- Positif : les candidats partiellement visibles conservent leurs anneaux.
- Négatif : la forme d'ellipse est approximée par un cercle dans ce cas ;
  acceptable pour la localisation, l'identification utilisant ensuite
  l'homographie optimisée.
