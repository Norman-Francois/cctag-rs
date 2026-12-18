# ADR-0036 — Parallélisme CPU déterministe (`rayon`) et maîtrise mémoire 24 MP

- **Statut** : Accepté
- **Date** : 2026-12-18

## Contexte

En mode séquentiel mono-cœur, une photo DSLR `6016×4000` (24 MP, 4 niveaux de pyramide) prenait `~7,06 s` (décodage JPEG inclus), et la phase 8 du DAT prévoyait un parallélisme `rayon` déterministe.

Un premier essai naïf de parallélisme batch non borné sur `12` threads a saturé les `16 GiB` de RAM de la machine :
- `pipeline.rs` conservait simultanément `maps[0..3]` (`map.clone()`, `336 Mo` au niveau 0) et `collections[0].clone()` (`304 Mo`).
- `EdgePointCollection::grid` stockait `Vec<Option<EdgeId>>` (`8 o/px` = `192 Mo` au niveau 0).
- `canny` gardait tous ses tampons intermédiaires (`mag`, `edges`, `dx_i`, `dy_i`, `map`) alloués jusqu'à la fin.
- Rayon lançait jusqu'à `N_threads` images en parallèle (`~1,2–1,5 Go/image`).

## Décision

### 1. API Rust et feature Cargo configurables
- Feature Cargo **`parallel`** (activée par défaut, `default = ["parallel"]`, désactivable via `--no-default-features` pour compiler sans `rayon`).
- **`Params::num_threads: Option<usize>`** (`None` = auto/tous les cœurs, `Some(1)` = séquentiel pur, `Some(n)` = pool dédié de `n` threads ; `Some(0)` rejeté par `Params::validate()`).
- **`Params::max_concurrent_images: usize`** (défaut `2`, validé `>= 1`) bornant le nombre d'images traitées simultanément en batch.
- **`detect_batch` / `detect_batch_with_bank`** dans `cctag_core` : traitent `images.chunks(params.max_concurrent_images)` via `par_iter()` dans un unique pool Rayon (sans pools imbriqués grâce à `rayon::current_thread_index().is_some()` dans `parallel::run_with_threads`).

### 2. Parallélisme intra-image strictement bit-à-bit déterministe
- **S1 (`pyramid.rs::downsample_2`)** : table `fx` précalculée, accès brut `as_raw()`, parallélisation par lignes (`par_chunks_mut`).
- **S2 (`canny.rs`)** : `filter_9x9` parallélisé par lignes avec chemin rapide intérieur sans bornes tout en préservant **l'ordre exact `(ky, kx)` des additions `f32`** (0 ULP d'écart) ; parallélisation par lignes de `mag`, `thin` et de la construction des vecteurs de sortie.
- **S3 (`vote.rs`)** : boucle 1 (`before`, `after`) parallélisée par `EdgeId` ; boucle 2 (`vote_for_point`) calculée en parallèle puis **réduite séquentiellement dans l'ordre exact `0..n`** sur `voters`, `flow_length` et `seeds`.
- **S6–S7 (`pipeline.rs`)** : S6 (`prepare_marker`) reste séquentielle pour préserver le flux `Pcg32`, puis S7 (`identify_prepared`, lecture seule) est parallélisée sur les candidats préparés.

### 3. Maîtrise de l'empreinte mémoire
- `EdgePointCollection::grid` passe de `Vec<Option<EdgeId>>` (`8 o/px`) à `Vec<u32>` avec sentinelle `u32::MAX` (`4 o/px`, `-96 Mo` au niveau 0 en 24 MP).
- `canny` libère immédiatement `map`/`stack`, `edges`, `mag`, `dx_i` et `dy_i` dès qu'ils ne sont plus utiles.
- `pipeline.rs` traite les niveaux `L-1 .. 0` séquentiellement en ne gardant que les `OuterPoint` de repli des marqueurs retenus, libère `EdgeMap` dès la fin du vote (`-336 Mo` au L0), puis libère `pyramid` et `level0` avant S7.

### 4. CLI batch (`cctag-cli`)
- `-i, --input <PATH>...` accepte fichiers ou dossiers (`--recursive` optionnel).
- `-j, --jobs <N>` (alias `--threads`, `0` = auto, `1` = séquentiel).
- `--max-concurrent-images <K>` (alias `--concurrent-images`, défaut `2`).
- `--layers <N>` et `--stats` (temps mur, RSS/marqueurs fiables sur `stderr`), compatibilité complète conservée en mode fichier unique.

## Conséquences (mesurées sur photos 24 MP `6016×4000`, CPU 12 threads)

- **Identité bit à bit** : `detect(&img, &Some(1)) == detect(&img, &Some(4)) == detect(&img, &None)` vérifiée sur tests synthétiques, `01.png`/`02.png` et `DSC_0368.JPG` (`diff -q` sur JSON : 0 octet d'écart).
- **Mono-image (`DSC_0368.JPG`, décodage JPEG inclus)** :
  - `-j 1` : `7063,7 ms` | pic RSS `759,0 MiB`
  - `-j 4` : `2725,4 ms` (`2,59×`) | pic RSS `737,3 MiB`
  - `-j 0` (auto 12 cœurs) : **`2095,3 ms` (`3,37×`)** | pic RSS **`759,5 MiB`**
- **Batch 20 photos 24 MP (`avant`, `-j 0 --max-concurrent-images 2`)** : **`29,02 s`** au total (`~1,45 s/image`, `~5×` plus rapide que le séquentiel) avec un pic RSS maîtrisé à **`2505,5 MiB`** (`~2,45 GiB`).
- **Compromis** : le facteur `max_concurrent_images = 2` borne la RAM sous `~2,5 GiB` sur un lot 24 MP au prix d'un léger effet barrière entre paquets de 2 images, ajustable via CLI ou `Params`.
