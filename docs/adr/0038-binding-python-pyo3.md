# ADR-0038 — Bindings Python `cctag` via PyO3, `rust-numpy` et Maturin (`abi3`)

- **Statut** : Accepté
- **Date** : 2026-12-18

## Contexte

Les utilisateurs en photogrammétrie, robotique et vision par ordinateur travaillent majoritairement en Python avec **NumPy** et **OpenCV** (où les images couleur sont chargées en **BGR** par défaut) ou **Pillow**. Ils attendent :
- une API en une ligne (`cctag.detect(source)`), acceptant indifféremment chemin fichier, `np.ndarray` ou `PIL.Image` ;
- un support natif et sans copie couleur du format BGR (ainsi que RGBA/BGRA) et des tranches non contiguës ;
- la libération du GIL (`py.allow_threads`) sur les calculs Rust et les traitements par lots parallèles ;
- un typage strict complet (`py.typed` + stubs `.pyi` vérifiés par `mypy --strict`) sans dépendance lourde obligatoire (seul `numpy` est requis) ;
- aucune exigence de `libpython` pour compiler le workspace Rust pur (`cctag-core` + `cctag-cli`).

## Décision

1. **Support natif BGR/RGBA/BGRA dans `cctag-core`** :
   - `color_buffer_to_gray` et `detect_raw_bgr`, `detect_raw_rgba`, `detect_raw_bgra` convertissent directement vers `GrayImage` en luminance BT.601 fixe (identique à OpenCV `cvtColor`), sans allouer de copie couleur intermédiaire (~72 Mo économisés sur 24 MP).
   - `OverlayStyle::to_bgr()` et `draw_markers_raw(..., bgr)` dessinent en place sur tampons RGB ou BGR.
2. **Crate `crates/cctag-py` isolé du workspace Cargo** :
   - Exclu de `[workspace]` via `exclude = ["crates/cctag-py"]` pour que `cargo test --workspace` reste autonome sans Python.
   - Compilé en module natif `_cctag` avec `pyo3 = "0.24"` (`abi3-py39`), `numpy = "0.24"` et `maturin` (paquet PyPI `cctag-rs`, module importable `cctag`).
3. **API à deux niveaux et wrapper Python typé** :
   - Noyau Rust `_cctag` exposant `Params` (33 champs + presets), `MarkerBank`, `Detector`, `Marker`, `Ellipse`, `Status`, `OverlayStyle`, `draw_overlay_array`, `draw_overlay_file`, `generate`, `generate_svg`, et la hiérarchie d'exceptions (`CctagError` → `InvalidParamsError`, `InvalidImageError`, `BankError`).
   - Surcouche Python `cctag` (`__init__.py`, `result.py`, `_input.py`, `_cctag.pyi`, `py.typed`) offrant le polymorphisme fichier / NumPy / PIL, `color_order="rgb" | "bgr"`, `DetectionResult` (compatible `Sequence[Marker]`, `.reliable`, `.centers()`, `.to_csv()`, `.to_json()`, `.to_pandas()`, `.to_polars()`, `_repr_html_()`), validée sous `mypy --strict` et `ruff`.

## Conséquences

- **Positif** : installation simple via wheels `abi3` (Python ≥ 3.9) sans OpenCV ni compilateur C++ ; zéro copie sur tableaux NumPy C-contigus ; parité exacte avec `cctag-core` ; aucune régression ni contrainte de compilation sur `cctag-core` / `cctag-cli`.
- **Négatif** : la mise à jour d'un champ de `Params` dans `cctag-core` doit être répercutée dans `crates/cctag-py/src/params.rs` et `_cctag.pyi` (couverte par `test_params_all_fields_copy_and_dict`).
