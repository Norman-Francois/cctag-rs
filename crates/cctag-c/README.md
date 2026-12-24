# cctag-c

> Full reference: [`docs/en/reference/c-api.md`](../../docs/en/reference/c-api.md) (API, error codes, ownership, OpenCV/C++ usage).

C ABI bindings (`cdylib`, `staticlib`, and `rlib`) for [`cctag-core`](../cctag-core)
with zero extra external crate dependencies (`default-features = false` on `cctag-core`;
optional `parallel` feature enabled by default).

## Build

```bash
cargo build --manifest-path crates/cctag-c/Cargo.toml --release
# Single-threaded build without rayon:
cargo build --manifest-path crates/cctag-c/Cargo.toml --release --no-default-features
```

This produces:

- `crates/cctag-c/target/release/libcctag.so` (or `.dylib` / `cctag.dll`)
- `crates/cctag-c/target/release/libcctag.a` (or `cctag.lib`)
- C/C++ header: [`include/cctag.h`](include/cctag.h)

## Compile and run the C example

```bash
cc -std=c99 -Wall -Wextra -Icrates/cctag-c/include \
  crates/cctag-c/examples/basic.c \
  crates/cctag-c/target/release/libcctag.a \
  -lpthread -ldl -lm -o basic_example
./basic_example
```

## API overview

| Function | Purpose |
| --- | --- |
| `cctag_version()` | Static version string (do not free). |
| `cctag_params_default(n_crowns)` | Default `CctagParams` (`num_threads = 0` means auto). |
| `cctag_params_preset(preset, n_crowns)` | Preset `CctagParams` using `CCTAG_PRESET_DEFAULT`, `CCTAG_PRESET_LARGE_MARKERS`, `CCTAG_PRESET_LOW_CONTRAST`, or `CCTAG_PRESET_LOCALIZE_ONLY` (`int32_t`; unknown values fall back safely to `DEFAULT`). |
| `cctag_detector_new(&params, &det)` | Create a reusable opaque `CctagDetector` with validated params and preloaded bank. |
| `cctag_detector_detect_gray(det, data, w, h, stride, &res)` | Detect on strided 8-bit grayscale using `det`. |
| `cctag_detector_detect_rgb(det, data, w, h, stride, &res)` | Detect on strided RGB24 (`stride` in bytes, `>= w * 3`) using `det`. |
| `cctag_detector_detect_bgr(det, data, w, h, stride, &res)` | Detect on strided BGR24 (OpenCV `cv::Mat::step[0]`) using `det`. |
| `cctag_detector_free(det)` | Release `CctagDetector` (`NULL`-safe). |
| `cctag_detect_gray(data, w, h, stride, n_crowns, &res)` | One-shot 8-bit grayscale with row stride in bytes. |
| `cctag_detect_rgb(data, w, h, n_crowns, &res)` | One-shot packed RGB24. |
| `cctag_detect_bgr(data, w, h, n_crowns, &res)` | One-shot packed BGR24 (OpenCV). |
| `cctag_detect_rgb_strided(data, w, h, stride, n_crowns, &res)` | One-shot strided RGB24 (`stride` in bytes, `>= w * 3`). |
| `cctag_detect_bgr_strided(data, w, h, stride, n_crowns, &res)` | One-shot strided BGR24 (`stride` in bytes, `>= w * 3`). |
| `cctag_result_free(&res)` | Releases markers and error message. |

`n_crowns` is `3` or `4`. IDs are 0-based. All candidates are returned: filter on `status == CCTAG_STATUS_RELIABLE`.
Check `marker->has_outer_ellipse` before reading `marker->outer_ellipse`.
No overlay or generator through the C API.

## Examples

- [`examples/basic.c`](examples/basic.c): API smoke test on a blank image.
- [`examples/detect_pgm.c`](examples/detect_pgm.c): detect markers in a binary PGM (`detect_pgm image.pgm [n_crowns]`).

## Regenerating the header

`include/cctag.h` is maintained in sync with `src/lib.rs` and can be regenerated with `cbindgen`:

```bash
cbindgen --config crates/cctag-c/cbindgen.toml --crate cctag-c --output crates/cctag-c/include/cctag.h crates/cctag-c
```

To verify that the checked-in header matches the current Rust FFI definitions (matching the CI check):

```bash
cbindgen --config crates/cctag-c/cbindgen.toml --crate cctag-c --output /tmp/cctag_generated.h crates/cctag-c
diff -u crates/cctag-c/include/cctag.h /tmp/cctag_generated.h
```

## Safety and ownership

- Every `extern "C"` entry point validates pointer arguments and catches Rust panics via `std::panic::catch_unwind`.
- `cctag_version()` returns a static string that must **not** be freed.
- Always call `cctag_result_free(&result)` after any `cctag_detect_*` or `cctag_detector_detect_*` call — even on error, in case `error_message` was allocated.
- **Reusing a `CctagResult` without calling `cctag_result_free(&result)` first will leak** its previously allocated `markers` / `error_message` buffers.
- `cctag_result_free(NULL)`, `cctag_detector_free(NULL)`, and repeated calls on the same `CctagResult` are safe no-ops.
