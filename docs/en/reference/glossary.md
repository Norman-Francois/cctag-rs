# Glossary

Quick, plain-language definitions of computer-vision, photogrammetry, CCTag, Python, and Rust terms used across this documentation.

---

## Marker & Geometry Terms

**0-based vs. 1-based IDs**
:   The CLI, Python package, `cctag_core::detect`, and printable target filenames (`cctag3_0000`–`cctag3_0031`) all use **0-based** IDs (`0..=31` for 3 crowns, `0..=127` for 4 crowns), matching `alicevision/CCTag`'s `./detection` binary. Only the low-level matcher `MarkerBank::identify()` preserves **1-based** indices (`1..=32` / `1..=128`) for upstream compatibility.

**Aspect ratio (`a / b`)**
:   Ratio of the outer ellipse's semi-major axis (`a`) to its semi-minor axis (`b`). A circle viewed head-on has `a / b = 1.0`. `cctag-rs` accepts up to `a / b <= 8.0` (~82° tilt); for best metric accuracy in photogrammetry, prefer `a / b <= 2.0` (≤ 60° tilt).

**Conic matrix (`C`)**
:   Symmetric `3 × 3` matrix representing an ellipse in homogeneous coordinates via `xᵀ C x = 0`. Returned by `Ellipse::conic()` in Rust and `ellipse.conic()` in Python.

**Crown (ring)**
:   One concentric black-and-white ring pair in a CCTag target. A **3-crown** marker has 6 circular boundary curves (`2N`) and encodes 32 unique IDs; a **4-crown** marker has 8 boundary curves and encodes 128 unique IDs.

**Fiducial marker**
:   A physical visual target placed in a scene so software can detect and uniquely identify its center with sub-pixel precision across multiple photographs or video frames.

**Homography (`H`)**
:   A `3 × 3` projective matrix mapping image pixels `(u, v)` into the **normalized marker plane** `(X, Y)` where the outer ellipse maps to the unit circle centered at `(0, 0)`. Note that `alicevision/CCTag` stores the inverse (`plane → image`).

**Pixel-center convention `(0, 0)`**
:   OpenCV coordinate convention where `(0.0, 0.0)` is the **center** of the top-left pixel, `x` increases rightward, and `y` increases downward. `cctag-rs` uses this convention uniformly across all pyramid layers (see [ADR-0035](https://github.com/Norman-Francois/cctag-rs/blob/master/docs/adr/0035-origine-pixel-coherente-l0.md)).

**Quiet zone (white guard margin)**
:   A clear white border around the outermost black ring of a CCTag target. Keep it **≥ 20–30% of the outer radius** so the `9 × 9` Canny kernel and S7 radial cuts see a clean black-to-white transition.

**Radius-ratio signature**
:   The ordered vector of `2N - 1` strictly decreasing ratios `r_outer / r_i` (inside to outside) that uniquely identifies a marker independent of scale and rotation.

---

## Pipeline & Status Terms

**Canny `9 × 9` (S2)**
:   Edge-detection stage using `alicevision/CCTag`'s exact `9 × 9` derivative kernels, L2 gradient magnitude, non-maximum suppression, 8-connected hysteresis, and 2-pass thinning.

**Fitzgibbon / Halir–Flusser fitting (S4–S6)**
:   Direct algebraic ellipse fitting method guaranteed to return an ellipse (rather than a hyperbola or parabola) without iterative divergence.

**LMeDs (Least Median of Squares)**
:   Deterministic outlier-rejection step used in S4 and S6 to discard spurious edge pixels before refitting an ellipse. Powered by a local seeded `Pcg32` PRNG for bit-for-bit reproducibility.

**Orazio matcher (S7)**
:   Asymmetric probabilistic log-sum-exp classifier that matches rectified radial intensity cuts against the marker bank to assign a marker ID and probability score.

**Pyramid level (`pyramid_level`, `scale`)**
:   Index of the multi-resolution image layer where a marker was initially found (`0` = full resolution, `scale = 2^pyramid_level`). Adding layers lets the detector spot larger close-up markers.

**`Reliable` vs. `Unidentified` vs. `NoSelectedCuts` vs. `Rejected`**
:   - **`Reliable`**: geometrically valid *and* unambiguously identified — the only status kept by default in the CLI and recommended in production.
    - **`Unidentified`**: outer ellipse localized, but radial cut signatures did not match the bank with probability `> min_ident_proba`.
    - **`NoSelectedCuts`**: insufficient clean radial cuts around the outer ring (often missing quiet zone, glare, or occlusion).
    - **`Rejected`**: candidate failed geometric checks (extreme perspective `a / b > 8.0` or perimeter `< 50 px`).

**Quality score**
:   Higher is better. In normal identification mode (`do_identification = true`), equals `1.0 / residual` (clamped with `residual >= 1e-6`). In localization-only mode, equals `scale * sum(normGradient)`.

---

## Ecosystem & Technical Terms

**`abi3` (`abi3-py39`)**
:   Python's Stable ABI. A single compiled `cctag._cctag` wheel works across Python `3.9`, `3.10`, `3.11`, `3.12`, `3.13`, and newer minor versions without rebuilding per Python release.

**GIL (Global Interpreter Lock)**
:   CPython's mutex protecting Python objects. `cctag-rs` releases the GIL (`py.detach`) during detection, batching, overlay rendering, and raster target generation so Rayon uses all CPU cores natively.

**MSRV (Minimum Supported Rust Version)**
:   Oldest Rust compiler guaranteed to build the workspace (`1.85`), checked continuously in CI.

**Oracle**
:   The reference C++ `alicevision/CCTag` implementation used strictly during development and validation tests to measure parity (`scripts/compare.py`, `scripts/compare_stages.py`). It is never a runtime or build dependency.

**PEP 561 / `.pyi` stubs**
:   Python packaging standard signaling that a library ships static type annotations (`py.typed` + `_cctag.pyi`) usable by `mypy --strict`, `pyright`, Pylance, and `mkdocstrings`.

**RSS (Resident Set Size)**
:   Physical RAM actually occupied by a process. On 24 MP images (`6016 × 4000`), `cctag-rs` keeps peak RSS near `~760 MiB` (`max_concurrent_images = 1`) or `~2.45 GiB` (`max_concurrent_images = 2`).
