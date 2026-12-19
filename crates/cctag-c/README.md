# cctag-c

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
