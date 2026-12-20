# ADR-0014 — Canny exact (remplace ADR-0006)

- **Statut** : Accepté — remplace ADR-0006
- **Date** : 2026-12-17

> **Mise à jour (2026-12-20)** — le point 5 est effectif : `imageproc` n'est plus une dépendance (ni normale ni de dev) du workspace.

## Contexte

L'ADR-0006 recomposait Canny à partir de primitives `imageproc` (Sobel 3x3,
lissage gaussien, seuils normalisés). Les comparaisons avec l'outil C++
montrent que cette approximation change les points de contour et le champ de
gradient dès l'entrée du pipeline, puis se propage jusqu'aux faux positifs et
aux IDs erronés.

Le code de référence `filter/cvRecode.cpp` utilise :

- un noyau de dérivée gaussienne **9x9** (constant, fourni en dur) ;
- des gradients entiers `CV_16SC1` ;
- une magnitude **L2 arrondie** (`CV_CANNY_L2_GRADIENT`) ;
- des seuils `floor(cannyThr * 256)` (donc 2 et 10 par défaut) ;
- le NMS OpenCV avec comparaisons sur les lignes de magnitude voisines ;
- l'hystérésis OpenCV sur 8 voisins ;
- puis un **thinning** par deux LUT 512 entrées (`filter/thinning.cpp`).

`Level::setLevel` utilise `cv::resize` avec interpolation **INTER_LINEAR**
(triangle), pas un filtre gaussien.

## Décision

1. Porter les constantes du noyau 9x9 et des LUT de thinning dans
   `image/canny_tables.rs`, générées depuis les sources C++ pour éviter toute
   erreur de transcription.
2. Recalculer les gradients en f32 puis les saturer en i16 avec
   `round_ties_even` (équivalent `cvRound`/`saturate_cast<short>`).
3. Reproduire exactement le NMS et l'hystérésis OpenCV, puis le thinning.
4. Remplacer le redimensionnement gaussien de la pyramide par une interpolation
   bilinéaire (triangle), comme `cv::resize`.
5. Retirer `imageproc` des dépendances du core ; il reste disponible pour les
   tests et benchmarks uniquement.

## Conséquences

- Positif : les edges et gradients sont comparables pixel à pixel avec
  l'oracle ; c'est le prérequis pour viser 99,9 % d'agrément.
- Positif : aucune dépendance native ajoutée.
- Négatif : convolution 9x9 non séparable en Rust naïf : coût CPU supérieur au
  Sobel 3x3. Une optimisation séparable sera évaluée dans `benches/`.

## Alternatives écartées

- **Garder `imageproc` et calibrer les seuils** : plafond de fidélité trop bas
  (les gradients ne sont pas les mêmes).
- **Appeler OpenCV via FFI** : contraire à ADR-0002.
