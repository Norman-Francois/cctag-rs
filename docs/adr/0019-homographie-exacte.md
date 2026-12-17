# ADR-0019 — Homographie exacte pour la rectification des coupes

- **Statut** : Accepté
- **Date** : 2026-12-17

## Contexte

La rectification affine (`to_canonical` / `from_canonical`) suppose une
ellipse seen sous un faible angle. Les marqueurs de la photo utilisateur sont
fortement inclinés : les signaux rectifiés ne coïncident pas entre coupes, ce
qui fait échouer l'optimisation du centre et l'identification.

CCTag calcule une homographie plan → image à partir de la forme canonique de
la conique et du centre imagé (`computeHomographyFromEllipseAndImagedCenter`).

## Décision

- Remplacer la rectification affine par l'homographie canonique de CCTag.
- Projeter l'extrémité de chaque coupe dans le plan canonique avec l'inverse
  de l'homographie, puis échantillonner le signal le long du segment de
  l'origine vers ce point.
- Conserver l'optimisation du centre par similarité inter-coupes.

## Conséquences

- Positif : les coupes sont comparables même sous perspective prononcée.
- Négatif : calcul d'une inverse 3×3 par hypothèse de centre (25 par marqueur),
  acceptable au regard du coût du vote et du LMeDs.
