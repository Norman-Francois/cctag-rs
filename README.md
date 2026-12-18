# CCTag Rust

Portage **100 % Rust**, déterministe et parallélisé de [alicevision/CCTag](https://github.com/alicevision/CCTag) — détecteur et identificateur de marqueurs fiduciaires circulaires concentriques pour la photogrammétrie, la robotique et la métrologie (Calvet et al., CVPR 2016).

## Pourquoi CCTag Rust ?

- **Zéro dépendance native C++** : ni OpenCV, ni Eigen, ni Boost, ni CUDA requis à la compilation ou à l'exécution.
- **Fidélité algorithmique vérifiée** : pipeline complet S1–S7 validé étape par étape face à `alicevision/CCTag` (`76f79a21`), avec en plus une correction d'origine pixel cohérente au niveau 0 ([ADR-0035](docs/adr/0035-origine-pixel-coherente-l0.md)).
- **Déterminisme bit à bit** : résultats strictement identiques en séquentiel (`-j 1`), multi-thread (`-j 4`, `-j 0`) et en lot (`detect_batch`).
- **Rapide et sobre en mémoire** : traitement d'une photo 24 MP en **~2,1 s** (gain `3,37×` sur CPU 12 cœurs) et d'un lot de 20 photos 24 MP en **29 s** avec pic RAM borné à **~2,45 GiB** ([ADR-0036](docs/adr/0036-parallelisme-cpu-rayon.md)).
- **Conçu pour tous les usages** : binaire CLI prêt pour les dossiers de photogrammétrie, bibliothèque `cctag-core` à API plate adaptée aux futurs bindings FFI (Python, C, R).

---

## Démarrage rapide (2 minutes)

### Prérequis

- Chaîne Rust stable (`rustup` / `cargo`, édition 2021).

### 1. Compiler le binaire CLI

```bash
cargo build --release -p cctag-cli
# Binaire généré : ./target/release/cctag
```

*(Option sans `rayon`, purement mono-thread : `cargo check -p cctag-core --no-default-features`.)*

### 2. Détecter les marqueurs avec la CLI

```bash
# Image unique + aperçu annoté
./target/release/cctag -i fixtures/golden/01.png --overlay /tmp/overlay.png

# Dossier complet de photogrammétrie (multi-cœur borné en RAM + stats)
./target/release/cctag -i /chemin/vers/photos -j 0 --max-concurrent-images 2 --stats --json > resultats.json
```

### 3. Utiliser la bibliothèque en Rust

```toml
# Cargo.toml
[dependencies]
cctag-core = { path = "crates/cctag-core" }
image = "0.25"
```

```rust
use cctag_core::{detect, DetectionStatus, Params};

fn main() -> cctag_core::Result<()> {
    let img = image::open("fixtures/golden/01.png")
        .map_err(|e| cctag_core::CctagError::InvalidImage(e.to_string()))?
        .to_luma8();

    let params = Params::default(); // 3 couronnes, tous les cœurs auto
    for marker in detect(&img, &params)? {
        if marker.status == DetectionStatus::Reliable {
            println!(
                "ID {:?} en ({:.2}, {:.2}) | qualité={:.3}",
                marker.id, marker.center.x, marker.center.y, marker.quality
            );
        }
    }
    Ok(())
}
```

---

## Performances et précision vérifiées

### Fidélité et précision

| Jeu de validation | Résultat | Précision / Écart observé |
| :--- | :---: | :--- |
| Fixtures officielles `01.png` & `02.png` (`1920×1440`, 11 marqueurs) | **11/11** (`prec=1.0000`, `rec=1.0000`) | S1/S2/S3 = `1.0000`, max `0,35 px` (`01.png`) / `0,38 px` (`02.png`, dont décalage volontaire ADR-0035 à `L=0`) |
| Mires synthétiques sur-échantillonnées `8×8` (vérité terrain exacte) | **3/3** (à `L=0` et multi-niveaux) | Erreur centre `0,021 px` (ellipse inclinée), `0,054 px` (cercle), `0,131 px` (cercle décentré) |
| Corpus réel DSLR `avant` + `apres` (`46` photos `6016×4000`, `269` cibles) | **`268/269`** (`prec=1.0000`, `rec=0.9963`) | Écart médian `0,034 px` à niveau égal (`0,078 px` global) face à l'oracle C++ |

### Vitesse et empreinte mémoire (photos DSLR 24 MP `6016×4000`, CPU 12 threads)

| Scénario | Temps d'exécution | Pic RAM (RSS) |
| :--- | :---: | :---: |
| `DSC_0368.JPG` — séquentiel (`-j 1`, JPEG inclus) | `7063,7 ms` | `759,0 MiB` |
| `DSC_0368.JPG` — 4 threads (`-j 4`, JPEG inclus) | `2725,4 ms` (`2,59×`) | `737,3 MiB` |
| `DSC_0368.JPG` — auto 12 threads (`-j 0`, JPEG inclus) | **`2095,3 ms` (`3,37×`)** | **`759,5 MiB`** |
| Lot de 20 photos `avant` (`-j 0 --max-concurrent-images 2`) | **`29,02 s`** (`~1,45 s/image`, `~5×`) | **`2505,5 MiB`** (`~2,45 GiB`) |

---

## Documentation complète

| Document | Public visé | Contenu |
| :--- | :--- | :--- |
| [Guide utilisateur & CLI](docs/GUIDE_UTILISATEUR.md) | Techniciens, photogrammètres, utilisateurs | Marqueurs 3/4 couronnes, prises de vue terrain, toutes les options CLI, recettes batch/overlay/CSV, dimensionnement RAM/CPU, dépannage |
| [Guide API Rust](docs/GUIDE_API_RUST.md) | Développeurs Rust | Intégration `cctag-core`, `detect`, `detect_batch`, banques personnalisées, ellipses, homographie, gestion d'erreurs, FFI |
| [Référence des paramètres](docs/REFERENCE_PARAMETRES.md) | Utilisateurs avancés, intégrateurs | Les 33 champs de `Params`, seuils heuristiques, règles de validation, profils prêts à l'emploi |
| [Algorithme & Architecture interne](docs/ALGORITHME_ET_TECHNIQUE.md) | Chercheurs, contributeurs | Pipeline mathématique S1–S7, équations, conventions géométriques, déterminisme Rayon, gestion mémoire 24 MP |
| [DAT](docs/DAT.md) & [ADR](docs/adr/README.md) | Architectes | Document d'Architecture Technique (v0.3) et les 36 enregistrements de décisions d'architecture |
| [Oracle & validation](docs/ORACLE.md) | Mainteneurs | Protocole de comparaison étape par étape face à `alicevision/CCTag` (`scripts/compare_stages.py`, `scripts/compare.py`) |

---

## Structure du dépôt

```text
crates/cctag-core/       Bibliothèque pure Rust (détection S1–S7, banque, paramètres, batch)
crates/cctag-cli/        Binaire CLI `cctag` (image unique et mode dossier parallèle)
docs/                    Guides utilisateur/API, référence paramètres, DAT, ADR, oracle
fixtures/                Images de test et fixtures officielles CCTag
scripts/                 Scripts de comparaison oracle C++ / Rust (S1–S7 et final)
```

## Licence

MPL-2.0 (identique au projet `alicevision/CCTag` d'origine).
