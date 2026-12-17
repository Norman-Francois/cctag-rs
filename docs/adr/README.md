# ADR — Architecture Decision Records

| ADR | Titre | Statut |
|-----|-------|--------|
| [0001](0001-workspace-core-cli.md) | Workspace `core` + `cli`, API publique plate | Accepté |
| [0002](0002-pure-rust-deps.md) | Dépendances 100 % Rust, pas d'OpenCV natif | Accepté |
| [0003](0003-compatibilite-f32.md) | Compatibilité exacte de la banque et calcul f32 | Accepté |
| [0004](0004-configuration-explicite.md) | Configuration explicite au lieu de singletons globaux | Accepté |
| [0005](0005-determinisme.md) | Déterminisme : RNG local et ordre stable | Accepté |
| [0006](0006-canny-imageproc.md) | Canny recomposé à partir de primitives `imageproc` | Accepté |
| [0007](0007-representation-ellipse.md) | Représentation des ellipses et invariants | Accepté |
| [0008](0008-heuristiques-isolees.md) | Heuristiques historiques isolées et nommées | Accepté |
| [0009](0009-erreurs-typees.md) | Erreurs typées au lieu d'exceptions et de codes | Accepté |
| [0010](0010-collection-indexee.md) | Collection de points indexée au lieu de pointeurs nus | Accepté |
| [0011](0011-pas-de-gpu-v1.md) | Pas de GPU en v1, architecture découplée | Accepté |
| [0012](0012-strategie-tests.md) | Tests synthétiques + oracle C++ hors production | Accepté |
| [0013](0013-ecarts-assumes.md) | Écarts assumés (fitting, identification, polarité) | Accepté |
| [0014](0014-canny-exact.md) | Canny exact 9x9 (remplace 0006) | Accepté |
| [0015](0015-oracle-harness.md) | Banc de comparaison piloté par l'oracle | Accepté |
| [0016](0016-vote-exact.md) | Vote fidèle (remplace l'approximation 0013) | Accepté |
| [0017](0017-lmeds-deterministe.md) | LMeDs déterministe pour outliers | Accepté |
| [0018](0018-circle-growing-fallback.md) | Secours de croissance circulaire | Accepté |
| [0019](0019-homographie-exacte.md) | Homographie exacte pour les coupes | Accepté |
| [0020](0020-dedup-isoident.md) | Déduplication par recouvrement | Accepté |
| [0021](0021-edge-points-no-truncation.md) | Pas de troncature des points de contour | Accepté |
| [0022](0022-grid-search-no-lm.md) | Grille CCTag réelle, pas de LM | Accepté |
| [0023](0023-orazio-probabiliste.md) | Décision Orazio probabiliste | Accepté |
| [0024](0024-cli-reliable-only.md) | CLI fiable par défaut | Accepté |
| [0025](0025-ellipse-growing-strict.md) | Ellipse growing strict | Accepté |
| [0026](0026-assembly-strict.md) | Assemblage et anneaux stricts | Accepté |
| [0027](0027-golden-officiel.md) | Fixtures officielles versionnées | Accepté |
| [0028](0028-strict-first-ring-fallback.md) | Anneaux stricts puis repli numérique | Accepté |
| [0029](0029-identification-exacte.md) | Identification exacte (remplace 0023) | Accepté |
