//! Guides complets de prise en main, d'utilisation CLI, d'API Rust, de paramétrage
//! et d'architecture algorithmique pour **`cctag-core`** et **`cctag-cli`**.
//!
//! Ces chapitres constituent le manuel web officiel généré par `cargo doc` :
//!
//! | Guide | Public visé | Contenu principal |
//! | :--- | :--- | :--- |
//! | [`utilisateur`] | Techniciens, photogrammètres, utilisateurs | Marqueurs 3/4 couronnes, prises de vue, référence complète CLI, recettes, sorties JSON, dimensionnement RAM/CPU |
//! | [`api_rust`] | Développeurs Rust, intégrateurs | Feature `parallel`, [`detect`](crate::detect), [`detect_batch`](crate::detect_batch), [`MarkerBank`](crate::MarkerBank), [`Ellipse`](crate::Ellipse), homographie, FFI |
//! | [`parametres`] | Utilisateurs avancés, calibration | Les 33 champs de [`Params`](crate::Params), validation, heuristiques historiques, profils prêts à l'emploi |
//! | [`algorithme`] | Chercheurs, contributeurs | Pipeline S1–S7, équations, conventions géométriques, déterminisme Rayon, maîtrise RAM 24 MP |
//! | [`architecture`] | Architectes, mainteneurs | Couches logicielles, validation oracle C++, benchmarks mesurés, synthèse ADR-0001 à ADR-0036 |

pub mod utilisateur {
    //! Guide utilisateur, bonnes pratiques photogrammétriques et manuel CLI (`cctag`).
    //!
    //! # 1. Comprendre les marqueurs CCTag
    //!
    //! Un marqueur CCTag est une cible circulaire formée de **`N` couronnes concentriques**
    //! noires et blanches délimitées par **`2N` ellipses** (en vue perspective) :
    //!
    //! - **3 couronnes (`n_crowns = 3`)** : `6` ellipses concentriques, **32 identifiants (`0..=31`)**.
    //!   Recommandé pour la photogrammétrie courante et les cibles petites à moyennes.
    //! - **4 couronnes (`n_crowns = 4`)** : `8` ellipses concentriques, **128 identifiants (`0..=127`)**.
    //!   Adapté aux grands sites nécessitant plus de 32 cibles, avec davantage de pixels par cible.
    //!
    //! Conformément à l'implementation C++ d'origine (`CCTag::id()`, binaire `./detection`,
    //! fichiers imprimables `markersToPrint/0000.pdf..0031.pdf`), [`DetectedMarker::id`](crate::DetectedMarker::id)
    //! et la CLI renvoient des identifiants **0-based**.
    //! Seule la méthode bas-niveau [`MarkerBank::identify`](crate::MarkerBank::identify)
    //! conserve la convention **1-based** de `CCTagMarkersBank::identify()`.
    //!
    //! # 2. Bonnes pratiques de prise de vue terrain
    //!
    //! - **Taille apparente minimale** : le périmètre externe doit dépasser `50 px`
    //!   (environ `16 px` de diamètre). En pratique, viser **`40` à `250 px` de diamètre**.
    //!   Pour des marqueurs très grands proches de la caméra (`> 250 px` de rayon), passer `--layers 5` ou `6`.
    //! - **Perspective** : le détecteur accepte un rapport d'axes `a / b ≤ 8.0` (~82°), mais pour
    //!   la précision métrique en *bundle adjustment*, privilégier des angles ≤ 60° (`a / b ≤ 2.0`).
    //! - **Zone blanche de garde** : laisser une marge blanche dégagée ≥ 20–30 % du rayon externe
    //!   autour de la couronne externe noire (nécessaire pour le noyau Canny `9×9` et les coupes S7).
    //! - **Bords d'image** : éviter les cibles coupées par le cadre (erreur centre typique `0,3–0,4 px`
    //!   au lieu de `< 0,05 px` sur cible entière).
    //!
    //! # 3. Référence complète de la CLI (`cctag`)
    //!
    //! Compiler le binaire optimisé :
    //!
    //! ```text
    //! cargo build --release -p cctag-cli
    //! ```
    //!
    //! Formats d'image supportés (extensions insensibles à la casse) : `.png`, `.jpg`, `.jpeg`,
    //! `.bmp`, `.tif`, `.tiff`.
    //!
    //! | Option | Alias | Défaut | Description |
    //! | :--- | :--- | :---: | :--- |
    //! | `-i, --input <CHEMIN>...` | — | *(requis)* | Fichier(s) et/ou dossier(s). Un fichier unique déclenche le mode simple ; un dossier ou plusieurs entrées déclenchent le mode **batch** trié. |
    //! | `-n, --n-crowns <N>` | — | `3` | `3` ou `4` couronnes. |
    //! | `--bank <FICHIER>` | — | *(intégrée)* | Banque texte personnalisée (1 ligne par marqueur, `2N - 1` ratios). |
    //! | `-j, --jobs <N>` | `--threads` | *(auto)* | Threads CPU : `0` = auto (tous cœurs), `1` = séquentiel, `N ≥ 2` = `N` threads. |
    //! | `--max-concurrent-images <K>` | `--concurrent-images` | `2` | En batch, nombre maximal d'images décodées et traitées simultanément (`≥ 1`). |
    //! | `--layers <N>` | — | `4` | Niveaux de pyramide multi-résolution construits et traités. |
    //! | `--recursive` | — | `false` | Parcourt récursivement les sous-dossiers. |
    //! | `--json` | — | `false` | Sortie JSON sur `stdout`. |
    //! | `--csv` | — | `false` | Sortie CSV (`image,id,status,x,y,a_outer,b_outer,angle_rad,quality,pyramid_level`). |
    //! | `--overlay <CHEMIN>` | — | *(aucun)* | Image couleur annotée (ellipses, croix, ID) ou dossier `<stem>_overlay.png` en batch. |
    //! | `--all` | — | `false` | Inclut les candidats non fiables (`Unidentified`, `NoSelectedCuts`, `Rejected`). |
    //! | `--stats` | — | `false` | Affiche le nombre d'images, le total de cibles fiables et le temps mur sur `stderr`. |
    //!
    //! # 4. Recettes prêtes à l'emploi
    //!
    //! **Image unique avec contrôle visuel :**
    //! ```text
    //! ./target/release/cctag -i photo.jpg --overlay controle.png --stats
    //! ```
    //!
    //! **Chantier complet 24 MP (CSV ou JSON, sobre en RAM) :**
    //! ```text
    //! ./target/release/cctag -i ./photos_24mp -j 0 --max-concurrent-images 2 --stats --csv > cibles.csv
    //! ```
    //!
    //! **Générer les 32 mires SVG prêtes à imprimer (rayon 50 mm) :**
    //! ```text
    //! ./target/release/cctag generate --n-crowns 3 --ids all --format svg --radius-mm 50 --out ./cibles
    //! ```
    //!
    //! **Diagnostic d'un marqueur difficile :**
    //! ```text
    //! ./target/release/cctag -i photo.jpg --all --layers 5 --overlay debug.png --json
    //! ```
    //!
    //! # 5. Formats de sortie JSON
    //!
    //! - **Mode fichier unique** : tableau JSON `[DetectedMarker, ...]` (voir [`DetectedMarker`](crate::DetectedMarker)).
    //! - **Mode batch** : tableau JSON trié par chemin d'entrée contenant pour chaque image :
    //!   `{ "path": "...", "markers": [...], "elapsed_ms": 2086.4 }` ou `{ "path": "...", "error": "..." }`
    //!   si le fichier n'a pas pu être décodé.
    //!
    //! # 6. Dimensionnement CPU / RAM
    //!
    //! | Résolution | RAM / image | Machine 8 Go RAM | Machine 16 Go RAM |
    //! | :--- | :---: | :--- | :--- |
    //! | 1080p (2 MP) | ~100 MiB | `-j 0 --max-concurrent-images 4` | `-j 0 --max-concurrent-images 8` |
    //! | 12 MP | ~380 MiB | `-j 0 --max-concurrent-images 2` | `-j 0 --max-concurrent-images 4` |
    //! | 24 MP (`6016×4000`) | **~760 MiB** | `-j 0 --max-concurrent-images 1` | **`-j 0 --max-concurrent-images 2`** *(défaut, pic mesuré ~2,45 GiB)* |
    //! | 48–60 MP | ~1,6 GiB | `-j 4 --max-concurrent-images 1` | `-j 0 --max-concurrent-images 1` |
    //!
    //! Même avec `--max-concurrent-images 1`, **tous les cœurs CPU** restent exploités en parallèle à l'intérieur
    //! de chaque photo (`S1`, `S2`, `S3` et `S7`).
}

pub mod api_rust {
    //! Guide d'intégration Rust pour les développeurs utilisant `cctag-core`.
    //!
    //! # 1. Cargo et features (`parallel`, `overlay`)
    //!
    //! ```toml
    //! [dependencies]
    //! cctag-core = { path = "crates/cctag-core" }
    //! image = "0.25"
    //! ```
    //!
    //! - `parallel` *(activée par défaut)* : parallélisme Rayon (désactivable via `default-features = false`).
    //! - `overlay` *(optionnelle)* : rendu couleur pur Rust (`cctag_core::overlay`) sans dépendance externe.
    //!
    //! # 2. Points d'entrée principaux et presets [`Params`](crate::Params)
    //!
    //! - Entrées flexibles : [`detect`](crate::detect), [`detect_with_bank`](crate::detect_with_bank),
    //!   [`detect_file`](crate::detect_file), [`detect_image`](crate::detect_image),
    //!   [`detect_raw_gray`](crate::detect_raw_gray), [`detect_raw_rgb`](crate::detect_raw_rgb),
    //!   [`detect_raw_bgr`](crate::detect_raw_bgr), [`detect_raw_rgba`](crate::detect_raw_rgba),
    //!   [`detect_raw_bgra`](crate::detect_raw_bgra), [`color_buffer_to_gray`](crate::color_buffer_to_gray).
    //! - Multi-images (batch) : [`detect_batch`](crate::detect_batch) et [`detect_batch_with_bank`](crate::detect_batch_with_bank).
    //! - Générateur : [`render_marker_gray`](crate::render_marker_gray),
    //!   [`render_marker_gray_with_cross`](crate::render_marker_gray_with_cross),
    //!   [`render_marker_svg`](crate::render_marker_svg) et
    //!   [`render_marker_svg_with_cross`](crate::render_marker_svg_with_cross).
    //! - Presets fluides : `Params::three_crowns().with_threads(Some(4))`, `Params::for_large_markers(3)`,
    //!   `Params::for_low_contrast(3)`, `Params::low_memory(4)`, `Params::localize_only(3)`.
    //!
    //! Les deux fonctions batch conservent strictement l'ordre du slice d'entrée `&[&GrayImage]`,
    //! bornent le nombre d'images traitées en parallèle à [`Params::max_concurrent_images`](crate::Params::max_concurrent_images),
    //! et partagent le pool configuré par [`Params::num_threads`](crate::Params::num_threads) sans jamais
    //! créer de pools Rayon imbriqués.
    //!
    //! # 3. Détection simple et exploitation des marqueurs
    //!
    //! ```rust,no_run
    //! use cctag_core::{detect, DetectionStatus, Params};
    //!
    //! fn run(path: &str) -> cctag_core::Result<()> {
    //!     let img = image::open(path)
    //!         .map_err(|e| cctag_core::CctagError::InvalidImage(e.to_string()))?
    //!         .to_luma8();
    //!     let params = Params::default();
    //!
    //!     for marker in detect(&img, &params)? {
    //!         if marker.status == DetectionStatus::Reliable {
    //!             let outer = marker.ellipses.last().unwrap();
    //!             println!(
    //!                 "id={} centre=({:.2}, {:.2}) grand_axe={:.2} q={:.3}",
    //!                 marker.id.unwrap(),
    //!                 marker.center.x,
    //!                 marker.center.y,
    //!                 outer.a,
    //!                 marker.quality
    //!             );
    //!         }
    //!     }
    //!     Ok(())
    //! }
    //! ```
    //!
    //! # 4. Exploitation des ellipses et de l'homographie
    //!
    //! - [`DetectedMarker::ellipses`](crate::DetectedMarker::ellipses) contient les `2N` ellipses
    //!   **de la plus interne à la plus externe** (`ellipses.last()` = ellipse externe).
    //! - Chaque [`Ellipse`](crate::Ellipse) garantit `a >= b > 0.0` et `angle ∈ (-π/2, π/2]`.
    //! - [`DetectedMarker::homography`](crate::DetectedMarker::homography) est une matrice `3×3`
    //!   *row-major* transformant les **coordonnées image `(u, v, 1)` vers le plan du marqueur `(X, Y, W)`**
    //!   (où le cercle externe a pour équation `X² + Y² = 1` centré en `(0, 0)`).
    //!
    //! ```rust
    //! use cctag_core::{DetectedMarker, Point2};
    //!
    //! fn image_to_plane(m: &DetectedMarker, p: Point2) -> Option<Point2> {
    //!     let h = &m.homography;
    //!     let x = h[0] * p.x + h[1] * p.y + h[2];
    //!     let y = h[3] * p.x + h[4] * p.y + h[5];
    //!     let w = h[6] * p.x + h[7] * p.y + h[8];
    //!     (w.abs() > f32::EPSILON).then(|| Point2::new(x / w, y / w))
    //! }
    //! ```
    //!
    //! # 5. Configuration JSON via `serde` et traitement par lots
    //!
    //! [`Params`](crate::Params) implémente `Serialize` et `Deserialize` avec `#[serde(default)]` :
    //! un JSON partiel n'a besoin de préciser que les champs modifiés.
    //!
    //! Pour traiter un lot en bornant la RAM :
    //!
    //! ```rust,no_run
    //! use cctag_core::{detect_batch_with_bank, MarkerBank, Params};
    //! use image::GrayImage;
    //!
    //! fn scan_batch(frames: &[GrayImage]) -> cctag_core::Result<()> {
    //!     let refs: Vec<&GrayImage> = frames.iter().collect();
    //!     let bank = MarkerBank::new(3)?;
    //!     let params = Params {
    //!         num_threads: Some(8),
    //!         max_concurrent_images: 2,
    //!         ..Params::default()
    //!     };
    //!     let results = detect_batch_with_bank(&refs, &params, &bank)?;
    //!     for (idx, res) in results.into_iter().enumerate() {
    //!         println!("image #{idx}: {} candidats", res?.len());
    //!     }
    //!     Ok(())
    //! }
    //! ```
    //!
    //! # 6. Accès bas niveau et FFI
    //!
    //! Les sous-modules [`imaging`](crate::imaging), [`detection`](crate::detection),
    //! [`identify`](crate::identify) et [`geom`](crate::geom) restent accessibles pour
    //! l'instrumentation étape par étape (voir `examples/dump_stages.rs`).
    //! L'API publique racine étant dépourvue de génériques, de traits et de lifetimes,
    //! elle est directement prête pour une exposition C (`extern "C"`), Python (`PyO3`) ou R (`extendr`).
}

pub mod parametres {
    //! Référence complète des 33 paramètres de [`Params`](crate::Params) et profils d'ajustement.
    //!
    //! # 1. Pyramide & cible (S1)
    //!
    //! - `n_crowns: usize = 3` — Nombre de couronnes (`3` ou `4`).
    //! - `number_of_multires_layers: usize = 4` — Niveaux construits dans la pyramide.
    //! - `number_of_processed_multires_layers: usize = 4` — Niveaux analysés (`<= number_of_multires_layers`).
    //!
    //! # 2. Détection de contours (S2)
    //!
    //! - `canny_thr_low: f32 = 0.01` — Seuil bas normalisé Canny (multiplié par `256` en interne).
    //! - `canny_thr_high: f32 = 0.04` — Seuil haut normalisé (`canny_thr_low < canny_thr_high`).
    //! - `max_edges: u32 = 20_000` — Champ conservé pour compatibilité C++ (aucune troncature appliquée en Rust).
    //!
    //! # 3. Vote sur lignes de champ (S3)
    //!
    //! - `dist_search: usize = 30` — Longueur maximale (en px au niveau courant) d'un saut de gradient.
    //! - `thr_gradient_mag_in_vote: i32 = 2500` — Seuil quadratique `dx² + dy²` pour ré-actualiser la pente locale.
    //! - `angle_voting: f32 = 0.0` — Seuil sur `-g_a · g_b` entre deux contours successifs.
    //! - `ratio_voting: f32 = 4.0` — Facteur maximal entre épaisseurs de couronnes consécutives.
    //! - `min_votes_to_select_candidate: usize = 3` — Votes min pour devenir *seed*.
    //! - `maximum_nb_seeds: usize = 500` — Plancher du plafond `max(height / 2, maximum_nb_seeds)`.
    //! - `average_vote_min: f32 = 0.0` — Compatibilité structurelle C++.
    //!
    //! # 4. Flow components, LMeDs et `Pcg32` (S4–S5)
    //!
    //! - `window_size_on_inner_elliptic_segment: usize = 20` — Fenêtre de test de convexité du liage.
    //! - `maximum_nb_candidates_loop_two: usize = 40` — Candidats retenus après la boucle 1.
    //! - `min_points_segment_candidate: usize = 10` — Taille minimale de l'ensemble `children`.
    //! - `thresh_robust_estimation_of_outer_ellipse: f32 = 30.0` — Seuil *inliers* LMeDs (`dist < thresh * Sm`).
    //! - `ellipse_growing_elliptic_hull_width: f32 = 2.3` — Demi-largeur du corridor de croissance.
    //! - `thr_median_distance_ellipse: f32 = 3.0` — Médiane maximale tolérée après fit de Fitzgibbon.
    //! - `search_for_another_segment: bool = true` — Fusion d'un arc complémentaire si `0.25 < q < 0.70`.
    //! - `seed: u64 = 271_828` — Graine déterministe du générateur local `Pcg32`.
    //!
    //! # 5. Identification (S7)
    //!
    //! - `do_identification: bool = true` — Passer à `false` pour obtenir uniquement la géométrie localisée.
    //! - `n_samples_outer_ellipse: usize = 150` — Points externes angulairement sous-échantillonnés.
    //! - `num_cuts_in_ident_step: usize = 22` — Nombre de coupes radiales retenues pour optimiser le centre.
    //! - `num_samples_outer_edge_points_refinement: usize = 20` — Échantillons pour l'affinement normal du bord.
    //! - `imaged_center_n_grid_sample: usize = 5` — Côté de la grille conditionnée (**impair**).
    //! - `imaged_center_neighbour_size: f32 = 0.20` — Demi-largeur relative de recherche initiale.
    //! - `min_ident_proba: f32 = 1e-6` — Seuil de probabilité Orazio pour `Reliable`.
    //! - `sample_cut_length: usize = 100`, `cuts_selection_trials: usize = 500`, `use_lm_dif: bool = true` — Compatibilité C++.
    //!
    //! # 6. Ressources & Parallélisme (extensions Rust)
    //!
    //! - `num_threads: Option<usize> = None` — `None` (auto), `Some(1)` (séquentiel), `Some(n)` (`n` threads).
    //! - `max_concurrent_images: usize = 2` — Images simultanées max dans [`detect_batch`](crate::detect_batch).
    //!
    //! # 7. Constantes heuristiques associées à `Params`
    //!
    //! Voir [`Params::REAL_SIZE_REJECTION`](crate::Params::REAL_SIZE_REJECTION),
    //! [`Params::ABSOLUTE_MIN_REAL_SIZE`](crate::Params::ABSOLUTE_MIN_REAL_SIZE) (`50.0`),
    //! [`Params::AXIS_RATIO_STRICT_MIN`](crate::Params::AXIS_RATIO_STRICT_MIN) (`0.125`),
    //! [`Params::AXIS_RATIO_STRICT_MAX`](crate::Params::AXIS_RATIO_STRICT_MAX) (`8.0`),
    //! [`Params::RETRO_HULL_WIDTH`](crate::Params::RETRO_HULL_WIDTH) (`3.6`),
    //! [`Params::RETRO_OUTLIER_THRESHOLD`](crate::Params::RETRO_OUTLIER_THRESHOLD) (`20.0`).
}

pub mod algorithme {
    //! Détail mathématique et algorithmique du pipeline **S1–S7**.
    //!
    //! # Vue d'ensemble des 7 étapes
    //!
    //! 1. **S1 — Pyramide (`INTER_LINEAR`)** : construit `L` niveaux (`scale = 2^level`) avec
    //!    interpolation bilinéaire OpenCV (`f(x) = (x + 0.5) * W_src / W_dst - 0.5`) et arrondi
    //!    `round_ties_even`.
    //! 2. **S2 — Canny 9×9 + thinning LUT** : corrélation 9×9 `KERNEL_DX` / `KERNEL_DY`,
    //!    norme `L2` arrondie, NMS `TG22`, hystérésis 8-connexe et 2 passes de thinning (`LUT_THIN_1/2`).
    //!    Les points sont stockés de manière contiguë dans [`imaging::EdgePointCollection`](crate::imaging::EdgePointCollection)
    //!    avec une grille compacte `u32` (`4 o/px`).
    //! 3. **S3 — Vote Bresenham (`vote`)** : descente de champ (`before` / `after`) sur `dist_search` pas,
    //!    vérification des sauts sur `2N - 1` frontières (angles et rapports de distances), puis
    //!    agrégation séquentielle ordonnée `0..n` en *seeds* triés par votes décroissants.
    //! 4. **S4 — Liage convexe, LMeDs (`Pcg32`) et Fitzgibbon** : liage local bidirectionnel
    //!    (`edge_linking`), sélection des votants `children`, élimination robuste d'outliers LMeDs
    //!    (médiane `median_ref`), croissance d'ellipse dans un corridor de `2.3 px`, puis ajustement
    //!    direct par matrice réduite de Fitzgibbon/Halir-Flusser `M = C1⁻¹ (S1 - S2 S3⁻¹ S2^T)`.
    //! 5. **S5 — Assemblage & validation** : fusion optionnelle de segments complémentaires
    //!    (`is_another_segment`), reconstruction stricte des `2N` anneaux (`add_candidate_flow_to_cctag`),
    //!    filtrage de taille réelle (`>= 50 px`), de rapport d'axes (`[0.125, 8.0]`) et du hull `3.6`.
    //! 6. **S6 — Rétro-projection niveau 0** : pour `level > 0`, sélection par balayage horizontal
    //!    dans `hull(rescaled_outer, scale)` sur la collection de niveau `0`, LMeDs (`threshold = 20`)
    //!    et ré-ajustement Fitzgibbon ; repli conservateur sur l'ellipse rescalée si S6 échoue.
    //! 7. **S7 — Rectification conique & Orazio** : sous-échantillonnage angulaire de `OuterPoint`
    //!    portant les vrais gradients Canny, affinement sous-pixel des bords externes à l'échelle
    //!    `3√2 · scale`, optimisation multi-échelle du centre imagé minimisant la variance inter-coupes,
    //!    puis classification Orazio asymétrique (`log-sum-exp`) et déduplication 2 passes `isEqual`.
    //!
    //! # Amélioration par rapport au C++ d'origine (origine pixel `L=0`)
    //!
    //! Dans `alicevision/CCTag`, `CCTag.hpp:89` ajoute `+0.5f` au centre de l'ellipse externe
    //! (`// todo@Lilian: + 0.5f`) mais S6 (`Multiresolution.cpp:374`) l'écrase pour `L > 0`.
    //! `cctag-core` ne conserve ce `+0.5` que pour initialiser la recherche S6 des niveaux `L > 0`,
    //! et garde l'origine exacte OpenCV au niveau `0` (`ADR-0035`), supprimant le saut de
    //! `~0,3–0,5 px` entre niveaux et divisant l'erreur centre par `4×` à `12×` sur vérité terrain.
    //!
    //! # Garanties de déterminisme sous Rayon
    //!
    //! - L'accumulation flottante de `filter_9x9` préserve strictement l'ordre `(ky, kx)`.
    //! - Le vote S3 réduit les résultats parallèles dans l'ordre exact des indices `0..n`.
    //! - Les étapes S4–S6 consomment un seul PRNG `Pcg32` local en ordre séquentiel déterministe.
    //! - S7 (`identify_prepared`) travaille en lecture seule sur des structures figées.
}

pub mod architecture {
    //! Architecture logicielle, validation oracle et benchmarks mesurés.
    //!
    //! # 1. Architecture en couches
    //!
    //! ```text
    //! API publique (lib.rs)     detect, detect_with_bank, detect_batch, detect_batch_with_bank
    //!   ├── identify/           S7 : coupes radiales, grille conditionnée, Orazio log-sum-exp
    //!   ├── detect/             S3–S6 : vote, flow/Fitzgibbon/LMeDs/Pcg32, assemble, reproject, pipeline
    //!   ├── image/              S1–S2 : pyramide INTER_LINEAR, Canny 9x9, EdgePointCollection
    //!   └── geom/, bank, params Fondations mathématiques, tables de ratios, Params, parallel
    //! ```
    //!
    //! Chaque couche ne dépend que des couches inférieures. Aucun état global mutable n'existe.
    //!
    //! # 2. Validation face à `alicevision/CCTag`
    //!
    //! - **S1–S3** : parité `1.0000` (pyramide, gradients Canny `dx`/`dy`, contours, `before`/`after`/`votes`/`seeds`)
    //!   sur les fixtures officielles `01.png`, `02.png` et les photos DSLR `6016×4000`.
    //! - **Corpus réel 46 photos (`avant` + `apres`, 24 MP, 269 cibles)** :
    //!   `268/269` marqueurs appariés (`prec = 1.0000`, `rec = 0.9963`), écart médian **`0,034 px`**
    //!   à niveau égal (`0,078 px` global).
    //! - **Vérité terrain synthétique (`8×8` supersampled)** : erreur centre de `0,021 px` (ellipse inclinée),
    //!   `0,054 px` (cercle centré) et `0,131 px` (cercle décentré).
    //!
    //! # 3. Performances et RAM mesurées (24 MP `6016×4000`, CPU 12 threads)
    //!
    //! - Photo unique `DSC_0368.JPG` (décodage JPEG inclus) :
    //!   - `-j 1` : `7063,7 ms` | pic RSS `759,0 MiB`
    //!   - `-j 4` : `2725,4 ms` (`2,59×`) | pic RSS `737,3 MiB`
    //!   - `-j 0` (auto) : **`2095,3 ms` (`3,37×`)** | pic RSS **`759,5 MiB`**
    //! - Lot de 20 photos (`-j 0 --max-concurrent-images 2`) : **`29,02 s`** (`~1,45 s/image`, `~5×`),
    //!   pic RSS **`2505,5 MiB`**.
    //!
    //! # 4. Décisions d'architecture principales (ADR)
    //!
    //! Voir `docs/adr/README.md` (ADR-0001 à ADR-0036) : API plate prête pour FFI (0001),
    //! pur Rust sans OpenCV (0002), calcul `f32` (0003), déterminisme (0005), Canny 9×9 (0014),
    //! normalisation conique complète (0030), Fitzgibbon & `Pcg32` (0031), convention 0-based (0033),
    //! origine pixel cohérente `L=0` (0035), parallélisme Rayon & maîtrise RAM (0036).
}
