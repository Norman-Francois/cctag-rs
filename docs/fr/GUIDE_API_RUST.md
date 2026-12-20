> **Note** : Documentation française (dernière synchronisation : 2026-12-20). La référence maintenue en priorité est le site anglais (`docs/en/`).

# Guide développeur Rust (`cctag-core`)

Ce guide documente l'utilisation programmatique de la bibliothèque `cctag-core` : intégration Cargo, API haut niveau, traitement par lots, gestion des ressources, exploitation géométrique des ellipses et homographies, gestion des erreurs et accès bas niveau pour l'instrumentation.

---

## 1. Installation et features Cargo

Dans `Cargo.toml` :

```toml
[dependencies]
cctag-core = { path = "crates/cctag-core" }
image = "0.25"
```

### Features Cargo (`parallel` et `overlay`)

| Feature | Activée par défaut | Effet |
| :--- | :---: | :--- |
| `parallel` | **Oui** | Active `rayon` pour le parallélisme intra-image (S1, S2, S3, S7) et inter-images (`detect_batch`). |
| `overlay` | **Non** | Active le module pur Rust `cctag_core::overlay` (`OverlayStyle`, `draw_markers`, `render_overlay`) sur `image::RgbImage` sans aucune dépendance supplémentaire. |

Pour embarquer `cctag-core` sans `rayon` (cible minimale, mono-thread strict, WebAssembly/embarqué) :

```toml
[dependencies]
cctag-core = { path = "crates/cctag-core", default-features = false }
```

Même avec `default-features = false`, le code compile sans avertissement et conserve exactement la même API publique (`Params::num_threads` devient simplement inopérant sauf la validation `Some(0)` qui reste rejetée).

---

## 2. Cartographie de l'API publique

L'API racine de `cctag_core` (`crates/cctag-core/src/lib.rs`) est volontairement **plate** : pas de traits obligatoires, pas de lifetimes ni de génériques dans les signatures publiques ([ADR-0001](adr/0001-workspace-core-cli.md)).

### Fonctions d'entrée

| Fonction | Signature | Usage |
| :--- | :--- | :--- |
| `detect` | `(image: &GrayImage, params: &Params) -> Result<Vec<DetectedMarker>>` | Détection sur une image avec la banque intégrée (`n_crowns = 3` ou `4`). |
| `detect_with_bank` | `(image: &GrayImage, params: &Params, bank: &MarkerBank) -> Result<Vec<DetectedMarker>>` | Détection avec une banque personnalisée ou préchargée. |
| `detect_file` | `(path: impl AsRef<Path>, params: &Params) -> Result<Vec<DetectedMarker>>` | Charge un fichier disque (PNG/JPEG/TIFF/BMP) et détecte directement. |
| `detect_image` | `(image: &DynamicImage, params: &Params) -> Result<Vec<DetectedMarker>>` | Détecte depuis une `DynamicImage` (convertie en luminance). |
| `detect_raw_gray` | `(data: &[u8], width: u32, height: u32, stride: usize, params: &Params) -> Result<Vec<DetectedMarker>>` | Détection sur tampon brut 8 bits avec *stride* (caméra/GStreamer/FFI). |
| `detect_raw_rgb` | `(data: &[u8], width: u32, height: u32, params: &Params) -> Result<Vec<DetectedMarker>>` | Détection sur tampon brut RGB24 (`width * height * 3`, luminance BT.601 sans copie couleur). |
| `detect_raw_bgr` | `(data: &[u8], width: u32, height: u32, params: &Params) -> Result<Vec<DetectedMarker>>` | Détection sur tampon brut BGR24 (ordre OpenCV, sans copie couleur). |
| `detect_raw_rgba` / `detect_raw_bgra` | `(data: &[u8], width: u32, height: u32, params: &Params) -> Result<Vec<DetectedMarker>>` | Détection sur tampons 4 canaux (`width * height * 4`, alpha ignoré). |
| `color_buffer_to_gray` | `(data: &[u8], width: u32, height: u32, channels: usize, bgr: bool) -> Result<GrayImage>` | Conversion directe `1\|3\|4` canaux (RGB ou BGR) vers luminance BT.601. |
| `detect_batch` | `(images: &[&GrayImage], params: &Params) -> Result<Vec<Result<Vec<DetectedMarker>>>>` | Traitement par lots en parallèle borné (ordre d'entrée préservé). |
| `detect_batch_with_bank` | `(images: &[&GrayImage], params: &Params, bank: &MarkerBank) -> Result<Vec<Result<Vec<DetectedMarker>>>>` | Traitement par lots avec banque explicite réutilisée sans rechargement. |
| `render_marker_gray` / `_with_cross` | `(id, n_crowns, size_px, margin_ratio[, add_cross]) -> Result<GrayImage>` | Génère une mire sur-échantillonnée `8×8` (avec croix grise centrale optionnelle). |
| `render_marker_svg` / `_with_cross` | `(id, n_crowns, outer_radius_mm, margin_mm, show_id_label[, add_cross]) -> Result<String>` | Génère une mire vectorielle SVG en millimètres (avec croix grise centrale optionnelle). |

### Types publics réexportés à la racine

- [`Params`](../crates/cctag-core/src/params.rs) — configuration complète (33 champs, `Default`, `Serialize`, `Deserialize`).
- [`MarkerBank`](../crates/cctag-core/src/bank.rs) & `MAX_IDENTIFICATION_DISTANCE` (`0.6`) — banque de signatures.
- [`DetectedMarker`](../crates/cctag-core/src/lib.rs) — résultat complet d'un marqueur détecté.
- [`DetectionStatus`](../crates/cctag-core/src/lib.rs) — `Reliable`, `Unidentified`, `NoSelectedCuts`, `Rejected`.
- [`Ellipse`](../crates/cctag-core/src/geom/ellipse.rs) — `center: Point2`, `a: f32`, `b: f32`, `angle: f32`.
- [`Point2`](../crates/cctag-core/src/geom/point.rs) — `x: f32`, `y: f32` (arithmétique vectorielle incluse).
- [`EdgePoint`](../crates/cctag-core/src/geom/edge_point.rs) & `EdgeId` (`u32`).
- [`CctagError`](../crates/cctag-core/src/error.rs) & `Result<T>`.
- `Scalar` (`type Scalar = f32`).

---

## 3. Exemples pratiques

### Exemple 1 : Détection directe depuis fichier, presets `Params` et helpers

```rust
use cctag_core::{detect_file, Params};

fn scan(path: &str) -> cctag_core::Result<()> {
    let params = Params::three_crowns().with_threads(Some(4));
    for m in detect_file(path, &params)?.into_iter().filter(|m| m.is_reliable()) {
        let outer = m.outer_ellipse().expect("marqueur valide");
        println!(
            "id={} centre=({:.3}, {:.3}) a={:.2} b={:.2} lvl={} q={:.3}",
            m.id.unwrap(),
            m.center.x,
            m.center.y,
            outer.a,
            outer.b,
            m.pyramid_level,
            m.quality
        );
    }
    Ok(())
}
```

### Exemple 2 : Configuration avancée et sérialisation JSON (`serde`)

`Params` dérive `Serialize` et `Deserialize` avec `#[serde(default)]`, ce qui permet de ne surcharger que quelques clés dans un fichier de configuration :

```rust
use cctag_core::Params;

fn load_params(json_str: &str) -> Result<Params, Box<dyn std::error::Error>> {
    let params: Params = serde_json::from_str(json_str)?;
    params.validate()?;
    Ok(params)
}
```

Exemple de JSON partiel valide :

```json
{
  "n_crowns": 3,
  "num_threads": 4,
  "max_concurrent_images": 2,
  "number_of_multires_layers": 5,
  "number_of_processed_multires_layers": 5
}
```

### Exemple 3 : Traitement par lots (`detect_batch`) et maîtrise RAM/CPU

```rust
use cctag_core::{detect_batch_with_bank, DetectionStatus, MarkerBank, Params};
use image::GrayImage;

fn process_sequence(frames: &[GrayImage]) -> cctag_core::Result<()> {
    let refs: Vec<&GrayImage> = frames.iter().collect();
    let bank = MarkerBank::new(3)?;

    let params = Params {
        n_crowns: 3,
        num_threads: Some(8),       // pool dédié de 8 threads
        max_concurrent_images: 2,   // max 2 images traitées simultanément
        ..Params::default()
    };

    let per_image_results = detect_batch_with_bank(&refs, &params, &bank)?;
    for (frame_idx, res) in per_image_results.into_iter().enumerate() {
        match res {
            Ok(markers) => {
                let n_ok = markers
                    .iter()
                    .filter(|m| m.status == DetectionStatus::Reliable)
                    .count();
                println!("frame {frame_idx}: {n_ok} marqueurs fiables");
            }
            Err(err) => eprintln!("frame {frame_idx}: échec ({err})"),
        }
    }
    Ok(())
}
```

> [!IMPORTANT]
> **Intégration dans votre propre pool Rayon** : si votre application appelle déjà `cctag_core::detect()` depuis une boucle `par_iter()`, `cctag-core` détecte automatiquement la présence d'un worker Rayon actif (`rayon::current_thread_index().is_some()`) et **ne crée jamais de pool imbriqué**, même si `params.num_threads = Some(n)`. Si vous décodez des images 24 MP en amont, limitez néanmoins le nombre d'images vivantes simultanément en mémoire (cf. stratégie par paquets `chunks` de `detect_batch`).

### Exemple 4 : Banque personnalisée et correspondance 0-based / 1-based

```rust
use cctag_core::{detect_with_bank, MarkerBank, Params};
use std::io::Cursor;

fn custom_bank_example(img: &image::GrayImage) -> cctag_core::Result<()> {
    let text = "\
        2.000000 1.666667 1.428571 1.250000 1.111111\n\
        2.500000 1.818182 1.538462 1.250000 1.111111\n";
    let bank = MarkerBank::from_reader(Cursor::new(text))?;

    // Attention :
    // - bank.identify(&ratios) renvoie 1-based (Ok(1) ou Ok(2)), fidèle à CCTagMarkersBank::identify()
    // - DetectedMarker::id renvoie 0-based (Some(0) ou Some(1)), fidèle à CCTag::id()
    let id_1based = bank.identify(&[2.5, 1.82, 1.54, 1.25, 1.11])?;
    assert_eq!(id_1based, 2);

    let markers = detect_with_bank(img, &Params::default(), &bank)?;
    let _ = markers;
    Ok(())
}
```

### Exemple 5 : Exploiter `Ellipse` et `homography`

#### Invariants d'`Ellipse`

Toute `Ellipse` garantie par `Ellipse::new` respecte :
- `a >= b > 0.0` (`a` = demi-grand axe, `b` = demi-axe mineur, en pixels dans le repère image d'origine) ;
- `angle ∈ (-π/2, π/2]` en radians (orientation du demi-grand axe).

Méthodes géométriques disponibles sur `Ellipse` (`crates/cctag-core/src/geom/ellipse.rs`) :
- `conic(&self) -> Matrix3<f32>` et `Ellipse::from_conic(&conic)` ;
- `algebraic_distance(&self, p: Point2) -> f32` ;
- `polar_distance(&self, p: Point2) -> f32` et `radial_distance(&self, p: Point2) -> f32` ;
- `is_in_ellipse(&self, p: Point2) -> bool` ;
- `intersect_horizontal(&self, y: f32) -> Vec<f32>` ;
- `rasterize_perimeter(&self) -> usize`.

#### Utilisation de `DetectedMarker::homography`

`marker.homography` est une matrice `3×3` stockée en ligne par ligne (*row-major*), représentant la transformation **image → plan du marqueur** (où le marqueur physique est centré en `(0, 0)` avec un rayon externe égal à `1.0`).

```rust
use cctag_core::{DetectedMarker, Point2};

/// Projette un point image (px) dans le repère plan normalisé du marqueur.
fn image_to_marker_plane(marker: &DetectedMarker, p: Point2) -> Option<Point2> {
    let h = &marker.homography;
    let x = h[0] * p.x + h[1] * p.y + h[2];
    let y = h[3] * p.x + h[4] * p.y + h[5];
    let w = h[6] * p.x + h[7] * p.y + h[8];
    if w.abs() <= f32::EPSILON {
        None
    } else {
        Some(Point2::new(x / w, y / w))
    }
}
```

### Exemple 6 : Gestion exhaustive des erreurs (`CctagError`)

```rust
use cctag_core::{detect, CctagError, Params};

fn handle_errors(img: &image::GrayImage, params: &Params) {
    match detect(img, params) {
        Ok(markers) => println!("{} marqueurs trouvés", markers.len()),
        Err(CctagError::Config(msg)) => eprintln!("Paramètres invalides : {msg}"),
        Err(CctagError::InvalidImage(msg)) => eprintln!("Image invalide : {msg}"),
        Err(CctagError::Bank(msg)) => eprintln!("Erreur de banque : {msg}"),
        Err(CctagError::EllipseFitting(msg)) => eprintln!("Ajustement conique : {msg}"),
        Err(CctagError::Identification(msg)) => eprintln!("Identification : {msg}"),
        Err(CctagError::Io(err)) => eprintln!("Erreur E/S : {err}"),
    }
}
```

---

## 4. Accès bas niveau (recherche, instrumentation, étape par étape)

Les modules internes de `cctag_core` sont exposés publiquement pour permettre les tests unitaires, les benchmarks et l'inspection étape par étape :

- `cctag_core::imaging` : `Pyramid`, `PyramidLevel`, `canny`, `EdgeMap`, `EdgePointCollection`.
- `cctag_core::detection` : `vote`, `VoteResult`, `build_candidates`, `build_candidates_with_rng`, `finalize_level_markers_with_rng`, `fit_ellipse`, `fit_ellipse_points`, `Pcg32`, `median`.
- `cctag_core::identify` : `PreparedMarker`, `OuterPoint`, `identify_prepared`.

Un exemple complet d'instrumentation qui exécute et exporte les sorties intermédiaires **S1 à S7** est fourni dans [dump_stages.rs](../crates/cctag-core/examples/dump_stages.rs) :

```bash
cargo run --release --example dump_stages -p cctag-core -- <input.gray> 3 /tmp/out_rs 4
```

---

## 5. Conception orientée FFI (Python / C / R)

Conformément à [ADR-0001](adr/0001-workspace-core-cli.md) et à la section 10 du [DAT](DAT.md) :
- Aucun type exposé par `detect` / `detect_batch` ne contient de générique, de trait object (`dyn`) ni de durée de vie (`'a`).
- Un futur crate `cctag-ffi` pourra directement exposer `detect` sur tampon brut `(data: *const u8, width: u32, height: u32)` vers C (`extern "C"`), Python (`PyO3` / `maturin`) ou R (`extendr`) sans modifier `cctag-core`.
