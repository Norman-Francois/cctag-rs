# ADR-0032 — Parité exacte vote, flow components, assemblage et déduplication

- **Statut** : Accepté — remplace ADR-0018 et ADR-0028 sur les écarts résiduels
- **Date** : 2026-12-18

## Contexte

La comparaison étape par étape contre `alicevision/CCTag` a mis en évidence plusieurs divergences critiques dans S1–S7 :
- **S1** : `downsample_2` ne traitait pas les dimensions impaires comme `cv::resize(..., INTER_LINEAR)`.
- **S3 (`Bresenham.cpp` / `Vote.cpp`)** : `field_descent` interrompait à tort la descente quand `dx² + dy² <= thrGradientMagInVote`, testait la carte dès le 1er pas, `vote` ne réinitialisait pas `chosen = None` à chaque couronne (acceptant des chaînes partielles) et dupliquait les `seeds` à chaque vote supplémentaire.
- **S4/S5 (`Vote.cpp`, `EllipseGrowing.cpp`, `Detection.cpp`)** : le liage convexe partageait un `processed` global au lieu d'un `processed` local + `processed_in` différé ; `add_candidate_flow_to_cctag` itérait sur `outer_points` au lieu de `filtered`, utilisait `polar_distance` au lieu de `is_in_ellipse` et un repli `strict = false` inexistant ; la qualité utilisait le périmètre de Ramanujan au lieu de `rasterizeEllipsePerimeter` ; l'assemblage prenait le premier candidat trouvé au lieu du score max.
- **S6/S7 (`Multiresolution.cpp`, `Detection.cpp`, `Identification.cpp`)** : `Vec::dedup_by` ne comparait que les éléments adjacents et `markers_overlap` utilisait le petit axe `b` au lieu du grand axe (`a` en Rust = `b()` en C++) ; `PreparedMarker` remplaçait le gradient réel Canny par la normale analytique et forçait `scale = 1.0`.

## Décision

Aligner intégralement S1–S7 sur le code C++ de référence :
- `downsample_2` fidèle à `cv::resize` `INTER_LINEAR` ;
- `field_descent`, `vote`, `edge_linking`, `ellipse_growing`, `add_candidate_flow_to_cctag` (rejet strict, sans repli `strict = false`), `rasterize_perimeter`, `flowComponentAssembling` (score max) et décalage `+0.5` de `outer_ellipse` fidèles au C++ ;
- déduplication par deux passes `update_markers` avec `markers_equal` (`isEqual`, rayon `0.5 * major_axis`) et conservation des gradients réels Canny (`OuterPoint`) ainsi que `scale = 2^level` et `initial_center`.

## Conséquences

- Positif : 100 % de correspondance S1–S3, mêmes candidats S5 par niveau, et 100 % de rappel/précision (erreur < 0,35 px) sur les fixtures officielles `01.png` et `02.png`.
- Négatif : les tests synthétiques historiques qui exploitaient le bug de chaînes partielles ou un rayon inversé ont dû être corrigés.
