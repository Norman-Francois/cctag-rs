> **Note** : Documentation française (dernière synchronisation : 2026-12-20). La référence maintenue en priorité est le site anglais (`docs/en/`).

# Guide utilisateur & Manuel CLI (`cctag`)

Ce guide s'adresse aux **techniciens, photogrammètres, opérateurs terrain** ainsi qu'aux **utilisateurs avancés** qui souhaitent détecter et exploiter des marqueurs CCTag depuis la ligne de commande, sur une image isolée comme sur un chantier complet de plusieurs centaines de photos haute résolution.

---

## 1. Comprendre les marqueurs CCTag

Un marqueur CCTag est une cible fiduciaire composée de **`N` couronnes circulaires concentriques** noires et blanches (`2N` cercles frontières au total) entourées d'un anneau externe noir.

```text
  Couronne externe noire (bord de référence : rayon r_out)
    └── Alternance blanc / noir / ... vers le centre (disque central blanc)
```

| Type | `-n` / `n_crowns` | Nombre de cercles (`2N`) | Identifiants valides | Usages recommandés |
| :--- | :---: | :---: | :---: | :--- |
| **3 couronnes** | `3` (défaut) | 6 ellipses | **`0` à `31`** (32 marqueurs) | Photogrammétrie courante, cibles moyennes à petites, tolérance maximale au flou et à la distance |
| **4 couronnes** | `4` | 8 ellipses | **`0` à `127`** (128 marqueurs) | Grands sites nécessitant > 32 cibles distinctes, à condition d'avoir assez de pixels par cible |

### Convention d'identifiants (`0-based`)

`cctag` utilise la convention **0-based** (`0..31` en 3 couronnes, `0..127` en 4 couronnes), identique au binaire officiel `./detection` d'`alicevision/CCTag`, à sa suite de régression et aux fichiers imprimables `markersToPrint/0000.pdf` à `0031.pdf` ([ADR-0033](adr/0033-convention-id-zero-based.md)).

> [!NOTE]
> Si vous utilisez la méthode bas-niveau Rust `MarkerBank::identify()` directement sur un vecteur de ratios, celle-ci renvoie des identifiants **1-based** (`1..32`) comme `CCTagMarkersBank::identify()` en C++. Tout le pipeline de détection (`cctag` CLI et `cctag_core::detect`) renvoie bien des IDs **0-based** (`0..31`).

---

## 2. Bonnes pratiques terrain & photogrammétrie

La robustesse de CCTag repose sur la visibilité des `2N` contours concentriques :

1. **Taille apparente du marqueur dans l'image** :
   - **Minimum technique absolu** : périmètre externe ≥ `50 px` (soit un diamètre d'environ `16 px`), en dessous duquel le filtre historique `REAL_SIZE_REJECTION` rejette systématiquement le candidat.
   - **Recommandé en photogrammétrie (3 couronnes)** : diamètre externe de **`40` à `200 px`** dans l'image (périmètre `125` à `630 px`). Au-delà de `~350 px` de rayon, il faut souvent augmenter `--layers` (par défaut `4`, adapté jusqu'à des cibles de `~200–250 px` de rayon sur 24 MP).
   - **En 4 couronnes** : prévoir environ 30–40 % de pixels de diamètre en plus pour que les couronnes internes restent résolues après lissage Canny.
2. **Perspective et inclinaison** :
   - L'algorithme accepte jusqu'à un rapport de demi-axes `a / b <= 8.0` (soit une inclinaison théorique jusqu'à ~82°), mais pour la précision métrique en *bundle adjustment*, privilégier des angles de prise de vue **≤ 60°** (`a / b <= 2.0`).
3. **Zone de garde (marge blanche)** :
   - Conserver une bordure blanche dégagée autour de la couronne externe noire d'au moins **20–30 % du rayon externe** afin que les opérateurs Canny (noyau `9×9`) et les coupes d'identification disposent d'un fond propre.
4. **Bords d'image et occultations** :
   - Un marqueur légèrement coupé au bord (ex. `id=16` à `x ≈ 15 px` sur `01.png`) reste souvent détectable, mais sa précision centre peut se dégrader à `~0,3–0,4 px` au lieu de `< 0,05 px`. En métrologie, écarter les cibles touchant le cadre.
5. **Exposition** :
   - Éviter le blanc brûlé / noir bouché sur la cible (support mat conseillé pour éviter les reflets spéculaires). La détection travaille en niveaux de gris (`u8` luminance).

---

## 3. Référence complète de la CLI (`cctag`)

### Syntaxe générale

```bash
cctag -i <ENTREE>... [OPTIONS]
```

### Formats d'image acceptés

Lecture via la crate `image` : **PNG** (`.png`), **JPEG** (`.jpg`, `.jpeg`), **BMP** (`.bmp`), **TIFF** (`.tif`, `.tiff`) — extensions insensibles à la casse.

### Tableau des options

| Option | Alias | Valeur par défaut | Description détaillée |
| :--- | :--- | :--- | :--- |
| `-i, --input <CHEMIN>...` | — | *(obligatoire)* | Un ou plusieurs fichiers image et/ou dossiers. Si un seul fichier est passé, mode mono-image (compatible v0.1). Sinon, mode **batch** trié lexicographiquement. |
| `-n, --n-crowns <N>` | — | `3` | Type de marqueur : `3` ou `4` couronnes. |
| `--bank <FICHIER>` | — | *(banque intégrée)* | Fichier texte de signatures personnalisées (une signature par ligne, flottants séparés par des espaces). |
| `-j, --jobs <N>` | `--threads` | *(auto = tous les cœurs)* | Nombre de threads CPU : `0` = automatique (tous les cœurs), `1` = strictement séquentiel, `N >= 2` = pool de `N` threads. |
| `--max-concurrent-images <K>` | `--concurrent-images` | `2` | En mode batch, nombre maximal d'images décodées et traitées simultanément (`>= 1`). Réduit drastiquement le pic RAM sur les photos haute définition. |
| `--layers <N>` | — | `4` | Nombre de niveaux de pyramide multi-résolution construits et traités (affecte à la fois `number_of_multires_layers` et `number_of_processed_multires_layers`). |
| `--recursive` | — | `false` | Parcourt récursivement les sous-dossiers lorsqu'une entrée `-i` est un dossier. |
| `--json` | — | `false` | Écrit la sortie structurée au format JSON sur `stdout`. |
| `--csv` | — | `false` | Écrit la sortie au format CSV (`image,id,status,x,y,a_outer,b_outer,angle_rad,quality,pyramid_level`). |
| `--overlay <CHEMIN>` | — | *(aucun)* | Mode simple : fichier couleur annoté (ellipses, croix au centre, ID). Mode batch : dossier recevant `<nom>_overlay.png`. |
| `--all` | — | `false` | Inclut aussi les détections non fiables (`Unidentified`, `NoSelectedCuts`, `Rejected`). Utile pour le diagnostic. |
| `--stats` | — | `false` | Affiche sur `stderr` le résumé d'exécution (`images`, `ok`, `reliable`, temps mur `elapsed_ms`/`wall_ms`, `threads`). |
| `-h, --help` | — | — | Affiche l'aide synthétique. |

---

## 4. Recettes pratiques

### Détecter sur une photo et générer un contrôle visuel

```bash
./target/release/cctag -i photo.jpg --overlay controle.png --stats
```

Toutes les ellipses détectées (`6` par marqueur 3 couronnes) sont tracées en vert sur `controle.png`.

### Traiter un dossier complet de chantier 24 MP

```bash
./target/release/cctag \
  -i /data/chantier_photos \
  -n 3 \
  -j 0 \
  --max-concurrent-images 2 \
  --overlay /tmp/overlays \
  --stats \
  --json > chantier.json
```

- L'ordre des fichiers dans `chantier.json` est **toujours déterministe** (trié par chemin), même avec `-j 0`.
- Sur CPU 12 cœurs / 16 Go RAM avec des photos `6016×4000`, ce lot tourne à **~1,45 s/image** pour un pic RAM de **~2,45 GiB**.

### Traiter plusieurs dossiers ou fichiers récursivement

```bash
./target/release/cctag -i ./batch_a ./batch_b --recursive --json > tout.json
```

### Exporter directement en CSV pour tableur / photogrammétrie

```bash
./target/release/cctag -i ./chantier_photos -j 0 --csv > cibles.csv
```

En-tête généré : `image,id,status,x,y,a_outer,b_outer,angle_rad,quality,pyramid_level`.

### Générer des mires imprimables (SVG en millimètres ou PNG)

```bash
# Les 32 cibles SVG 3 couronnes (rayon 50 mm, marge 15 mm) avec croix grise centrale
./target/release/cctag generate --n-crowns 3 --ids all --format svg --radius-mm 50 --margin-mm 15 --add-cross --out ./cibles_svg

# Sous-ensemble en PNG haute définition (512×512 px)
./target/release/cctag generate -n 3 --ids 0..=5 --format png --size-px 512 --out ./cibles_png
```

Options disponibles pour `cctag generate` : `--n-crowns` (`3` ou `4`), `--ids` (`all`, `0,5,12` ou `0..=5`), `--format` (`svg` ou `png`), `--radius-mm` / `--margin-mm` / `--no-label` (SVG), `--size-px` / `--margin-ratio` (PNG), `--add-cross` (ajoute une petite croix grise centrée dans le disque blanc, équivalent à `--addCross` d'`alicevision/CCTag`, sans perturber la détection) et `--out`.

### Utiliser une banque personnalisée

```bash
./target/release/cctag -i mire.png --bank ma_banque.txt --json
```

Format attendu de `ma_banque.txt` (1 marqueur par ligne, `2N - 1` ratios strictement décroissants de l'intérieur vers l'extérieur) :

```text
2.000000 1.666667 1.428571 1.250000 1.111111
2.222222 1.666667 1.428571 1.250000 1.111111
```

### Diagnostiquer un marqueur non remonté

```bash
./target/release/cctag -i photo_difficile.jpg --all --overlay debug.png --json
```

- Si le marqueur apparaît avec `"status": "Unidentified"`, sa géométrie est bien détectée mais le contraste/netteté interne des couronnes ou les paramètres d'identification n'ont pas suffi.
- S'il n'apparaît pas même avec `--all`, il a été écarté en amont (trop petit `< 50 px` de périmètre, trop grand pour `--layers 4`, contour coupé ou flou trop fort pour Canny). Essayez `--layers 5` pour de très grands marqueurs proches de la caméra.

---

## 5. Formats de sortie

### Sortie texte (sans `--json`)

Mode fichier unique :

```text
id=Some(0) status=Reliable center=(884.71, 812.05) quality=1.420
id=Some(15) status=Reliable center=(932.15, 963.59) quality=1.312
```

Mode batch :

```text
/data/survey/photo_01.jpg (8 marqueurs, 2086.4ms)
  id=Some(0) status=Reliable center=(946.44, 1079.37) quality=1.574
  ...
```

### Sortie JSON — Mode fichier unique (`[DetectedMarker]`)

```json
[
  {
    "id": 0,
    "center": { "x": 884.71, "y": 812.05 },
    "ellipses": [
      { "center": { "x": 884.70, "y": 812.05 }, "a": 24.6, "b": 22.1, "angle": 0.41 },
      "..."
    ],
    "homography": [0.02, 0.001, -17.8, ...],
    "pyramid_level": 1,
    "scale": 2.0,
    "quality": 1.42,
    "status": "Reliable"
  }
]
```

### Sortie JSON — Mode batch (`[BatchFileResult]`)

```json
[
  {
    "path": "/data/survey/photo_01.jpg",
    "markers": [ "..." ],
    "elapsed_ms": 2086.4
  },
  {
    "path": "/data/survey/corrupted.jpg",
    "error": "image decode error..."
  }
]
```

*(En batch, une image illisible n'interrompt pas le reste du lot : son entrée contient `error` au lieu de `markers`.)*

### Détail des champs et statuts

| Champ | Signification |
| :--- | :--- |
| `id` | `0..31` (3 couronnes) ou `0..127` (4 couronnes), ou `null` si non identifié (`--all`). |
| `center` | Coordonnées sous-pixel `(x, y)` dans le repère de l'image d'origine (origine `(0, 0)` au centre du pixel haut-gauche, convention OpenCV). |
| `ellipses` | Les `2N` ellipses concentriques détectées, **de la plus interne à la plus externe** (`ellipses.last()` est l'ellipse externe). `a >= b > 0`, `angle ∈ (-π/2, π/2]` en radians. |
| `homography` | Matrice `3×3` **image → plan du marqueur** (row-major). Envoie l'ellipse externe sur le cercle unité `x² + y² = 1` et `center` sur `(0, 0)`. |
| `pyramid_level` / `scale` | Niveau de pyramide (`0` = pleine résolution) et facteur d'échelle `2^pyramid_level` où la cible a été initialement extraite. |
| `quality` | Score de qualité issu du résidu normalisé d'optimisation (plus grand = meilleur ; utilisé lors de la déduplication multi-échelle). |
| `status` | `Reliable` (valide), `Unidentified` (localisé mais score Orazio ≤ `min_ident_proba`), `NoSelectedCuts` / `Rejected` (rejeté géométriquement ou en optimisation). |

---

## 6. Dimensionnement CPU / RAM (éviter tout gel PC)

Sur les grandes images (24 MP+), la RAM consommée dépend directement du nombre d'images décodées simultanément (`--max-concurrent-images`), pas seulement du nombre de threads (`-j`) : les threads se partagent le travail *à l'intérieur* de chaque image.

| Résolution image | RAM pic pour 1 image | RAM machine 8 Go | RAM machine 16 Go | RAM machine 32+ Go |
| :--- | :---: | :--- | :--- | :--- |
| **1080p / 2 MP** | `~80–120 MiB` | `-j 0 --max-concurrent-images 4` | `-j 0 --max-concurrent-images 8` | `-j 0 --max-concurrent-images 12` |
| **12 MP** | `~380 MiB` | `-j 0 --max-concurrent-images 2` | `-j 0 --max-concurrent-images 4` | `-j 0 --max-concurrent-images 6` |
| **24 MP (`6016×4000`)** | **`~760 MiB`** *(mesuré)* | `-j 0 --max-concurrent-images 1` *(~800 MiB)* | **`-j 0 --max-concurrent-images 2`** *(défaut, mesuré `~2,45 GiB`)* | `-j 0 --max-concurrent-images 4` |
| **48–60 MP** | `~1,5–2,0 GiB` | `-j 4 --max-concurrent-images 1` | `-j 0 --max-concurrent-images 1` | `-j 0 --max-concurrent-images 2` |

> [!TIP]
> Même avec `--max-concurrent-images 1`, **tous vos cœurs CPU restent exploités** en parallèle à l'intérieur de chaque photo (`S1` pyramide, `S2` Canny, `S3` vote et `S7` identification). C'est le meilleur réglage si vous avez 8 Go de RAM et des photos 24–50 MP.

---

## 7. Dépannage & FAQ

- **Mon PC ralentit ou swappe pendant un batch de grosses photos**  
  Réduisez `--max-concurrent-images 1` (et éventuellement `-j 4` pour garder des cœurs disponibles pour l'interface graphique).

- **Pourquoi `cctag-rust` diffère-t-il de `0,2–0,4 px` de `alicevision/CCTag` sur certains marqueurs ?**  
  À pleine résolution (`L=0`), l'original C++ ajoute un `+0.5 px` historique (`// todo@Lilian: + 0.5f`) qui n'existe pas aux niveaux `L>0`. Nous l'avons retiré à `L=0` pour unifier le repère pixel entre tous les niveaux et diviser l'erreur centre réelle par 4× à 12× ([ADR-0035](adr/0035-origine-pixel-coherente-l0.md)).

- **Est-ce que changer `-j` modifie les coordonnées détectées ?**  
  Non. Les sorties avec `-j 1`, `-j 4` et `-j 0` sont **strictement identiques bit à bit** ([ADR-0036](adr/0036-parallelisme-cpu-rayon.md)).

- **Un très gros marqueur proche de la caméra n'est pas détecté**  
  Par défaut `--layers` vaut `4` (réduction max `8×`). Passez `--layers 5` ou `--layers 6`.

- **Un marqueur très faiblement contrasté n'est pas détecté**  
  Utilisez l'API Rust avec des seuils Canny abaissés (voir les profils dans [REFERENCE_PARAMETRES.md](REFERENCE_PARAMETRES.md)).
