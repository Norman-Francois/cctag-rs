# WebAssembly API Reference (`cctag-wasm`)

`cctag-wasm` runs the full pure-Rust CCTag pipeline **in the browser** through `wasm-bindgen`. Images never leave the user's device. It also powers the interactive demo in [`web/`](https://github.com/Norman-Francois/cctag-rs/tree/master/web).

## 1. Build

```bash
rustup target add wasm32-unknown-unknown
cargo install wasm-pack

# ES module output used by the demo
wasm-pack build crates/cctag-wasm --release --target web --out-dir ../../web/pkg
```

Other targets: `--target bundler` (webpack/Vite), `--target nodejs`.
The crate is **not** part of the root workspace. It is compiled with `default-features = false, features = ["serde", "overlay"]` and `[profile.release] lto = true, codegen-units = 1` ([ADR-0042](https://github.com/Norman-Francois/cctag-rs/blob/master/docs/adr/0042-profil-release-lto.md)) for minimal `.wasm` size, so there is **no `rayon`: detection is single-threaded** (see §6).

## 2. Run the demo

```bash
python3 -m http.server -d web 8000   # ES modules/WASM cannot load from file://
```

Open <http://localhost:8000>. The hosted version is deployed by `pages.yml` at [https://norman-francois.github.io/cctag-rs/demo/](https://norman-francois.github.io/cctag-rs/demo/).

## 3. API

Generated TypeScript declarations for the ES module are emitted locally by `wasm-pack build` at `web/pkg/cctag_wasm.d.ts` (`web/pkg/` is gitignored and not committed to the repository).

| Function | Signature | Description |
| :--- | :--- | :--- |
| `version` | `() => string` | Crate version. |
| `detect_rgba` | `(data: Uint8Array, width, height, n_crowns, reliable_only) => string` | Detects markers, returns a **JSON string**. |
| `draw_overlay_rgba` | `(data: Uint8Array, width, height, n_crowns, reliable_only) => string` | Same, and draws the overlay **in place** in `data` (alpha forced to `255`). |
| `generate_marker_svg` | `(id, n_crowns, outer_radius_mm, margin_mm, add_cross) => string` | Printable SVG target. |

Rules:

- `data.length` must be exactly `width * height * 4` (RGBA from `ImageData.data`). The alpha channel is ignored by detection.
- `n_crowns` is `3` (IDs `0..=31`) or `4` (IDs `0..=127`).
- `reliable_only = true` keeps only `Reliable` markers (recommended).
- Errors are thrown as a JS **string** (`try/catch`), e.g. bad dimensions, buffer length, crown count or ID.

### JSON output

An array of markers (serialized `DetectedMarker`):

```json
[
  {
    "id": 5,
    "center": { "x": 128.02, "y": 127.97 },
    "ellipses": [ { "center": {"x": 128.0, "y": 128.0}, "a": 20.1, "b": 20.0, "angle": 0.0 } ],
    "homography": [1, 0, 0, 0, 1, 0, 0, 0, 1],
    "pyramid_level": 0,
    "scale": 1.0,
    "quality": 3.24,
    "status": "Reliable"
  }
]
```

`ellipses` are ordered innermost to outermost; `id` is `null` when unidentified; `status` is `Reliable | Unidentified | NoSelectedCuts | Rejected`.

## 4. Usage example

```html
<canvas id="c"></canvas>
<script type="module">
  import init, { detect_rgba, draw_overlay_rgba } from "./pkg/cctag_wasm.js";
  await init();                                   // loads the .wasm

  const img = await createImageBitmap(await (await fetch("photo.jpg")).blob());
  const canvas = document.getElementById("c");
  canvas.width = img.width; canvas.height = img.height;
  const ctx = canvas.getContext("2d", { willReadFrequently: true });
  ctx.drawImage(img, 0, 0);

  const frame = ctx.getImageData(0, 0, img.width, img.height);
  try {
    // Draw the overlay in place, get the markers back
    const markers = JSON.parse(draw_overlay_rgba(frame.data, frame.width, frame.height, 3, true));
    ctx.putImageData(frame, 0, 0);
    console.log(markers.map(m => `#${m.id} @ ${m.center.x.toFixed(2)},${m.center.y.toFixed(2)}`));
  } catch (e) {
    console.error("cctag:", e);                   // string error
  }
</script>
```

!!! tip "Pass `frame.data` directly"
    `ImageData.data` is a `Uint8ClampedArray`; `wasm-bindgen` accepts it for `&[u8]` / `&mut [u8]` arguments. Use `new Uint8Array(frame.data.buffer)` if your toolchain complains.

## 5. Generating a target

```js
import init, { generate_marker_svg } from "./pkg/cctag_wasm.js";
await init();
const svg = generate_marker_svg(0, 3, 25.0, 6.0, true);   // id 0, 3 crowns, R=25 mm, margin 6 mm, cross
document.body.insertAdjacentHTML("beforeend", svg);
```

## 6. Performance and limitations

- **Single thread**: no `rayon`/`SharedArrayBuffer`. Expect noticeably slower detection than native; downscale large camera frames (e.g. ≤ 1280 px wide) for live webcam use, and run detection in a **Web Worker** to keep the UI responsive.
- **Memory**: the pipeline allocates ~1 GB for a 24 MP image on native; stay far below that in the browser (32-bit WASM caps at 4 GB).
- **Default parameters only** (`Params::new(n_crowns)`); no tuning from JS.
- **No file decoding**: decode with the browser (`createImageBitmap`, `<canvas>`) and pass RGBA pixels.
- **Results as JSON string**: no generated TypeScript types for the result; parse with `JSON.parse` and type it yourself.
- **Not published to npm** yet: consume the `pkg/` produced by `wasm-pack`.
