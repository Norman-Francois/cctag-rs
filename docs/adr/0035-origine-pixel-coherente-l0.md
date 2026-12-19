# ADR-0035 — Origine pixel cohérente au niveau 0 (suppression du `+0.5` à `L=0`)

- **Statut** : Accepté (audité et complété le 2026-12-19)
- **Date** : 2026-12-18

## Contexte

Dans `alicevision/CCTag` (`CCTag.hpp:89`), lors de l'instanciation d'un marqueur candidat :

```cpp
_outerEllipse.setCenter( Point2d<Eigen::Vector3f>(_outerEllipse.center().x()+0.5f, _outerEllipse.center().y()+0.5f ) ); // todo@Lilian: + 0.5f
cctag::numerical::geometry::scale(_outerEllipse, _rescaledOuterEllipse, scale);
```

Ce `+0.5f` (`todo@Lilian: + 0.5f`) provient d'un mélange entre la convention *pixel corner* (où le centre du pixel `i` est `i + 0.5` et le changement d'échelle pyramide vaut $x_0 = s \cdot x_L$) et la convention OpenCV *integer pixel center* (centre du pixel `i` en `i`), pourtant utilisée partout ailleurs dans `alicevision/CCTag` (`getPixelBilinear` dans `Identification.hpp:195-220`, `cvRecodedCanny` dans `Level.cpp:70`, `ellipseFitting` en S6).

Il en résulte une asymétrie géométrique entre niveaux de pyramide :

1. **Niveaux `L > 0`** : `rescaledOuterEllipse` avec `+0.5 * scale` ne sert qu'à initialiser la fenêtre de recherche de la rétro-projection S6 (`Multiresolution.cpp:336`, `selectEdgePointInEllipticHull`), puis `ellipseFitting` (`Multiresolution.cpp:374`) **remplace** `_rescaledOuterEllipse` à partir des points Canny entiers du niveau 0 (`0..W-1`), **sans** `+0.5`.
2. **Niveau `L = 0` (`scale = 1.0`)** : S6 ne s'exécute pas (`Multiresolution.cpp:397-400`) ; le décalage $\vec{\delta} = (+0{,}5,\,+0{,}5)$ reste donc appliqué de manière permanente sur l'ellipse externe utilisée pour l'optimisation de centre et l'identification S7, tandis que `outerEllipsePoints`, `_centerImg`, `canny` (`filter_9x9`) et `getPixelBilinear` opèrent tous en coordonnées OpenCV centrées sur l'entier.

### Analyse mathématique de la propagation du biais à `L = 0`

En S7 (`Identification.cpp`), le décalage $\vec{\delta} = (+0{,}5,\,+0{,}5)$ (norme $\frac{\sqrt{2}}{2} \approx 0{,}707\text{ px}$) ne se reporte pas intégralement sur le centre final, mais induit un biais analytique exact :

1. `outerEdgeRefinement` (`Identification.cpp:578-652`) ré-affine chaque extrémité `cut.stop()` sur le maximum réel du gradient dans l'image `src` (fenêtre de longueur $3\sqrt{2} \approx 4{,}24\text{ px}$), ce qui **annule** le décalage `+0.5` sur les extrémités des coupes.
2. En revanche, `computeHomographyFromEllipseAndImagedCenter` (`Identification.cpp:735-794`) contraint toujours le cercle unité à se projeter sur `outerEllipse` décalée de $\vec{\delta}$.
3. Dans `extractSignalUsingHomography` (`Identification.cpp:225-265`), la rétro-projection d'un point du vrai bord de rayon $R$ dans le plan du marqueur vaut au premier ordre $\|\mathbf{u}_{\text{stop}}(\theta)\| \approx 1 - (\vec{\delta}\cdot\hat{\mathbf{n}})/R$. L'échantillonnage radial au paramètre $s \in [s_0, 1]$ produit alors un écart radial :
   $$r(s, \theta) - R s = \Big[(1 - s^2)\,\mathbf{c} - s(1 - s)\,\vec{\delta}\Big] \cdot \hat{\mathbf{n}}$$
4. La minimisation quadratique de la variance inter-coupes (`costFunctionGlob`) sur les transitions internes de rayons normalisés $s_m = 1/\text{ratio}_m$ converge donc vers un minimum biaisé **indépendant du rayon $R$** :
   $$\mathbf{c}^* = \alpha\,\vec{\delta}, \qquad \alpha = \frac{\sum_{m=1}^{2N-1} s_m(1-s_m)(1-s_m^2)}{\sum_{m=1}^{2N-1} (1-s_m^2)^2}$$

Évaluation exacte sur les banques officielles (`bank_tables.rs`) pour $\vec{\delta} = (+0{,}5,\,+0{,}5)$ :
- **3 couronnes (`32` IDs)** : $\alpha \in [0{,}288;\, 0{,}374]$ (médiane `0,337`) $\implies \|\mathbf{c}^*\| \in [0{,}203;\, 0{,}265]\text{ px}$ (médiane **`0,238 px`**, soit `(+0,168, +0,168) px`).
- **4 couronnes (`128` IDs)** : $\alpha \in [0{,}259;\, 0{,}359]$ (médiane `0,312`) $\implies \|\mathbf{c}^*\| \in [0{,}183;\, 0{,}254]\text{ px}$ (médiane **`0,221 px`**, soit `(+0,156, +0,156) px`).

### Vérification empirique

Conséquence observée sur les données réelles (`46` photos DSLR `6016×4000`, `268` marqueurs appariés) :
- Quand Rust et l'oracle C++ retiennent le **même niveau** (`200/268` cas), l'écart médian de centre est de **`0.0341 px`**.
- Quand l'un retient `L=0` et l'autre `L>0`, un écart systématique de l'ordre de `~0.2–0.3 px` apparaît du côté `L=0` — y compris à l'intérieur du code C++ lui-même entre niveaux `L=0` et `L=1` sur une même cible.

Mesures contrôlées sur les 3 mires de référence sur-échantillonnées `8×8` (`crates/cctag-core/tests/synthetic.rs`, 3 couronnes) :

| Mire (vérité terrain) | C++ / Avant (`L=0`) | Après Rust (`L=0`) | Multi-niveaux (`layers=2`) Rust |
|-----------------------|--------------------:|-------------------:|--------------------------------:|
| Cercle `id=0` en `(128.0, 128.0)` | `0.2163 px` (C++ `0.2022 px`) | **`0.0537 px`** | `0.1470 px` (`L=1`) |
| Cercle `id=5` en `(128.3, 127.7)` | `0.2051 px` | **`0.1307 px`** | **`0.1307 px`** (`L=0`) |
| Ellipse `id=20` (`tilt=0.65, θ=0.4`) en `(128.3, 127.7)` | `0.2672 px` | **`0.0214 px`** | **`0.0214 px`** (`L=0`) |

De plus, `outer_ellipse.center` mesuré à `L=0` et à `L=1` concorde désormais à **`0.001 px`** près (`127.835` vs `127.836` sur `id=0`).

Validation statistique étendue sur **`240` cas synthétiques** (5 IDs `0, 5, 12, 20, 31` × 4 phases sous-pixel × 4 géométries cercles/ellipses inclinées × 3 niveaux de flou PSF) comparant `shift = 0.5` (C++) vs `shift = 0.0` (ADR-0035) à `L=0` :

| Régime (80 cas chacun) | Erreur moy. (`0.5` → `0.0`) | Biais moy. `(dx, dy)` C++ | Biais moy. `(dx, dy)` ADR-35 | Décalage induit $\|\mathbf{c}_{0.5}-\mathbf{c}_0\|$ | Gain (moy. / méd. cas par cas) | ADR-35 meilleur |
|---|---:|---:|---:|---:|---:|---:|
| Net `8×8` (`σ=0`) | `0.2198` → **`0.0571 px`** | `(+0.122, +0.176)` | `(-0.020, +0.012)` | **`0.2204 px`** | `3.85×` / `4.90×` | **80/80 (100 %)** |
| PSF réaliste (`σ=0.8`) | `0.2179` → **`0.0526 px`** | `(+0.121, +0.176)` | `(-0.027, +0.010)` | **`0.2247 px`** | `4.14×` / `5.26×` | **80/80 (100 %)** |
| Flou fort (`σ=1.5`) | `0.2236` → **`0.0647 px`** | `(+0.131, +0.176)` | `(-0.040, +0.011)` | **`0.2405 px`** | `3.46×` / `3.20×` | **76/80 (95 %)** |

Le léger biais résiduel en `x` (`-0,02` à `-0,04 px`) provient du biais intrinsèque de `outer_ellipse` issu des inégalités asymétriques `>` / `>=` du NMS OpenCV et du thinning (`~ -0,18 px` en `x`, multiplié par $\alpha \approx 0{,}34$). Il est strictement identique à `L=0` et à `L>0` (puisque S6 ré-ajuste sur les mêmes contours Canny de `L=0`).

## Décision

Dans `crates/cctag-core/src/detect/assemble.rs` (`finalize_level_markers_with_rng`) :

- **Supprimer le décalage `+0.5`** lorsque `pyramid_level == 0` (`shift = 0.0`).
- **Conserver `+0.5`** lorsque `pyramid_level > 0` (`shift = 0.5`), où il sert de recentrage avant mise à l'échelle pour la recherche S6 sur le niveau 0 (après quoi S6 ré-ajuste l'ellipse sur les points Canny du niveau 0 sans décalage).
  - *Note géométrique* : l'inverse exacte de `cv::resize(INTER_LINEAR)` sur $L$ niveaux est $x_0 = s(x_L + 0{,}5) - 0{,}5$ (qui redonne automatiquement `shift = 0` à $L=0$). Le `+0,5 px` résiduel de `s * (x_L + 0.5)` à $L > 0$ est absorbé par le hull S6 (`delta = scale >= 2`) dès lors que S6 réussit, mais resterait présent dans le cas rare d'un repli sans S6.

## Conséquences

- **Positif** :
  - Précision géométrique du centre nettement améliorée à `L=0` : erreur moyenne divisée par **`~3,5×` à `4,1×`** (médiane cas par cas **`3,2×` à `5,3×`**, jusqu'à `>12×` sur cas favorables) et **biais systématique réduit d'un facteur `~5,5×` à `9×`** (de `~0,22 px` à `< 0,04 px`).
  - Cohérence stricte du repère pixel entre `L=0` et `L>0` (suppression du saut systématique `~0,22–0,26 px` entre niveaux pour la photogrammétrie).
- **Négatif / Écart assumé** :
  - Écart délibéré de `~0,15–0,38 px` (`~0,22 px` en moyenne) par rapport à `alicevision/CCTag` C++ sur les marqueurs retenus au niveau `L=0` (les golden tests `01.png` et `02.png` restent néanmoins sous `0,38 px` face à l'oracle). En cas d'ajustement de faisceaux mixte mêlant détections `L=0` C++ et `cctag-rs`, tenir compte de ce décalage relatif.
  - Les étapes S1–S5 restent à 100 % identiques excepté la translation `rescaled` de `L=0` dans S5.
