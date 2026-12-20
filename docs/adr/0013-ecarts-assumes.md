# ADR-0013 — Écarts assumés par rapport au pipeline C++

- **Statut** : Remplacé par [ADR-0016](0016-vote-exact.md), [ADR-0017](0017-lmeds-deterministe.md), [ADR-0025](0025-ellipse-growing-strict.md), [ADR-0029](0029-identification-exacte.md), [ADR-0031](0031-fitzgibbon-et-pcg32.md), [ADR-0032](0032-parite-vote-flow-dedup.md)
- **Date** : 2026-12-17

> **Mise à jour (2026-12-20)** — cet ADR est **historique** (premier jet approximatif). État de chaque décision : (1) polarité des deux signes → annulée, vote strict `-dot ≥ angleVoting` (ADR-0016, 0039) ; (2) descente de champ → ADR-0016/0032 ; (3) SVD → Fitzgibbon (ADR-0031) ; (4) filtre médian → LMeDs (ADR-0017) ; (5) identification → ADR-0029 ; (6) rétroprojection simplifiée → S6 complète avec `refine_outer_ellipse` ; (7) assemblage → ADR-0026/0032 ; (8) qualité angulaire et heuristique non appliquée → annulée, qualité `points/périmètre` et `rejects_for_insufficient_outer_points` appliquée (ADR-0025) ; (9) garde-fous de plausibilité → **toujours en vigueur**. Ne pas s'y référer pour décrire le comportement actuel.

## Contexte

Certains choix de l'équipe C++ sont soit des héritages de performances
(`TODO@…: remove copying`), soit des hypothèses fortes sur le polarity des
gradients, soit des algorithmes coûteux (optimisation LM par coupes aléatoires).
Les reproduire tels quels nuirait à la robustesse, au déterminisme et à la
simplicité. La priorité est la compatibilité des **résultats** (banque, IDs,
géométrie), pas la similarité du code.

## Décisions

1. **Vote — polarité des gradients** : le C++ exige `-dot(g1, g2) >= 0`
   (gradients opposés sur anneaux consécutifs). Nous acceptons les deux
   polarités (`abs(dot)`), car l'orientation dépend de la phase d'impression.
   Cela supprime un rejet systématique sur les marqueurs synthétiques.
2. **Vote — descente de champ** : nous suivons le champ pixel par pixel avec
   retournement de signe, comme `gradientDirectionDescent`, mais sans les
   structures de debug globales et sans pointeurs. Le seuil `2500` est appliqué
   à la magnitude au carré, comme dans le C++.
3. **Fitting — SVD plutôt que Fitzgibbon** : l'éigendécomposition non
   symétrique de nalgebra n'est pas disponible ; nous prenons le vecteur
   singulier droit associé à la plus petite valeur singulière de la matrice de
   conception 6-colonnes. Résultat équivalent sur des ellipses bruitées, avec
   une seule dépendance (nalgebra).
4. **Élimination d'outliers** : la pondération `INV_GRAD_WEIGHT` et les 60
   itérations sont remplacées par un filtrage à distance médiane avec
   convergence. Les constantes de seuil restent identiques (ADR-0008).
5. **Identification** : après une première tentative par pics de gradient
   (insuffisante — l'original ne cherche pas de pics), l'identification a été
   réécrite sur le **mécanisme de CCTag** : rectification de l'ellipse externe
   en cercle unité, signaux 1D d'intensité le long de coupes radiales,
   optimisation du centre par similarité inter-coupes, puis matching avec les
   profils binaires de la banque via la **distance d'Orazio** et un vote par
   coupe. Le matching euclidien direct de `bank.identify()` est conservé comme
   API mais n'est plus utilisé par le pipeline. Seuils de décision (coût
   normalisé, majorité des coupes) à calibrer davantage : some false
   positifs subsistent sur les textures solides.
6. **Rétro-projection** : l'homothétie est appliquée aux ellipses ; le
   ré-ajustement fin au niveau 0 nécessiterait de conserver les collections de
   tous les niveaux. Simplify accepted for v1, documentée comme limitation.
7. **Assemblage** : recherche déterministe du premier segment compatible dans
   la zone circulaire, sans étiquettes partagées mutables.
8. **Qualité et heuristique de rejet** : CCTag mesure la qualité comme une
   fraction du périmètre de l'ellipse. Nous utilisons une couverture angulaire
   (36 bins), plus robuste avec des points échantillonnés. L'heuristique
   historique `rejects_for_insufficient_outer_points` est conservée dans
   `Params` (pour compatibilité) mais **non appliquée** dans le pipeline : avec
   un arc partiel, le périmètre estimé est trop faible et éliminerait de vrais
   marqueurs. Des contrôles de taille minimaux la remplacent.
9. **Plausibilité géométrique** : ajout de garde-fous contre les coniques
   dégénérées du SVD (centre hors image, axes infinis, médiane des distances
   trop grande). Le C++ n'avait pas ce filtre et produisait des exceptions
   silencieuses.

## Conséquences

- Positif : déterminisme complet, moins de code, aucune dépendance native.
- Positif : les marqueurs imprimés avec une polarité inversée sont détectés.
- Négatif : la précision sous-pixel de l'identification est inférieure à celle
  de l'optimisation LM du C++ ; à améliorer dans une version ultérieure.
- Négatif : l'ID n'est fiable que lorsque les six anneaux sont effectivement
  présents dans les points du candidat ; sinon le statut est `Unidentified`.

## Suivi

Les écarts 5 et 6 sont les candidats prioritaires pour une v1.1.
