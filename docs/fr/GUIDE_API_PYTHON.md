> **Note** : Documentation française (dernière synchronisation : 2026-12-20). La référence maintenue en priorité est le site anglais (`docs/en/`).

# Guide développeur Python (`cctag` / `cctag-rs`)

Ce guide documente l'installation, l'architecture et l'utilisation complète du package Python **`cctag-rs`** (`import cctag`), construit au-dessus de [`cctag-core`](../crates/cctag-core) via **PyO3**, **`rust-numpy`** et **Maturin** ([ADR-0038](adr/0038-binding-python-pyo3.md)).

- **Zéro dépendance C++ / OpenCV** : seul `numpy >= 1.22` est requis à l'exécution.
- **Zéro copie sur tableaux C-contigus** : lecture directe des tampons NumPy 2D (`H×W`) et 3D (`H×W×1|3|4`).
- **Support natif OpenCV `BGR` / `BGRA`** : conversion directe vers la luminance BT.601 côté Rust sans allouer de copie couleur intermédiaire (`color_order="bgr"`).
- **GIL libéré** : tous les calculs lourds (`detect`, `detect_batch`, `draw_overlay`, `generate`) relâchent le GIL (`py.allow_threads`), permettant le multi-threading Python comme le parallélisme Rayon natif.
- **Typage strict PEP 561** : stubs complets (`_cctag.pyi` + `py.typed`) validés sous `mypy --strict`.

---

## 1. Installation et prérequis

### Environnement de développement local (depuis le dépôt)

```bash
python3 -m venv .venv
source .venv/bin/activate
pip install maturin numpy

# Compilation et installation en mode éditable (release optimisé)
maturin develop -m crates/cctag-py/Cargo.toml --release
```

### Dépendances optionnelles (extras)

| Extra | Usage |
| :--- | :--- |
| `pandas` (`>= 1.5`) | Active `DetectionResult.to_pandas()` |
| `polars` (`>= 0.20`) | Active `DetectionResult.to_polars()` |
| `pillow` (`>= 9.0`) | Lecture directe d'objets `PIL.Image.Image` (le duck-typing reste actif sans extra) |
| `dev` | `pytest`, `mypy`, `ruff` pour exécuter les tests et vérifications strictes |

```bash
pip install 'cctag-rs[pandas,pillow]'
```

---

## 2. Démarrage rapide (entrées polymorphes)

La fonction `cctag.detect()` accepte indifféremment :
- un chemin fichier (`str` ou `pathlib.Path` : PNG, JPEG, BMP, TIFF) ;
- un tableau `np.ndarray` `uint8` :
  - `(H, W)` ou `(H, W, 1)` (niveaux de gris),
  - `(H, W, 3)` (`RGB` ou `BGR`),
  - `(H, W, 4)` (`RGBA` ou `BGRA`, canal alpha ignoré) ;
- une image `PIL.Image.Image` (ou tout objet exposant `.mode`, `.size`, `.convert()` et `__array__()`).

```python
import cctag

# 1. Depuis un fichier
markers = cctag.detect("fixtures/golden/01.png", reliable_only=True)
for m in markers:
    print(f"ID={m.id} centre=({m.x:.2f}, {m.y:.2f}) qualité={m.quality:.3f}")

# 2. Depuis OpenCV (BGR natif, sans copie couleur)
import cv2
frame_bgr = cv2.imread("photo.jpg")
markers = cctag.detect(frame_bgr, color_order="bgr", crowns=3, threads=4)

# 3. Depuis une vue ou ROI NumPy non contiguë (géré automatiquement)
roi = frame_bgr[100:900, 200:1200]
markers_roi = cctag.detect(roi, color_order="bgr")
```

> [!IMPORTANT]
> Par défaut, `color_order="rgb"`. Si l'image provient de `cv2.imread()` ou d'un flux vidéo OpenCV, passez **`color_order="bgr"`** pour respecter l'ordre des canaux lors du calcul de luminance BT.601 et du rendu d'overlay.

---

## 3. Référence de l'API publique

### Fonctions principales

| Fonction | Signature résumée | Rôle |
| :--- | :--- | :--- |
| `detect` | `(source, *, params=None, crowns=3, threads=None, reliable_only=False, color_order="rgb") -> DetectionResult` | Détection sur une image unique. |
| `detect_batch` | `(sources, *, params=None, crowns=3, threads=None, max_concurrent=None, reliable_only=False, color_order="rgb") -> list[DetectionResult]` | Détection parallèle sur un lot (ordre préservé, GIL libéré). |
| `draw_overlay` | `(image, markers, *, style=None, color_order="rgb") -> NDArray[uint8]` | Dessine ellipses, croix sous-pixel et IDs en `(H, W, 3)` RGB ou BGR. |
| `generate` | `(marker_id, *, crowns=3, size=600, margin_ratio=0.15, add_cross=False) -> NDArray[uint8]` | Génère une mire `size × size` sur-échantillonnée `8×8`. |
| `generate_svg` | `(marker_id, *, crowns=3, outer_radius_mm=50.0, margin_mm=15.0, show_id_label=True, add_cross=False) -> str` | Génère une mire vectorielle SVG dimensionnée en millimètres. |

### Classes exportées

- `Detector(params=None, bank=None)` — détecteur réutilisable (évite de recharger la banque à chaque image sur flux vidéo ou dossier).
- `Params(...)` — les 33 paramètres du pipeline + 6 presets métier.
- `MarkerBank(n_crowns=3)` — banque de signatures (`from_file`, `from_text`, `identify`, `identify_zero_based`).
- `DetectionResult` — conteneur compatible `Sequence[Marker]` avec exports NumPy/CSV/JSON/DataFrame/HTML.
- `Marker` — marqueur détecté (figé/immuable).
- `Ellipse` — ellipse ajustée (`a >= b > 0`, `angle ∈ (-π/2, π/2]`).
- `Status` — `IntEnum` (`Reliable`, `Unidentified`, `NoSelectedCuts`, `Rejected`).
- `OverlayStyle` — couleurs et options de tracé de `draw_overlay`.

---

## 4. Configuration (`Params` et `MarkerBank`)

### Presets prêts à l'emploi

```python
p3 = cctag.Params.three_crowns()          # 3 couronnes (IDs 0..31)
p4 = cctag.Params.four_crowns()           # 4 couronnes (IDs 0..127)
large = cctag.Params.for_large_markers(3) # 5 niveaux de pyramide pour très grandes cibles
low_c = cctag.Params.for_low_contrast(3)  # Seuils Canny abaissés (0.005 / 0.02) et vote=1200
low_m = cctag.Params.low_memory(3)        # max_concurrent_images=1 (sobre en RAM sur 24+ MP)
loc   = cctag.Params.localize_only(3)     # Géométrie seule sans identification Orazio
```

### Réglage fin des 33 paramètres

Tous les champs de `cctag_core::Params` (détaillés dans [REFERENCE_PARAMETRES.md](REFERENCE_PARAMETRES.md)) sont accessibles en lecture/écriture et en arguments nommés à la construction :

```python
params = cctag.Params(
    n_crowns=3,
    canny_thr_low=0.01,
    canny_thr_high=0.04,
    number_of_multires_layers=5,
    number_of_processed_multires_layers=5,
    num_threads=4,
    max_concurrent_images=2,
)
params.seed = 271828
params.validate()          # Lève InvalidParamsError en cas d'incohérence
cfg_dict = params.to_dict() # Dictionnaire des 33 paramètres
params_copy = params.copy()
```

### Banque personnalisée (`MarkerBank`)

```python
bank = cctag.MarkerBank.from_file("ma_banque.txt")
# ou depuis une chaîne :
# bank = cctag.MarkerBank.from_text("2.0 1.666667 1.428571 1.25 1.111111\n")

detector = cctag.Detector(params=cctag.Params.three_crowns(), bank=bank)
res = detector.detect("mire.png", reliable_only=True)
```

> Note sur la convention d'indexation : `Marker.id` et `MarkerBank.identify_zero_based(ratios)` renvoient des indices **0-based** (`0..31` / `0..127`), tandis que `MarkerBank.identify(ratios)` conserve l'indexation **1-based** de `CCTagMarkersBank::identify()` en C++.

---

## 5. Exploiter `DetectionResult`, `Marker` et `Ellipse`

### Filtrage et exports rapides (`DetectionResult`)

`DetectionResult` implémente `collections.abc.Sequence[Marker]` (`len`, itération, indexation, slicing) :

```python
res = cctag.detect("photo.jpg")

reliable = res.reliable              # Sous-ensemble DetectionResult (Status.Reliable uniquement)
m0 = res.by_id(0)                    # Premier marqueur fiable d'ID 0 (ou None)
by_id_map = res.to_dict_by_id()      # dict[int, Marker]

centers = res.centers()              # np.ndarray float32 de forme (N, 2)
ids = res.ids()                      # list[int | None]

csv_str = res.to_csv("out.csv")      # Écrit sur disque si path fourni
json_str = res.to_json(indent=2)     # JSON identique à la CLI
df_pd = res.to_pandas()              # Nécessite pandas
df_pl = res.to_polars()              # Nécessite polars
```

Dans un notebook **Jupyter**, afficher directement `res` appelle `_repr_html_()` et rend un tableau HTML récapitulatif (ID, centre, qualité, niveau, statut).

### Géométrie sous-pixel et homographie (`Marker` & `Ellipse`)

```python
m = res.reliable[0]

# Identité, centre et qualité
print(m.id, m.center, m.x, m.y, m.quality, m.pyramid_level, m.scale, m.status)

# Homographie image -> plan normalisé (ellipse externe = cercle unité centré en (0, 0))
H = m.homography                     # np.ndarray float32 (3, 3)
corners = m.quad_corners()           # np.ndarray float32 (4, 2) : coins de [-1, 1]^2 dans l'image
bbox = m.bbox                        # (xmin, ymin, xmax, ymax) ou None

# Projections ponctuelles ou vectorisées (N, 2)
pt_plane = m.image_to_plane(m.x, m.y)
pt_img = m.plane_to_image(0.0, 0.0)

import numpy as np
pts = np.array([[m.x, m.y], [corners[0, 0], corners[0, 1]]], dtype=np.float32)
pts_plane = m.image_to_plane_many(pts)   # np.ndarray float32 (N, 2)
pts_back = m.plane_to_image_many(pts_plane)

# Ellipses concentriques (de la plus interne à la plus externe)
outer = m.outer_ellipse
if outer is not None:
    print(outer.center, outer.a, outer.b, outer.angle, outer.area, outer.eccentricity)
    contour = outer.sample_points(64)    # np.ndarray float32 (64, 2)
    C = outer.conic()                    # np.ndarray float32 (3, 3) : x^T C x = 0
    inside = outer.contains(m.x, m.y)    # True
```

---

## 6. Batch parallèle, multi-threading Python et RAM

### `detect_batch` (parallélisme Rayon borné)

```python
from pathlib import Path

files = sorted(Path("/data/chantier").glob("*.JPG"))
params = cctag.Params.three_crowns()
params.num_threads = 0               # None ou 0 -> auto (0 côté Python ? Utiliser None pour auto !)
```

> [!NOTE]
> En Python, **`params.num_threads = None`** signifie « utiliser tous les cœurs automatiquement », `1` signifie séquentiel, et `>= 2` fixe le nombre de threads. (Passer `0` lève `InvalidParamsError`, contrairement au flag CLI `-j 0`).

```python
params = cctag.Params(n_crowns=3, num_threads=None, max_concurrent_images=2)
results = cctag.detect_batch(files, params=params, reliable_only=True)
```

- L'ordre de `results` correspond exactement à celui de `files`.
- `max_concurrent_images=2` borne le pic mémoire à **~2,45 GiB** sur des photos 24 MP (`6016×4000`), même avec 12+ threads CPU.

### Appels concurrents depuis des threads Python

Comme tous les appels de calcul libèrent le GIL (`py.allow_threads`), vous pouvez appeler `detector.detect(...)` depuis un `concurrent.futures.ThreadPoolExecutor` :

```python
from concurrent.futures import ThreadPoolExecutor

detector = cctag.Detector(cctag.Params(n_crowns=3, num_threads=1))
with ThreadPoolExecutor(max_workers=4) as pool:
    results = list(pool.map(lambda p: detector.detect(p, reliable_only=True), files))
```

---

## 7. Overlay couleur (RGB / BGR) et générateur de cibles

### Overlay visuel

```python
style = cctag.OverlayStyle(
    reliable_color=(0, 255, 0),
    unidentified_color=(255, 165, 0),
    cross_color=(255, 40, 40),
    label_color=(255, 230, 0),
    draw_ellipses=True,
    draw_center_cross=True,
    draw_id_label=True,
    ellipse_samples=128,
)

# Sur image OpenCV BGR : renvoie un tableau BGR directement affichable
annotated_bgr = res.draw(frame_bgr, style=style, color_order="bgr")
cv2.imwrite("controle.png", annotated_bgr)

# Ou directement depuis un chemin disque (en RGB pour matplotlib/Pillow)
annotated_rgb = cctag.draw_overlay("photo.jpg", res, style=style, color_order="rgb")
```

### Générateur de mires imprimables (PNG / SVG)

L'option `add_cross=True` ajoute une **petite croix grise centrée** dans le disque blanc (`--addCross` d'`alicevision/CCTag`), pratique pour l'alignement optique ou la mesure au théodolite sans perturber la détection.

```python
# Mire NumPy (H, W) uint8 sur-échantillonnée 8x8
img = cctag.generate(marker_id=5, crowns=3, size=512, margin_ratio=0.15, add_cross=True)

# Mire vectorielle SVG en millimètres (prête à imprimer)
svg = cctag.generate_svg(
    marker_id=5,
    crowns=3,
    outer_radius_mm=50.0,
    margin_mm=15.0,
    show_id_label=True,
    add_cross=True,
)
with open("cctag3_0005.svg", "w", encoding="utf-8") as f:
    f.write(svg)
```

---

## 8. Gestion des erreurs et typage statique

### Hiérarchie d'exceptions

```text
Exception
 └── cctag.CctagError
      ├── cctag.InvalidParamsError   (ex. n_crowns=5, num_threads=0, seuils Canny invalides)
      ├── cctag.InvalidImageError    (ex. dtype != uint8, dimensions invalides, color_order inconnu, fichier absent)
      └── cctag.BankError            (ex. banque vide, format invalide, signature inconnue)
```

Les erreurs d'E/S système lors de l'ouverture d'une banque (`MarkerBank.from_file`) lèvent `OSError` / `FileNotFoundError`.

### Vérification statique (`mypy --strict`)

Le package embarque `py.typed` et `_cctag.pyi` :

```bash
mypy --strict mon_script.py
```
