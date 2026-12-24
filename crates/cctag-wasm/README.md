# cctag-wasm

> Full reference: [`docs/en/reference/wasm-api.md`](../../docs/en/reference/wasm-api.md) (JSON schema, JS example, performance tips, limits).

Pure-Rust WebAssembly bindings (`wasm-bindgen`) for [`cctag-core`](../cctag-core).
Built with `default-features = false, features = ["serde", "overlay"]` so it has
**zero `rayon` dependency** and runs cleanly in any modern browser.

## Prerequisites

```bash
rustup target add wasm32-unknown-unknown
cargo install wasm-pack
```

## Build

To build the ES module package consumed by the interactive web demo in [`web/`](../../web):

```bash
wasm-pack build crates/cctag-wasm --target web --out-dir ../../web/pkg
```

Add `--release` for optimized builds.

## Exported API

| Function | Signature | Description |
| --- | --- | --- |
| `version` | `() => string` | Returns the crate version string. |
| `detect_rgba` | `(data: Uint8Array, width: number, height: number, n_crowns: number, reliable_only: boolean) => string` | Detects markers in an RGBA32 buffer and returns JSON markers. |
| `draw_overlay_rgba` | `(data: Uint8Array, width: number, height: number, n_crowns: number, reliable_only: boolean) => string` | Draws the detection overlay directly into `data` (setting alpha to `255`) and returns JSON markers. |
| `generate_marker_svg` | `(id: number, n_crowns: number, outer_radius_mm: number, margin_mm: number, add_cross: boolean) => string` | Generates a printable SVG target for marker `id`. |

All functions that can fail return a JS exception string on invalid dimensions,
buffer lengths, crown counts, or marker IDs.

## Quick example

```js
import init, { detect_rgba } from "./pkg/cctag_wasm.js";
await init();
const frame = ctx.getImageData(0, 0, w, h);               // RGBA
const markers = JSON.parse(detect_rgba(frame.data, w, h, 3, true));
```

## Notes

- Detection is **single-threaded** (no `rayon`); run it in a Web Worker and downscale large frames.
- Only default parameters are exposed; results are a JSON string (`id` is `null` when unidentified).
- Errors are thrown as JS strings.
- Tests: `cargo test --manifest-path crates/cctag-wasm/Cargo.toml` (host target).
