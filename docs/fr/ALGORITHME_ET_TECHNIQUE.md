> **Note** : Documentation française (dernière synchronisation : 2026-12-20). La référence maintenue en priorité est le site anglais (`docs/en/`).

# Algorithme & Architecture interne (`cctag-core`)

Ce document détaille les fondements mathématiques, les conventions géométriques, l'ingénierie du déterminisme multi-cœur et la gestion mémoire du pipeline **S1–S7** dans `cctag-core`.

---

## 1. Vue d'ensemble du pipeline S1–S7

```mermaid
flowchart LR
    IMG["Image grise (u8)"] --> S1["S1 · Pyramide INTER_LINEAR"]
    S1 -->|"L = L-1 .. 0"| S2["S2 · Canny 9×9 + Thinning LUT"]
    S2 --> S3["S3 · Vote Bresenham (2N-1 sauts)"]
    S3 --> S4["S4 · Liage convexe + LMeDs (Pcg32) + Fitzgibbon"]
    S4 --> S5["S5 · Assemblage + addCandidateFlowtoCCTag"]
    S5 -->|"drop EdgeMap & pyramide"| S6["S6 · Rétro-projection niveau 0 (hull + LMeDs)"]
    S6 -->|"drop level0"| S7["S7 · Coupes + Grille homographie + Orazio (parallèle)"]
    S7 --> DEDUP["Dédup 2 passes (isEqual sur grand axe)"]
    DEDUP --> OUT["Vec<DetectedMarker> (IDs 0-based)"]
```

---

## 2. Détail mathématique et implémentation par étape

### S1 — Pyramide bilinéaire (`crates/cctag-core/src/image/pyramid.rs`)

- Construit `L` niveaux (`levels[0]` = copie de l'image source, `scale = 2^level`).
- Réduction par facteur 2 fidèle à `cv::resize(..., cv::INTER_LINEAR)` (y compris pour dimensions impaires) :

$$s_x = \frac{W_{\text{src}}}{W_{\text{dst}}}, \qquad f_x(x) = (x + 0.5) s_x - 0.5$$

- Précalcul de la table `fx` sur les colonnes et parallélisation par lignes (`par_chunks_mut`), avec arrondi `round_ties_even()` pour l'identité exacte avec S1 C++.

### S2 — Canny 9×9, magnitude L2 et thinning (`crates/cctag-core/src/image/canny.rs`, `edges.rs`)

1. **Filtrage 9×9** : corrélation avec `KERNEL_DX` (et sa transposée `KERNEL_DY`) par bordure répliquée, saturation en `i16`. Les multiplications/additions non nulles suivent **strictement l'ordre `(ky in -4..=4, kx in -4..=4)`** afin de garantir `0 ULP` d'écart en `f32` entre séquentiel et parallèle.
2. **Magnitude et seuils** : norme $L_2$ arrondie `gx.hypot(gy).round_ties_even()` ; seuils normalisés multipliés par `256.0`.
3. **NMS & Hystérésis 8-connexe** : suppression non-maxima OpenCV (`TG22`) puis propagation BFS sur pile identique à `cvRecodedCanny`.
4. **Amincissement (*thinning*)** : deux passes parallèles par lignes via les tables `LUT_THIN_1` et `LUT_THIN_2` (`thinning.cpp`), suivies de la mise à zéro de la bordure `1 px` (`ADR-0039`).
5. **Indexation (`EdgePointCollection`)** : stockage contigu `Vec<EdgePoint>` + grille `Vec<u32>` (`u32::MAX` = case vide, `4 o/px`).

### S3 — Vote sur lignes de champ (`crates/cctag-core/src/detect/vote.rs`)

1. **Descente de champ Bresenham (`field_descent`)** : pour chaque point de contour, avance selon le gradient signé (`dir = -1` pour `before`, `dir = +1` pour `after`) jusqu'à `dist_search` pas. Après le 1ᵉʳ pas, vérifie les bornes, relit le gradient au nouveau pixel `(x, y)` et réactualise la direction si $dx_2^2 + dy_2^2 > \text{thr\_gradient\_mag\_in\_vote}$ (sans inversion nulle) ; ne vérifie `collection.at` qu'à partir du 2ᵉ pas (exactitude 100 % avec `Bresenham.cpp`, ADR-0039).
2. **Chaîne de sauts alternés (`2N - 1` segments)** : vérifie à chaque saut `-g_a · g_b >= 0` (si `angle_voting == 0.0`) ou `-g_a · g_b >= angle_voting * ||g_a|| * ||g_b||` (sinon) et le bornage des distances partielles (`ratio_voting`), puis émet un vote vers l'extrémité interne si la chaîne complète aboutit.
3. **Tri déterministe** : les *seeds* (`votes >= min_votes_to_select_candidate`) sont triés de manière stable par votes décroissants (`seeds.sort_by_key(|&a| Reverse(votes))`).

### S4 — Liage convexe, LMeDs, `Pcg32` et croissance d'ellipse (`crates/cctag-core/src/detect/flow.rs`, `fitting.rs`)

1. **Liage convexe (`edge_linking`)** : suivi bidirectionnel avec état `processed` local par seed (et `processed_in` différé), fenêtre glissante de convexité (`window_size_on_inner_elliptic_segment`), limité à `max(h/2, maximum_nb_seeds)` puis tronqué à `maximum_nb_candidates_loop_two` (`40`).
2. **LMeDs (`robust_outlier_removal_with_rng`)** :
   - PRNG local `Pcg32` (`setseq_xsh_rr_64_32`, graine par défaut `271_828`), sans aucun état global ([ADR-0031](adr/0031-fitzgibbon-et-pcg32.md)).
   - Tirages de 5 points via `rand_5_k`, résolution `5×5`, contrainte d'ellipse $a c - b^2 > 0$, rapport d'axes dans `[0.04, 25.0]`, médiane `median_ref` (`v[v.len() / 2]`). Sur conique dégénérée, `counter` n'est pas incrémenté (avec borne de sécurité `total_iters < 10_000`).
3. **Croissance d'ellipse (`ellipse_growing`)** & **Fitzgibbon/Halir-Flusser (`fit_ellipse_points`)** :
   - Ajustement direct par matrices centrées $S_1, S_2, S_3$, matrice réduite $M = C_1^{-1}(S_1 - S_2 S_3^{-1} S_2^T)$ et vecteur propre vérifiant $4 a_0 a_2 - a_1^2 > 0$.
   - Contrôle du périmètre rasterisé (`rasterize_perimeter`, algorithme de Bresenham elliptique) et qualité `q <= 1.1`.

### S5 — Assemblage et validation géométrique (`crates/cctag-core/src/detect/assemble.rs`, `flow.rs`)

- **Complément d'arc (`is_another_segment`)** : si `0.25 < quality < 0.70`, recherche le meilleur autre candidat dans `flow_length * 2.5` (rapport de longueur dans `(0.666, 1.5)`).
- **`add_candidate_flow_to_cctag` strict** : construit les `2N` anneaux concentriques sans repli permissif.
- **Filtres** : `PARAMS::rejects_for_insufficient_outer_points`, rapport `a / b ∈ [0.125, 8.0]`, appartenance au corridor `hull(outer_ellipse, 3.6)`.
- **Origine pixel cohérente (ADR-0035)** : `shift = 0.0` à `pyramid_level == 0`, `shift = 0.5` uniquement pour `pyramid_level > 0` afin de centrer la recherche S6.

### S6 — Rétro-projection pleine résolution (`crates/cctag-core/src/detect/reproject.rs`)

- Pour `pyramid_level > 0`, balayage horizontal sans doublon de la ligne `y_center` dans le corridor `hull(rescaled_outer, scale)` sur la collection de niveau `0` (`level0`), filtrage du gradient opposé au centre, LMeDs sans pondération (`threshold = 20.0`, `max_size = 60`) et ré-ajustement Fitzgibbon final.
- Si S6 échoue (`< 5` points ou échec de fit), conservation du marqueur avec son ellipse rescalée, son `center_img` et ses `OuterPoint` du niveau d'origine mis à l'échelle niveau 0 (`level_marker.scale`, ADR-0039).

### S7 — Rectification conique, optimisation et Orazio (`crates/cctag-core/src/identify/`)

1. **Coupes initiales et affinement (`cut.rs`)** : tri angulaire de jusqu'à `150` points externes (`OuterPoint` conservant le vrai gradient Canny `(dx, dy)`), projection canonique `point_on_ellipse`, puis affinement sous-pixel `outer_edge_refinement` via convolution par 3 noyaux gaussiens dérivés à l'échelle `3√2 · scale`.
2. **Homographie & optimisation grille (`optimize.rs`)** :
   - Mise en forme canonique de l'ellipse externe et reconstruction de l'homographie plan → image $H(c)$ depuis le centre imagé candidat $c$.
   - Recherche multi-échelle sur grille conditionnée $5×5$ minimisant la variance inter-coupes des signaux rectifiés (`params.sample_cut_length` échantillons/coupe, défaut `100`, réinitialisation de `cut.out_of_bounds` à chaque candidat) ; normalisation du résidu par l'amplitude du code-barres médian (`quality = 1 / residual`, rejet si `residual > 2.7`).
3. **Distance d'Orazio robuste (`orazio.rs`)** :
   - Estimation adaptative des niveaux noir/blanc $(\mu_b, \mu_w)$ et variance sur la queue du signal (`30..`).
   - Pénalité asymétrique $d(s, \text{digit})$ et vote majoritaire des coupes en domaine logarithmique (`log-sum-exp`, en ignorant toute coupe à `max_logp` non fini), classé `Reliable` si `score > min_ident_proba`.
4. **Ellipses concentriques** : rétro-projection des `2N - 1` cercles de la banque via $C_{\text{img}} = M^T C_{\text{plan}} M$ où $M = H^{-1}$, puis `Ellipse::from_conic` normalisée via `computeParameters` ([ADR-0030](adr/0030-conique-normalisee.md)).
5. **Déduplication 2 passes (`pipeline.rs::update_markers`)** : applique deux fois `isEqual` (test d'inclusion mutuelle dans un disque de rayon `outer.a * 0.5`), en conservant la plus haute `quality` (sur les `Reliable` en mode identification, et aussi sur les `Unidentified` lorsque `!do_identification`), puis tri déterministe par `(id, center.x, center.y)`.

---

## 3. Conventions géométriques et correspondance C++

| Aspect | `CCTag_Rust` | `alicevision/CCTag` | Note |
| :--- | :--- | :--- | :--- |
| **Invariants d'`Ellipse`** | `a >= b > 0`, `angle ∈ (-π/2, π/2]` | Souvent `b >= a` (axe majeur sur `y`) | `outer.a * 0.5` en Rust ≡ `outer.b() * 0.5` en C++ ([ADR-0007](adr/0007-representation-ellipse.md)). |
| **`DetectedMarker::homography`** | Image → Plan (row-major) | `_mHomography` stocke Plan → Image ; `H^-1` pour rétro-projeter | Formule : `p_plan = H * p_img` en homogène. |
| **`DetectedMarker::id`** | **0-based** (`0..31` / `0..127`) | `CCTag::id()` est 0-based (`MarkerBank::identify()` est 1-based) | Aligné ([ADR-0033](adr/0033-convention-id-zero-based.md)). |
| **Origine pixel à `L=0`** | Cohérente OpenCV (`+0.0` à `L=0`) | `+0.5` à `L=0` (`// todo@Lilian`) vs `+0.0` après S6 à `L>0` | Améliore la précision centre à `L=0` ([ADR-0035](adr/0035-origine-pixel-coherente-l0.md)). |

---

## 4. Déterminisme bit à bit et gestion mémoire 24 MP

Pour paralléliser via `rayon` sans jamais casser le déterminisme flottant ni saturer la RAM ([ADR-0036](adr/0036-parallelisme-cpu-rayon.md)) :

1. **Ordre des additions flottantes** : dans `filter_9x9` (S2), les threads opèrent sur des lignes disjointes, et chaque pixel accumule exactement les mêmes poids dans l'ordre `(ky, kx)`.
2. **Réduction ordonnée** : en S3 (`vote`), le calcul de `vote_for_point` est parallèle sur `0..n`, mais l'agrégation dans `voters`, `flow_length` et `seeds` s'exécute séquentiellement dans l'ordre croissant `id = 0..n`.
3. **Flux PRNG isolé** : `S4`, `S5` et `S6` consomment séquentiellement un unique `Pcg32` par image ; `S7` (`identify_prepared`) est ensuite purement en lecture seule et parallélisée sur les candidats préparés.
4. **Budget RAM maîtrisé en 24 MP (`6016×4000`)** :
   - Grille `EdgePointCollection::grid` compactée à `4 o/px` (`u32::MAX` sentinelle) : `-96 Mo` au niveau 0.
   - Zéro `EdgeMap::clone()` ni `collections[0].clone()` dans `pipeline.rs` (`-640 Mo`).
   - Libération explicite de `map`/`stack`, `edges`, `mag`, `dx_i`/`dy_i`, `EdgeMap` (après vote), `pyramid` et `level0` (avant S7).
   - Lot borné par `Params::max_concurrent_images` (défaut `2`) : pic RSS **`~760 MiB`** sur 1 photo 24 MP et **`~2,45 GiB`** en traitement parallèle par paquets (`~1,45 s/image` sur 12 cœurs).

---

## 5. Écarts assumés vs `alicevision/CCTag` et précision mesurée

1. **Suppression du `+0.5` à `L=0` ([ADR-0035](adr/0035-origine-pixel-coherente-l0.md))** : supprime le saut systématique entre `L=0` et `L>0`, réduisant l'erreur sur vérité terrain synthétique à **`0,021–0,131 px`**.
2. **Conditionnement du solveur `5×5` en LMeDs (`Vote.cpp:480`)** : sur des arcs bruités en haute résolution (`24 MP`), `nalgebra::Matrix5::lu()` et le solveur C++ peuvent diverger d'1 ULP et décaler la séquence `Pcg32` sur les candidats suivants. La parité reste complète sur les fixtures officielles (`11/11`) et la précision sur vérité terrain synthétique est de `0,021–0,131 px`.
