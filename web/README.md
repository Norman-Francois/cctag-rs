# CCTag Rust Web Demo

Zero-framework interactive web application powered by [`cctag-wasm`](../crates/cctag-wasm).
All detection and SVG generation run entirely in the browser — images and webcam
frames never leave your device.

## Build & Run Locally

1. Install the WebAssembly target and `wasm-pack` (once):

   ```bash
   rustup target add wasm32-unknown-unknown
   cargo install wasm-pack
   ```

2. Build the WASM package into `web/pkg/`:

   ```bash
   wasm-pack build crates/cctag-wasm --target web --out-dir ../../web/pkg
   ```

3. Serve `web/` over HTTP (ES modules and WASM cannot load from `file://`):

   ```bash
   python3 -m http.server -d web 8000
   ```

4. Open <http://localhost:8000> in your browser (or try the hosted demo directly at <https://norman-francois.github.io/cctag-rs/demo/>).

## Features

- Light / dark theme toggle (respects `prefers-color-scheme`).
- Drag-and-drop image upload and file picker.
- Built-in printable SVG sample generator & instant detection.
- Live webcam detection (`getUserMedia` + `requestAnimationFrame`) with FPS readout.
- 3-crown / 4-crown selector and reliable-only filter.
- Annotated canvas overlay, marker table, and **Download JSON / CSV** exports.
