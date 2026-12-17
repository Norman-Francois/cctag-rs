# ADR-0007 — Représentation des ellipses et invariants

- **Statut** : Accepté
- **Date** : 2026-12-17

## Contexte

Le C++ représente simultanément une ellipse par sa matrice conique 3×3 et par ses
paramètres géométriques (centre, demi-axes, angle), avec des conversions dans les deux
sens (`Ellipse.hpp`, `EllipseFromPoints.hpp`). Le point est un `Point2d<Eigen::Vector3f>`
(x, y, w) alors que le code ne traite que des points affines (w = 1). Ces redondances
sont sources d'incohérences silencieuses.

## Décision

- `Point2 { x: f32, y: f32 }` : pas de composante homogène dans le type public.
- `Ellipse` stocke **centre, demi-axes `a ≥ b`, angle** comme source de vérité ; la
  conique 3×3 est un accesseur dérivé, calculé à la demande.
- Le constructeur garantit les invariants : `a ≥ b > 0`, angle dans `(-π/2, π/2]`.
- Les matrices 3×3 (homographies) restent dans `nalgebra::Matrix3<f32>` mais sont
  confinées au module `geom` (DLT, projection).

## Conséquences

- Positif : une seule représentation cohérente, moins de bugs de conversion.
- Positif : tests analytiques simples (distance point/ellipse, périmètre, intersections).
- Négatif : recalcul de la conique à chaque appel — mis en cache si le profiling le
  justifie (bench criterion S4).

## Alternatives écartées

- **Conique comme source de vérité** : plus compact mais invariants (ellipse réelle,
  signe, dégénérescence) plus difficiles à garantir.
- **Conserver Vector3f partout** : compatibilité source avec le C++, mais gaspille
  mémoire et complique les bindings.
