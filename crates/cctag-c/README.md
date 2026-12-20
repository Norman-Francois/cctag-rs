# cctag-c

> Full guide: [`docs/en/c-guide.md`](../../docs/en/c-guide.md) (API, error codes, ownership, OpenCV/C++ usage).

C ABI bindings (`cdylib`, `staticlib`, and `rlib`) for [`cctag-core`](../cctag-core)
with zero extra external crate dependencies.

## Build

```bash
cargo build --manifest-path crates/cctag-c/Cargo.toml --release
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
| `cctag_detect_gray(data, w, h, stride, n_crowns, &res)` | 8-bit grayscale with row stride in bytes. |
| `cctag_detect_rgb(data, w, h, n_crowns, &res)` | Packed RGB24. |
| `cctag_detect_bgr(data, w, h, n_crowns, &res)` | Packed BGR24 (OpenCV). |
| `cctag_result_free(&res)` | Releases markers and error message. |

`n_crowns` is `3` or `4`. IDs are 0-based. All candidates are returned: filter on `status == CCTAG_STATUS_RELIABLE`.
Only default `Params` are used; no tuning, overlay or generator through the C API.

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
- Always call `cctag_result_free(&result)` after `cctag_detect_gray`, `cctag_detect_rgb`, or `cctag_detect_bgr` — even on error, in case `error_message` was allocated.
- `cctag_result_free(NULL)` and repeated calls on the same `CctagResult` are safe no-ops.
