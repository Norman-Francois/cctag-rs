# ADR-0033 — Convention d'identifiants 0-based pour `DetectedMarker::id`

- **Statut** : Accepté
- **Date** : 2026-12-18

## Contexte

Dans `alicevision/CCTag`, deux conventions coexistent :
- `CCTag::id()` (`Identification.cpp:1430`), les sorties du binaire `./detection` (`x y id status`), la suite de régression (`Regression.cpp`) et les fichiers imprimables (`markersToPrint/0000.pdf..0031.pdf`) utilisent des identifiants **0-based** (`0..31` pour 3 couronnes, `0..127` pour 4 couronnes) ;
- `CCTagMarkersBank::identify()` (`CCTagMarkersBank.cpp:116`) renvoie `imin + 1` (**1-based**).

Dans `cctag-core`, `DetectedMarker::id` renvoyait `Some(index + 1)` (1-based), créant un décalage systématique de `+1` vis-à-vis de `CCTag::id()` et de `scripts/compare.py`.

## Décision

- Aligner `DetectedMarker::id` sur la convention **0-based** (`Some(index)`) de `CCTag::id()` et de `./detection`.
- Conserver `MarkerBank::identify()` en **1-based** (`Ok(index + 1)`), fidèle à `CCTagMarkersBank::identify()`.

## Conséquences

- Positif : comparaison directe sans conversion entre `cctag-cli --json`, `./detection` et `scripts/compare.py` ; cohérence avec `markersToPrint/0000..0031`.
- Négatif : changement de convention (+1 -> 0-based) sur `DetectedMarker::id` pour les appelants Rust existants.
