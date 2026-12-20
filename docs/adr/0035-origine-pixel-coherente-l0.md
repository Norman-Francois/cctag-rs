# ADR-0035 — Consistent pixel origin at level 0 (removing `+0.5` at `L=0`)

- **Status**: Accepted (audited and completed on 2026-12-19)
- **Date**: 2026-12-18

## Context

In `alicevision/CCTag` (`CCTag.hpp:89`), when instantiating a candidate marker:

```cpp
_outerEllipse.setCenter( Point2d<Eigen::Vector3f>(_outerEllipse.center().x()+0.5f, _outerEllipse.center().y()+0.5f ) ); // todo@Lilian: + 0.5f
cctag::numerical::geometry::scale(_outerEllipse, _rescaledOuterEllipse, scale);
```

This `+0.5f` (`todo@Lilian: + 0.5f`) comes from mixing the *pixel corner*
convention (where the center of pixel `i` is `i + 0.5` and pyramid scaling is
$x_0 = s \cdot x_L$) with the OpenCV *integer pixel center* convention (center
of pixel `i` at `i`), which is nevertheless used everywhere else in
`alicevision/CCTag` (`getPixelBilinear` in `Identification.hpp:195-220`,
`cvRecodedCanny` in `Level.cpp:70`, `ellipseFitting` in S6).

This creates a geometric asymmetry between pyramid levels:

1. **Levels `L > 0`**: `rescaledOuterEllipse` with `+0.5 * scale` is only used
   to initialize the search window for S6 back-projection
   (`Multiresolution.cpp:336`, `selectEdgePointInEllipticHull`), then
   `ellipseFitting` (`Multiresolution.cpp:374`) **replaces**
   `_rescaledOuterEllipse` using integer level-0 Canny points (`0..W-1`),
   **without** `+0.5`.
2. **Level `L = 0` (`scale = 1.0`)**: S6 does not run
   (`Multiresolution.cpp:397-400`); the offset $\vec{\delta} = (+0.5,\,+0.5)$
   therefore remains permanently applied to the outer ellipse used for center
   optimization and S7 identification, while `outerEllipsePoints`, `_centerImg`,
   `canny` (`filter_9x9`), and `getPixelBilinear` all operate in
   integer-centered OpenCV coordinates.

### Mathematical analysis of bias propagation at `L = 0`

In S7 (`Identification.cpp`), the offset $\vec{\delta} = (+0.5,\,+0.5)$ (norm
$\frac{\sqrt{2}}{2} \approx 0.707\text{ px}$) does not transfer entirely onto
the final center, but induces an exact analytical bias:

1. `outerEdgeRefinement` (`Identification.cpp:578-652`) refines each endpoint
   `cut.stop()` to the true gradient maximum in the `src` image (window length
   $3\sqrt{2} \approx 4.24\text{ px}$), which **cancels** the `+0.5` offset on
   the cut endpoints.
2. However, `computeHomographyFromEllipseAndImagedCenter`
   (`Identification.cpp:735-794`) still constrains the unit circle to project
   onto `outerEllipse` shifted by $\vec{\delta}$.
3. In `extractSignalUsingHomography` (`Identification.cpp:225-265`), the
   back-projection of a point on the true border of radius $R$ into the marker
   plane is to first order
   $\|\mathbf{u}_{\text{stop}}(\theta)\| \approx 1 - (\vec{\delta}\cdot\hat{\mathbf{n}})/R$.
   Radial sampling at parameter $s \in [s_0, 1]$ then produces a radial error:
   $$r(s, \theta) - R s = \Big[(1 - s^2)\,\mathbf{c} - s(1 - s)\,\vec{\delta}\Big] \cdot \hat{\mathbf{n}}$$
4. Quadratic minimization of inter-cut variance (`costFunctionGlob`) on the
   inner transitions of normalized radii $s_m = 1/\text{ratio}_m$ therefore
   converges to a biased minimum **independent of radius $R$**:
   $$\mathbf{c}^* = \alpha\,\vec{\delta}, \qquad \alpha = \frac{\sum_{m=1}^{2N-1} s_m(1-s_m)(1-s_m^2)}{\sum_{m=1}^{2N-1} (1-s_m^2)^2}$$

Exact evaluation on the official banks (`bank_tables.rs`) for
$\vec{\delta} = (+0.5,\,+0.5)$:
- **3 crowns (`32` IDs)**: $\alpha \in [0.288;\, 0.374]$ (median `0.337`) $\implies \|\mathbf{c}^*\| \in [0.203;\, 0.265]\text{ px}$ (median **`0.238 px`**, i.e., `(+0.168, +0.168) px`).
- **4 crowns (`128` IDs)**: $\alpha \in [0.259;\, 0.359]$ (median `0.312`) $\implies \|\mathbf{c}^*\| \in [0.183;\, 0.254]\text{ px}$ (median **`0.221 px`**, i.e., `(+0.156, +0.156) px`).

### Empirical verification

Observed consequence on real data (`46` DSLR photos `6016×4000`, `268` matched
markers):
- When Rust and the C++ oracle pick the **same level** (`200/268` cases), the
  median center error is **`0.0341 px`**.
- When one picks `L=0` and the other `L>0`, a systematic offset of around
  `~0.2–0.3 px` appears on the `L=0` side — including inside the C++ code
  itself between levels `L=0` and `L=1` on the same target.

Controlled measurements on the 3 `8×8` supersampled reference targets
(`crates/cctag-core/tests/synthetic.rs`, 3 crowns):

| Target (ground truth) | C++ / Before (`L=0`) | After Rust (`L=0`) | Multi-level (`layers=2`) Rust |
|-----------------------|--------------------:|-------------------:|--------------------------------:|
| Circle `id=0` at `(128.0, 128.0)` | `0.2163 px` (C++ `0.2022 px`) | **`0.0537 px`** | `0.1470 px` (`L=1`) |
| Circle `id=5` at `(128.3, 127.7)` | `0.2051 px` | **`0.1307 px`** | **`0.1307 px`** (`L=0`) |
| Ellipse `id=20` (`tilt=0.65, θ=0.4`) at `(128.3, 127.7)` | `0.2672 px` | **`0.0214 px`** | **`0.0214 px`** (`L=0`) |

Moreover, `outer_ellipse.center` measured at `L=0` and at `L=1` now agrees to
within **`0.001 px`** (`127.835` vs `127.836` on `id=0`).

Extended statistical validation over **`240` synthetic cases** (5 IDs
`0, 5, 12, 20, 31` × 4 sub-pixel phases × 4 circle/tilted-ellipse geometries ×
3 PSF blur levels) comparing `shift = 0.5` (C++) vs `shift = 0.0` (ADR-0035) at
`L=0`:

| Regime (80 cases each) | Mean error (`0.5` → `0.0`) | Mean bias `(dx, dy)` C++ | Mean bias `(dx, dy)` ADR-35 | Induced shift $\|\mathbf{c}_{0.5}-\mathbf{c}_0\|$ | Gain (mean / med. per case) | ADR-35 better |
|---|---:|---:|---:|---:|---:|---:|
| Sharp `8×8` (`σ=0`) | `0.2198` → **`0.0571 px`** | `(+0.122, +0.176)` | `(-0.020, +0.012)` | **`0.2204 px`** | `3.85×` / `4.90×` | **80/80 (100%)** |
| Realistic PSF (`σ=0.8`) | `0.2179` → **`0.0526 px`** | `(+0.121, +0.176)` | `(-0.027, +0.010)` | **`0.2247 px`** | `4.14×` / `5.26×` | **80/80 (100%)** |
| Strong blur (`σ=1.5`) | `0.2236` → **`0.0647 px`** | `(+0.131, +0.176)` | `(-0.040, +0.011)` | **`0.2405 px`** | `3.46×` / `3.20×` | **76/80 (95%)** |

The slight residual bias in `x` (`-0.02` to `-0.04 px`) comes from the
intrinsic bias of `outer_ellipse` caused by asymmetric `>` / `>=` inequalities
in OpenCV NMS and thinning (`~ -0.18 px` in `x`, multiplied by
$\alpha \approx 0.34$). It is strictly identical at `L=0` and `L>0` (since S6
refits on the same level-0 Canny contours).

## Decision

In `crates/cctag-core/src/detect/assemble.rs` (`finalize_level_markers_with_rng`):

- **Remove the `+0.5` offset** when `pyramid_level == 0` (`shift = 0.0`).
- **Keep `+0.5`** when `pyramid_level > 0` (`shift = 0.5`), where it acts as
  recentering before scaling for the S6 search at level 0 (after which S6 refits
  the ellipse on level-0 Canny points with no offset).
  - *Geometric note*: the exact inverse of `cv::resize(INTER_LINEAR)` over $L$
    levels is $x_0 = s(x_L + 0.5) - 0.5$ (which automatically yields
    `shift = 0` at $L=0$). The residual `+0.5 px` of `s * (x_L + 0.5)` at
    $L > 0$ is absorbed by the S6 hull (`delta = scale >= 2`) whenever S6
    succeeds, though it would remain in the rare fallback case without S6.

## Consequences

- **Positive**:
  - Significantly improved geometric center accuracy at `L=0`: mean error
    divided by **`~3.5×` to `4.1×`** (per-case median **`3.2×` to `5.3×`**, up
    to `>12×` on favorable cases) and **systematic bias reduced by `~5.5×` to
    `9×`** (from `~0.22 px` to `< 0.04 px`).
  - Strict consistency of the pixel frame between `L=0` and `L>0` (eliminates
    the systematic `~0.22–0.26 px` jump between levels for photogrammetry).
- **Negative / Deliberate deviation**:
  - Deliberate deviation of `~0.15–0.38 px` (`~0.22 px` on average) relative
    to `alicevision/CCTag` C++ on markers retained at level `L=0` (the golden
    tests `01.png` and `02.png` still remain under `0.38 px` against the
    oracle). When performing mixed bundle adjustment combining C++ and `cctag-rs`
    `L=0` detections, account for this relative offset.
  - Steps S1–S5 remain 100% identical except for the `rescaled` translation of
    `L=0` in S5.
