# Getting Started

This guide covers installing `cctag-rs` for the **CLI**, **Python**, or **Rust**, verifying your installation, and choosing the right marker family (**3 crowns** vs **4 crowns**) for your project.

---

## 1. Choose Your Interface

| Interface | Best For | Requirements |
| :--- | :--- | :--- |
| **CLI (`cctag`)** | One-off checks, photogrammetry batches, printable SVG/PNG/PDF targets, shell scripts | Prebuilt binary *or* Rust `1.90+` |
| **Python (`cctag-rs`)** | OpenCV/NumPy pipelines, Jupyter notebooks, Pandas/Polars analysis | Python `3.9+` (import name: `cctag`) |
| **Rust (`cctag-core`)** | High-performance apps, embedded pipelines, zero-unsafe core integration | Rust `1.90+` (`MSRV`) |
| **C (`cctag-c`) / WASM (`cctag-wasm`)** | Existing C/C++ hosts or in-browser detection demos | See [C / C++ API Reference](../reference/c-api.md) / [WASM API Reference](../reference/wasm-api.md) |

---

## 2. Installing the CLI (`cctag`)

### Option A: Prebuilt Binary + Checksum Verification

Download the archive for your platform from [GitHub Releases](https://github.com/Norman-Francois/cctag-rs/releases):

- Linux `x86_64` (`gnu` and static `musl`)
- Linux `aarch64` (`gnu`)
- macOS `arm64` (Apple Silicon) and `x86_64` (Intel)
- Windows `x86_64`

Every release includes `SHA256SUMS.txt` so you can verify integrity before running the binary:

=== "Linux / macOS"

    ```bash
    # Compare the downloaded archive against SHA256SUMS.txt
    sha256sum -c SHA256SUMS.txt --ignore-missing
    # On macOS if sha256sum is unavailable:
    shasum -a 256 -c SHA256SUMS.txt --ignore-missing
    ```

=== "Windows (PowerShell)"

    ```powershell
    Get-FileHash .\cctag-*.zip -Algorithm SHA256
    Get-Content .\SHA256SUMS.txt
    ```

Extract the archive and place `cctag` (or `cctag.exe`) on your `PATH`.

### Option B: Install with `cargo-binstall`

If you have [`cargo-binstall`](https://github.com/cargo-bins/cargo-binstall) installed, fetch the prebuilt release binary directly:

```bash
cargo binstall cctag-cli
cctag --version
```

### Option C: Build from Source (`cargo install`)

Requires Rust **1.90 or newer**:

```bash
git clone https://github.com/Norman-Francois/cctag-rs.git
cd cctag-rs
cargo install --path crates/cctag-cli
cctag --version
```

---

## 3. Installing the Python Package (`cctag-rs`)

!!! note "Package name, import name & `v0.1.0` status"
    The PyPI distribution is **`cctag-rs`**, while the Python module you import is **`cctag`**.
    `v0.1.0` is currently in pre-release while PyPI publishing is being finalized — if `pip install cctag-rs` is not yet available in your environment, build from source with `maturin` below.

```bash
# Core package (NumPy >= 1.22 required)
pip install cctag-rs

# Optional extras
pip install "cctag-rs[pandas]"         # DataFrame export via to_pandas()
pip install "cctag-rs[polars]"         # DataFrame export via to_polars()
pip install "cctag-rs[pillow]"         # PIL.Image convenience support
pip install "cctag-rs[pandas,polars,pillow]"
```

!!! tip "Building from source with `maturin`"
    If you are working from a source checkout (or before a release wheel reaches PyPI for your platform), build locally inside a virtual environment:

    ```bash
    python3 -m venv .venv
    source .venv/bin/activate
    pip install maturin numpy
    maturin develop -m crates/cctag-py/Cargo.toml --release
    ```

Verify the install:

```python
import cctag
print(cctag.__version__)
```

---

## 4. Adding the Rust Crate (`cctag-core`)

Add `cctag-core` to your `Cargo.toml` (MSRV **1.90**):

```toml
[dependencies]
cctag-core = "0.1"
image = "0.25"
```

### Feature Flags

| Feature | Default | Description |
| :--- | :---: | :--- |
| `parallel` | **Yes** | Intra-image and batch CPU parallelism via `rayon`. |
| `serde` | **Yes** | `Serialize` / `Deserialize` derives on `Params`, `DetectedMarker`, and geometry types. |
| `image-io` | **Yes** | PNG, JPEG, TIFF, and BMP codecs plus `detect_file` / `Detector::detect_file`. |
| `pdf` | **Yes** | Pure-Rust multi-page vector PDF 1.4 marker sheet generator via `pdf-writer`. |
| `overlay` | No | Pure-Rust visual overlay helpers (`cctag_core::overlay`). |
| `internals` | No | Exposes low-level pipeline modules (`imaging`, `detection`, `identify`) for inspection/tools. |

For a minimal single-threaded core (for example, embedded or WebAssembly builds):

```toml
[dependencies]
cctag-core = { version = "0.1", default-features = false }
```

To enable visual overlays without image codecs:

```toml
[dependencies]
cctag-core = { version = "0.1", default-features = false, features = ["overlay"] }
```

---

## 5. Choosing 3 Crowns vs 4 Crowns

A CCTag marker consists of **`N` concentric alternating black-and-white crowns** (`2N` elliptical boundaries) surrounding a white inner disk. Its identity is encoded by the **radii ratios** between the rings — not a binary checkerboard.

| Family | CLI / Param | Boundary Ellipses (`2N`) | Valid IDs (`0`-based) | When to Use It |
| :--- | :---: | :---: | :---: | :--- |
| **3 crowns** | `-n 3` *(default)* | 6 | **`0..=31`** (32 unique targets) | **Default choice.** Best robustness to distance, defocus, motion blur, and smaller pixel diameters (`40–200 px` recommended). |
| **4 crowns** | `-n 4` | 8 | **`0..=127`** (128 unique targets) | Large surveys needing more than 32 unique targets. Allow **~30–40% more pixels in diameter** so inner rings stay crisp after Canny smoothing. |

!!! tip "0-based ID convention"
    The CLI, Python API, `cctag_core::detect`, and printable filenames (`cctag3_0000.svg`–`cctag3_0031.svg`) all use **0-based IDs** (`0..=31` or `0..=127`), matching `alicevision/CCTag`'s `./detection` binary. Only the low-level ratio matcher `MarkerBank::identify()` returns 1-based indices for upstream compatibility.

---

## 6. First Detection & Printable Target

Let's generate a calibration target and verify detection end-to-end:

=== "CLI"

    ```bash
    # Generate a single PNG target (ID 0, 3 crowns)
    cctag generate -n 3 --ids 0 --format png --size-px 512 --out ./targets

    # Detect and draw a visual overlay
    cctag detect -i ./targets/cctag3_0000.png --overlay ./targets/overlay.png --stats
    ```

=== "Python"

    ```python
    import cctag

    img = cctag.generate(0, crowns=3, size=512, margin_ratio=0.15)
    result = cctag.detect(img, crowns=3, reliable_only=True)
    print(result)  # DetectionResult(total=1, reliable=1)
    ```

=== "Rust"

    ```rust
    use cctag_core::{render_marker_gray, Detector, Params};

    fn main() -> cctag_core::Result<()> {
        let img = render_marker_gray(0, 3, 512, 0.15)?;
        let detector = Detector::new(Params::three_crowns())?;
        let markers = detector.detect(&img)?;
        assert!(markers.iter().any(|m| m.is_reliable() && m.id == Some(0)));
        Ok(())
    }
    ```

Ready to dive deeper? Continue to the **[CLI Guide](../guides/cli.md)**, **[Python & OpenCV Tutorial](python-opencv.md)**, **[Python Guide](../guides/python.md)**, **[Rust Quickstart](rust-quickstart.md)**, or **[Rust Guide](../guides/rust.md)** — or try the **[Live WASM Demo](https://norman-francois.github.io/cctag-rs/demo/)** with zero installation.
