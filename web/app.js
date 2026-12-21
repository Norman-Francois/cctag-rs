const el = {
  fallback: document.getElementById("wasm-fallback"),
  fallbackReason: document.getElementById("wasm-fallback-reason"),
  version: document.getElementById("wasm-version"),
  themeToggle: document.getElementById("theme-toggle"),
  themeLabel: document.getElementById("theme-label"),
  crownsInputs: () => document.querySelectorAll('input[name="crowns"]'),
  reliableOnly: document.getElementById("reliable-only"),
  sampleId: document.getElementById("sample-id"),
  sampleCross: document.getElementById("sample-cross"),
  dropZone: document.getElementById("drop-zone"),
  fileInput: document.getElementById("file-input"),
  btnSample: document.getElementById("btn-sample"),
  btnWebcam: document.getElementById("btn-webcam"),
  btnDownloadSvg: document.getElementById("btn-download-svg"),
  btnExportJson: document.getElementById("btn-export-json"),
  btnExportCsv: document.getElementById("btn-export-csv"),
  statCount: document.getElementById("stat-count"),
  statMs: document.getElementById("stat-ms"),
  statFps: document.getElementById("stat-fps"),
  statGtErr: document.getElementById("stat-gt-err"),
  stressTilt: document.getElementById("stress-tilt"),
  stressRot: document.getElementById("stress-rot"),
  stressBlur: document.getElementById("stress-blur"),
  stressNoise: document.getElementById("stress-noise"),
  stressContrast: document.getElementById("stress-contrast"),
  stressOcclusion: document.getElementById("stress-occlusion"),
  valTilt: document.getElementById("val-tilt"),
  valRot: document.getElementById("val-rot"),
  valBlur: document.getElementById("val-blur"),
  valNoise: document.getElementById("val-noise"),
  valContrast: document.getElementById("val-contrast"),
  valOcclusion: document.getElementById("val-occlusion"),
  presetButtons: () => document.querySelectorAll(".preset-row .btn-chip"),
  statusMessage: document.getElementById("status-message"),
  imageDims: document.getElementById("image-dims"),
  btnExpand: document.getElementById("btn-expand"),
  canvasEmpty: document.getElementById("canvas-empty"),
  canvas: document.getElementById("output-canvas"),
  video: document.getElementById("webcam-video"),
  tbody: document.getElementById("markers-tbody"),
  viewerModal: document.getElementById("viewer-modal"),
  viewerStage: document.getElementById("viewer-modal-stage"),
  modalCanvas: document.getElementById("modal-canvas"),
  modalMeta: document.getElementById("modal-meta"),
  modalPixelated: document.getElementById("modal-pixelated"),
  btnZoomOut: document.getElementById("btn-zoom-out"),
  btnZoomIn: document.getElementById("btn-zoom-in"),
  btnZoomFit: document.getElementById("btn-zoom-fit"),
  btnZoomActual: document.getElementById("btn-zoom-actual"),
  btnModalClose: document.getElementById("btn-modal-close"),
  zoomLevel: document.getElementById("zoom-level"),
};

const ctx = el.canvas.getContext("2d", { willReadFrequently: true });
const modalCtx = el.modalCanvas.getContext("2d");
const offscreen = document.createElement("canvas");
const offCtx = offscreen.getContext("2d", { willReadFrequently: true });

const ZOOM_MIN = 0.1;
const ZOOM_MAX = 20.0;
const viewerState = {
  open: false,
  scale: 1,
  tx: 0,
  ty: 0,
  prevBodyOverflow: "",
  pointers: new Map(),
  lastPinchDist: null,
  lastPinchCenter: null,
};

let wasm = null;
let lastMarkers = [];
let lastSourceImage = null; // HTMLCanvasElement holding unannotated source image
let currentSampleMeta = null; // { id, crowns, cx, cy, outerRadius } when synthetic sample is active
let sampleImgCache = { key: null, srcGray: null, id: 0, crowns: 3 };
let stressRafId = null;
let webcamStream = null;

const SAMPLE_SIZE = 512;
const SAMPLE_OUTER_RADIUS = SAMPLE_SIZE * (30.0 / 78.0); // matches generate_marker_svg(..., 30.0, 9.0, ...)
const SAMPLE_CAM_DIST = 2.4;
const SAMPLE_CAM_FOCAL = 2.0; // F/D = 0.833 at tilt=0, ~1.90x perspective ratio at tilt=75 with zero clipping

const STRESS_PRESETS = {
  clean: { tilt: 0, rot: 0, blur: 0, noise: 0, contrast: 100, occlusion: 0 },
  blur: { tilt: 0, rot: 0, blur: 2.5, noise: 0, contrast: 100, occlusion: 0 },
  tilt: { tilt: 70, rot: 25, blur: 0, noise: 0, contrast: 100, occlusion: 0 },
  "low-contrast": { tilt: 20, rot: 0, blur: 0.6, noise: 18, contrast: 35, occlusion: 0 },
  occlusion: { tilt: 0, rot: 0, blur: 0, noise: 0, contrast: 100, occlusion: 30 },
};
let rafId = null;
let lastFrameTimestamp = 0;
let smoothedFps = 0;

function getCrowns() {
  const checked = document.querySelector('input[name="crowns"]:checked');
  return checked ? Number.parseInt(checked.value, 10) : 3;
}

function setStatus(text) {
  el.statusMessage.textContent = text;
}

function syncSampleIdBounds() {
  const max = getCrowns() === 4 ? 127 : 31;
  el.sampleId.max = String(max);
  const current = Number.parseInt(el.sampleId.value, 10);
  if (!Number.isFinite(current) || current < 0) {
    el.sampleId.value = "0";
  } else if (current > max) {
    el.sampleId.value = String(max);
  }
}

function initTheme() {
  const saved = localStorage.getItem("cctag-demo-theme");
  if (saved === "light" || saved === "dark") {
    document.documentElement.setAttribute("data-theme", saved);
  }
  updateThemeLabel();
  el.themeToggle.addEventListener("click", () => {
    const isDark =
      document.documentElement.getAttribute("data-theme") === "dark" ||
      (!document.documentElement.hasAttribute("data-theme") &&
        window.matchMedia("(prefers-color-scheme: dark)").matches);
    const next = isDark ? "light" : "dark";
    document.documentElement.setAttribute("data-theme", next);
    localStorage.setItem("cctag-demo-theme", next);
    updateThemeLabel();
  });
}

function updateThemeLabel() {
  const current = document.documentElement.getAttribute("data-theme");
  el.themeLabel.textContent = current === "dark" ? "Dark" : current === "light" ? "Light" : "Auto";
}

function showWasmFallback(error) {
  el.fallback.hidden = false;
  if (window.location.protocol === "file:") {
    el.fallbackReason.textContent =
      "WebAssembly modules cannot be loaded directly from file:// URLs. Build the package and serve web/ over HTTP:";
  } else if (error) {
    el.fallbackReason.textContent =
      `Could not load ./pkg/cctag_wasm.js (${error.message || error}). Build it locally with:`;
  }
  setStatus("WASM package unavailable — build ./pkg/cctag_wasm.js to enable detection.");
}

async function loadWasm() {
  try {
    const mod = await import("./pkg/cctag_wasm.js");
    await mod.default();
    wasm = mod;
    el.version.textContent = `v${wasm.version()}`;
    el.version.hidden = false;
    el.btnSample.disabled = false;
    el.btnWebcam.disabled = false;
    el.btnDownloadSvg.disabled = false;
    setStatus("Ready. Drop an image, start the webcam, or generate a sample target.");
  } catch (err) {
    showWasmFallback(err);
  }
}

function renderMarkersTable(markers) {
  el.tbody.textContent = "";
  if (!markers.length) {
    const tr = document.createElement("tr");
    tr.className = "empty-row";
    const td = document.createElement("td");
    td.colSpan = 6;
    td.textContent = "No markers detected.";
    tr.appendChild(td);
    el.tbody.appendChild(tr);
    return;
  }

  for (const m of markers) {
    const tr = document.createElement("tr");

    const idCell = document.createElement("td");
    idCell.className = "mono";
    idCell.textContent = m.id === null || m.id === undefined ? "?" : String(m.id);

    const xCell = document.createElement("td");
    xCell.className = "mono";
    xCell.textContent = m.center ? m.center.x.toFixed(2) : "—";

    const yCell = document.createElement("td");
    yCell.className = "mono";
    yCell.textContent = m.center ? m.center.y.toFixed(2) : "—";

    const qCell = document.createElement("td");
    qCell.className = "mono";
    qCell.textContent = Number.isFinite(m.quality) ? m.quality.toFixed(3) : "—";

    const statusCell = document.createElement("td");
    const pill = document.createElement("span");
    const isReliable = m.status === "Reliable";
    pill.className = `status-pill ${isReliable ? "status-reliable" : "status-other"}`;
    pill.textContent = String(m.status);
    statusCell.appendChild(pill);

    const levelCell = document.createElement("td");
    levelCell.className = "mono";
    levelCell.textContent = String(m.pyramid_level ?? 0);

    tr.append(idCell, xCell, yCell, qCell, statusCell, levelCell);
    if (m.center && Number.isFinite(m.center.x) && Number.isFinite(m.center.y)) {
      tr.title = "Click to zoom to this marker";
      tr.addEventListener("click", () => focusMarker(m));
    }
    el.tbody.appendChild(tr);
  }
}

function clampScale(scale) {
  return Math.min(ZOOM_MAX, Math.max(ZOOM_MIN, scale));
}

function applyModalTransform() {
  el.modalCanvas.style.transform = `translate3d(${viewerState.tx}px, ${viewerState.ty}px, 0) scale(${viewerState.scale})`;
  el.zoomLevel.textContent = `${Math.round(viewerState.scale * 100)}%`;
}

function syncModalCanvas() {
  if (!el.canvas.width || !el.canvas.height) return;
  const dimsChanged =
    el.modalCanvas.width !== el.canvas.width || el.modalCanvas.height !== el.canvas.height;
  if (dimsChanged) {
    el.modalCanvas.width = el.canvas.width;
    el.modalCanvas.height = el.canvas.height;
  }
  modalCtx.drawImage(el.canvas, 0, 0);
  el.modalMeta.textContent = `${el.canvas.width} × ${el.canvas.height} · ${lastMarkers.length} marker${lastMarkers.length === 1 ? "" : "s"}`;
  if (dimsChanged && viewerState.open) {
    fitToViewport();
  }
}

function fitToViewport() {
  const w = el.modalCanvas.width;
  const h = el.modalCanvas.height;
  const rect = el.viewerStage.getBoundingClientRect();
  if (!w || !h || !rect.width || !rect.height) return;
  const pad = 32;
  const availW = Math.max(1, rect.width - pad * 2);
  const availH = Math.max(1, rect.height - pad * 2);
  const nextScale = clampScale(Math.min(availW / w, availH / h));
  viewerState.scale = nextScale;
  viewerState.tx = (rect.width - w * nextScale) / 2;
  viewerState.ty = (rect.height - h * nextScale) / 2;
  applyModalTransform();
}

function zoomAt(nextScale, clientX, clientY) {
  const clamped = clampScale(nextScale);
  const rect = el.viewerStage.getBoundingClientRect();
  const px = clientX - rect.left;
  const py = clientY - rect.top;
  const imgX = (px - viewerState.tx) / viewerState.scale;
  const imgY = (py - viewerState.ty) / viewerState.scale;
  viewerState.scale = clamped;
  viewerState.tx = px - imgX * clamped;
  viewerState.ty = py - imgY * clamped;
  applyModalTransform();
}

function zoomAroundCenter(factor) {
  const rect = el.viewerStage.getBoundingClientRect();
  zoomAt(viewerState.scale * factor, rect.left + rect.width / 2, rect.top + rect.height / 2);
}

function setActualSize() {
  const rect = el.viewerStage.getBoundingClientRect();
  const w = el.modalCanvas.width;
  const h = el.modalCanvas.height;
  if (!w || !h || !rect.width || !rect.height) return;
  viewerState.scale = 1;
  viewerState.tx = (rect.width - w) / 2;
  viewerState.ty = (rect.height - h) / 2;
  applyModalTransform();
}

function openViewerModal({ resetFit = true } = {}) {
  if (!el.canvas.width || !el.canvas.height || el.canvas.hidden) return;
  if (!viewerState.open) {
    viewerState.prevBodyOverflow = document.body.style.overflow;
    document.body.style.overflow = "hidden";
    viewerState.open = true;
    el.viewerModal.hidden = false;
  }
  syncModalCanvas();
  if (resetFit) {
    fitToViewport();
  }
  el.btnModalClose.focus();
}

function closeViewerModal() {
  if (!viewerState.open) return;
  viewerState.open = false;
  viewerState.pointers.clear();
  viewerState.lastPinchDist = null;
  viewerState.lastPinchCenter = null;
  el.viewerStage.classList.remove("is-dragging");
  el.viewerModal.hidden = true;
  document.body.style.overflow = viewerState.prevBodyOverflow;
}

function focusMarker(marker) {
  if (!marker?.center || !el.canvas.width || !el.canvas.height) return;
  openViewerModal({ resetFit: false });
  const rect = el.viewerStage.getBoundingClientRect();
  if (!rect.width || !rect.height) return;
  const outer = Array.isArray(marker.ellipses) && marker.ellipses.length
    ? marker.ellipses[marker.ellipses.length - 1]
    : null;
  const diameter = outer && Number.isFinite(outer.a) ? outer.a * 2 : 120;
  const targetScale = (Math.min(rect.width, rect.height) * 0.35) / Math.max(16, diameter);
  viewerState.scale = Math.min(8.0, Math.max(1.5, clampScale(targetScale)));
  viewerState.tx = rect.width / 2 - marker.center.x * viewerState.scale;
  viewerState.ty = rect.height / 2 - marker.center.y * viewerState.scale;
  applyModalTransform();
}

function updateExportButtons() {
  const hasMarkers = lastMarkers.length > 0;
  el.btnExportJson.disabled = !hasMarkers;
  el.btnExportCsv.disabled = !hasMarkers;
}

function detectCanvas(sourceCanvas, isLiveFrame = false) {
  if (!wasm) return;
  const width = sourceCanvas.width;
  const height = sourceCanvas.height;
  if (!width || !height) return;

  el.canvas.width = width;
  el.canvas.height = height;
  el.canvas.hidden = false;
  el.canvasEmpty.hidden = true;
  el.btnExpand.disabled = false;
  el.imageDims.textContent = `${width} × ${height}`;

  ctx.drawImage(sourceCanvas, 0, 0, width, height);
  const imageData = ctx.getImageData(0, 0, width, height);
  const buf = new Uint8Array(imageData.data.buffer);

  const crowns = getCrowns();
  const reliableOnly = el.reliableOnly.checked;

  const t0 = performance.now();
  let json;
  try {
    json = wasm.draw_overlay_rgba(buf, width, height, crowns, reliableOnly);
  } catch (err) {
    setStatus(`Detection error: ${err}`);
    return;
  }
  const elapsedMs = performance.now() - t0;

  ctx.putImageData(imageData, 0, 0);
  lastMarkers = JSON.parse(json);

  el.statCount.textContent = String(lastMarkers.length);
  el.statMs.textContent = `${elapsedMs.toFixed(1)} ms`;
  if (!isLiveFrame) {
    el.statFps.textContent = "—";
    if (currentSampleMeta) {
      const target = lastMarkers.find(
        (m) => m.status === "Reliable" && m.id === currentSampleMeta.id
      );
      if (target && target.center) {
        const err = Math.hypot(
          target.center.x - currentSampleMeta.cx,
          target.center.y - currentSampleMeta.cy
        );
        el.statGtErr.textContent = `${err.toFixed(2)} px`;
      } else if (lastMarkers.some((m) => m.status === "Reliable")) {
        el.statGtErr.textContent = "Wrong ID";
      } else {
        el.statGtErr.textContent = "Missed";
      }
    } else {
      el.statGtErr.textContent = "—";
    }
    setStatus(
      `Detected ${lastMarkers.length} marker${lastMarkers.length === 1 ? "" : "s"} in ${elapsedMs.toFixed(1)} ms.`
    );
  } else {
    el.statGtErr.textContent = "—";
  }

  renderMarkersTable(lastMarkers);
  updateExportButtons();
  if (viewerState.open) {
    syncModalCanvas();
  }
}

function loadBitmapIntoSource(width, height, drawFn) {
  offscreen.width = width;
  offscreen.height = height;
  offCtx.fillStyle = "#ffffff";
  offCtx.fillRect(0, 0, width, height);
  drawFn(offCtx);
  lastSourceImage = offscreen;
  detectCanvas(offscreen, false);
}

async function handleFile(file) {
  if (!file) return;
  stopWebcam();
  currentSampleMeta = null;
  if (!wasm) {
    setStatus("Cannot detect yet — build ./pkg/cctag_wasm.js first.");
    return;
  }
  setStatus(`Decoding ${file.name}…`);
  try {
    const bitmap = await createImageBitmap(file);
    loadBitmapIntoSource(bitmap.width, bitmap.height, (c) => {
      c.drawImage(bitmap, 0, 0);
    });
    bitmap.close();
  } catch (err) {
    setStatus(`Could not read image: ${err.message || err}`);
  }
}

function generateSampleSvg() {
  syncSampleIdBounds();
  const id = Number.parseInt(el.sampleId.value, 10) || 0;
  const crowns = getCrowns();
  const addCross = el.sampleCross.checked;
  return {
    id,
    crowns,
    svg: wasm.generate_marker_svg(id, crowns, 30.0, 9.0, addCross),
  };
}

function getStressParams() {
  return {
    tilt: Number.parseFloat(el.stressTilt.value) || 0,
    rot: Number.parseFloat(el.stressRot.value) || 0,
    blur: Number.parseFloat(el.stressBlur.value) || 0,
    noise: Number.parseFloat(el.stressNoise.value) || 0,
    contrast: Number.parseFloat(el.stressContrast.value) || 100,
    occlusion: Number.parseFloat(el.stressOcclusion.value) || 0,
  };
}

function updateStressLabels(stress) {
  el.valTilt.textContent = `${stress.tilt}°`;
  el.valRot.textContent = `${stress.rot}°`;
  el.valBlur.textContent = `${stress.blur.toFixed(1)} px`;
  el.valNoise.textContent = `${stress.noise}`;
  el.valContrast.textContent = `${stress.contrast}%`;
  el.valOcclusion.textContent = `${stress.occlusion}%`;
}

function syncPresetHighlight(activeName) {
  for (const btn of el.presetButtons()) {
    btn.classList.toggle("active", btn.dataset.preset === activeName);
  }
}

function applyStressPreset(name) {
  const preset = STRESS_PRESETS[name];
  if (!preset) return;
  el.stressTilt.value = String(preset.tilt);
  el.stressRot.value = String(preset.rot);
  el.stressBlur.value = String(preset.blur);
  el.stressNoise.value = String(preset.noise);
  el.stressContrast.value = String(preset.contrast);
  el.stressOcclusion.value = String(preset.occlusion);
  updateStressLabels(preset);
  syncPresetHighlight(name);
  scheduleStressRender();
}

function mulberry32(seed) {
  let a = seed >>> 0;
  return () => {
    a = (a + 0x6d2b79f5) >>> 0;
    let t = Math.imul(a ^ (a >>> 15), 1 | a);
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

function gaussianBlurGray(src, width, height, sigma) {
  const radius = Math.min(18, Math.max(1, Math.ceil(sigma * 3)));
  const kSize = radius * 2 + 1;
  const kernel = new Float32Array(kSize);
  const inv2s2 = 1 / (2 * sigma * sigma);
  let sum = 0;
  for (let i = -radius; i <= radius; i++) {
    const w = Math.exp(-(i * i) * inv2s2);
    kernel[i + radius] = w;
    sum += w;
  }
  for (let i = 0; i < kSize; i++) {
    kernel[i] /= sum;
  }

  const n = width * height;
  const tmp = new Float32Array(n);
  const dst = new Float32Array(n);

  // Horizontal pass
  for (let y = 0; y < height; y++) {
    const rowOff = y * width;
    for (let x = 0; x < width; x++) {
      let acc = 0;
      for (let k = -radius; k <= radius; k++) {
        const sx = Math.max(0, Math.min(width - 1, x + k));
        acc += src[rowOff + sx] * kernel[k + radius];
      }
      tmp[rowOff + x] = acc;
    }
  }

  // Vertical pass into dst
  for (let y = 0; y < height; y++) {
    const rowOff = y * width;
    for (let x = 0; x < width; x++) {
      let acc = 0;
      for (let k = -radius; k <= radius; k++) {
        const sy = Math.max(0, Math.min(height - 1, y + k));
        acc += tmp[sy * width + x] * kernel[k + radius];
      }
      dst[rowOff + x] = acc;
    }
  }
  return dst;
}

function extractCleanGrayscale(img, size) {
  const tmpCanvas = document.createElement("canvas");
  tmpCanvas.width = size;
  tmpCanvas.height = size;
  const tmpCtx = tmpCanvas.getContext("2d", { willReadFrequently: true });
  tmpCtx.fillStyle = "#ffffff";
  tmpCtx.fillRect(0, 0, size, size);
  tmpCtx.drawImage(img, 0, 0, size, size);
  const rgba = tmpCtx.getImageData(0, 0, size, size).data;
  const n = size * size;
  const gray = new Float32Array(n);
  for (let i = 0; i < n; i++) {
    const off = i * 4;
    gray[i] = 0.299 * rgba[off] + 0.587 * rgba[off + 1] + 0.114 * rgba[off + 2];
  }
  return gray;
}

function renderPerturbedSample(srcGray, id, crowns) {
  const size = SAMPLE_SIZE;
  const half = size / 2;
  // SVG/Canvas places pixel i's center at i + 0.5, so the true center of a 512x512
  // canvas in CCTag/OpenCV integer pixel-center coordinates is (255.5, 255.5).
  const center = (size - 1) / 2;
  const maxCoord = size - 1;
  const stress = getStressParams();
  updateStressLabels(stress);

  const tiltRad = (stress.tilt * Math.PI) / 180;
  const rotRad = (stress.rot * Math.PI) / 180;
  const cosT = Math.cos(tiltRad);
  const sinT = Math.sin(tiltRad);
  const cosR = Math.cos(rotRad);
  const sinR = Math.sin(rotRad);
  const D = SAMPLE_CAM_DIST;
  const F = SAMPLE_CAM_FOCAL;

  // True 3D projective inverse homography warp (bilinear interpolation).
  // True projected 3D marker center stays exactly at (center, center).
  let gray = new Float32Array(size * size);
  for (let y = 0; y < size; y++) {
    const Y = (y - center) / half;
    const rowOff = y * size;
    for (let x = 0; x < size; x++) {
      const X = (x - center) / half;
      const Xp = X * cosR + Y * sinR;
      const Yp = -X * sinR + Y * cosR;
      const denom = F * cosT + Yp * sinT;
      if (denom <= 1e-4) {
        gray[rowOff + x] = 255.0;
        continue;
      }
      const u = (D * cosT * Xp) / denom;
      const v = (D * Yp) / denom;
      const sx = center + u * half;
      const sy = center + v * half;
      if (sx < 0 || sy < 0 || sx >= maxCoord || sy >= maxCoord) {
        gray[rowOff + x] = 255.0;
        continue;
      }
      const x0 = sx | 0;
      const y0 = sy | 0;
      const fx = sx - x0;
      const fy = sy - y0;
      const i00 = y0 * size + x0;
      const top = srcGray[i00] * (1 - fx) + srcGray[i00 + 1] * fx;
      const bot = srcGray[i00 + size] * (1 - fx) + srcGray[i00 + size + 1] * fx;
      gray[rowOff + x] = top * (1 - fy) + bot * fy;
    }
  }

  if (stress.occlusion > 0) {
    const rNorm = SAMPLE_OUTER_RADIUS / half;
    const halfW = (F * SAMPLE_OUTER_RADIUS) / Math.sqrt(Math.max(1e-4, D * D - rNorm * rNorm * sinT * sinT));
    const occX = Math.max(0, Math.min(size, Math.floor(center + halfW * (1 - 2 * (stress.occlusion / 100)))));
    for (let y = 0; y < size; y++) {
      const rowOff = y * size;
      for (let x = occX; x < size; x++) {
        gray[rowOff + x] = 255.0;
      }
    }
  }

  if (stress.blur > 0) {
    gray = gaussianBlurGray(gray, size, size, stress.blur);
  }

  offscreen.width = size;
  offscreen.height = size;
  const imageData = offCtx.createImageData(size, size);
  const data = imageData.data;
  const cFactor = stress.contrast / 100;
  const rng = stress.noise > 0 ? mulberry32(42) : null;
  const n = size * size;

  for (let i = 0; i < n; i++) {
    let v = gray[i];
    if (stress.contrast < 100) {
      v = 128 + (v - 128) * cFactor;
    }
    if (rng) {
      const u1 = Math.max(1e-7, rng());
      const u2 = rng();
      const z = Math.sqrt(-2 * Math.log(u1)) * Math.cos(2 * Math.PI * u2);
      v += z * stress.noise;
    }
    const u8 = Math.max(0, Math.min(255, Math.round(v)));
    const off = i * 4;
    data[off] = u8;
    data[off + 1] = u8;
    data[off + 2] = u8;
    data[off + 3] = 255;
  }
  offCtx.putImageData(imageData, 0, 0);

  currentSampleMeta = {
    id,
    crowns,
    cx: center,
    cy: center,
    outerRadius: SAMPLE_OUTER_RADIUS * (F / D),
  };
  lastSourceImage = offscreen;
  detectCanvas(offscreen, false);
}

function scheduleStressRender() {
  if (!wasm || stressRafId !== null) return;
  stressRafId = requestAnimationFrame(() => {
    stressRafId = null;
    handleGenerateSample();
  });
}

async function handleGenerateSample() {
  if (!wasm) return;
  stopWebcam();
  syncSampleIdBounds();
  const id = Number.parseInt(el.sampleId.value, 10) || 0;
  const crowns = getCrowns();
  const addCross = el.sampleCross.checked;
  const cacheKey = `${id}-${crowns}-${addCross ? 1 : 0}`;

  if (sampleImgCache.key === cacheKey && sampleImgCache.srcGray) {
    renderPerturbedSample(sampleImgCache.srcGray, id, crowns);
    return;
  }

  let generated;
  try {
    generated = generateSampleSvg();
  } catch (err) {
    setStatus(`SVG generation error: ${err}`);
    return;
  }

  const blob = new Blob([generated.svg], { type: "image/svg+xml;charset=utf-8" });
  const url = URL.createObjectURL(blob);
  const img = new Image();
  img.onload = () => {
    const srcGray = extractCleanGrayscale(img, SAMPLE_SIZE);
    sampleImgCache = { key: cacheKey, srcGray, id: generated.id, crowns: generated.crowns };
    renderPerturbedSample(srcGray, generated.id, generated.crowns);
    URL.revokeObjectURL(url);
  };
  img.onerror = () => {
    URL.revokeObjectURL(url);
    setStatus("Failed to rasterize generated SVG sample.");
  };
  img.src = url;
}

function downloadBlob(content, filename, mimeType) {
  const blob = new Blob([content], { type: mimeType });
  const url = URL.createObjectURL(blob);
  const a = document.createElement("a");
  a.href = url;
  a.download = filename;
  document.body.appendChild(a);
  a.click();
  a.remove();
  URL.revokeObjectURL(url);
}

function handleDownloadSvg() {
  if (!wasm) return;
  try {
    const { id, crowns, svg } = generateSampleSvg();
    downloadBlob(svg, `cctag_${crowns}crowns_id${id}.svg`, "image/svg+xml;charset=utf-8");
  } catch (err) {
    setStatus(`SVG export error: ${err}`);
  }
}

function csvEscape(value) {
  const str = String(value ?? "");
  if (/[",\n\r]/.test(str)) {
    return `"${str.replace(/"/g, '""')}"`;
  }
  return str;
}

function handleExportJson() {
  if (!lastMarkers.length) return;
  downloadBlob(
    JSON.stringify(lastMarkers, null, 2),
    "cctag_detections.json",
    "application/json;charset=utf-8"
  );
}

function handleExportCsv() {
  if (!lastMarkers.length) return;
  const header = ["id", "center_x", "center_y", "quality", "status", "pyramid_level", "scale"];
  const rows = lastMarkers.map((m) => [
    m.id === null || m.id === undefined ? "" : m.id,
    m.center ? m.center.x.toFixed(4) : "",
    m.center ? m.center.y.toFixed(4) : "",
    Number.isFinite(m.quality) ? m.quality.toFixed(6) : "",
    m.status,
    m.pyramid_level ?? 0,
    Number.isFinite(m.scale) ? m.scale.toFixed(4) : "",
  ]);
  const csv = [header, ...rows].map((row) => row.map(csvEscape).join(",")).join("\n") + "\n";
  downloadBlob(csv, "cctag_detections.csv", "text/csv;charset=utf-8");
}

function webcamTick(timestamp) {
  if (!webcamStream) return;
  if (el.video.readyState >= HTMLMediaElement.HAVE_CURRENT_DATA) {
    const vw = el.video.videoWidth;
    const vh = el.video.videoHeight;
    if (vw > 0 && vh > 0) {
      offscreen.width = vw;
      offscreen.height = vh;
      offCtx.drawImage(el.video, 0, 0, vw, vh);
      detectCanvas(offscreen, true);

      if (lastFrameTimestamp > 0) {
        const dt = timestamp - lastFrameTimestamp;
        if (dt > 0) {
          const instFps = 1000 / dt;
          smoothedFps = smoothedFps > 0 ? smoothedFps * 0.8 + instFps * 0.2 : instFps;
          el.statFps.textContent = smoothedFps.toFixed(1);
        }
      }
      lastFrameTimestamp = timestamp;
    }
  }
  rafId = requestAnimationFrame(webcamTick);
}

async function startWebcam() {
  if (!wasm || webcamStream) return;
  if (!navigator.mediaDevices || !navigator.mediaDevices.getUserMedia) {
    setStatus("Webcam API (getUserMedia) is not available in this browser context.");
    return;
  }
  try {
    const stream = await navigator.mediaDevices.getUserMedia({
      video: { facingMode: "environment", width: { ideal: 640 }, height: { ideal: 480 } },
      audio: false,
    });
    currentSampleMeta = null;
    webcamStream = stream;
    el.video.srcObject = stream;
    await el.video.play();
    lastFrameTimestamp = 0;
    smoothedFps = 0;
    el.btnWebcam.textContent = "Stop webcam detection";
    el.btnWebcam.classList.add("active");
    setStatus("Live webcam detection active.");
    rafId = requestAnimationFrame(webcamTick);
  } catch (err) {
    setStatus(`Webcam error: ${err.message || err}`);
  }
}

function stopWebcam() {
  if (rafId !== null) {
    cancelAnimationFrame(rafId);
    rafId = null;
  }
  if (webcamStream) {
    for (const track of webcamStream.getTracks()) {
      track.stop();
    }
    webcamStream = null;
  }
  el.video.srcObject = null;
  el.btnWebcam.textContent = "Start webcam detection";
  el.btnWebcam.classList.remove("active");
  el.statFps.textContent = "—";
}

function wireEvents() {
  for (const radio of el.crownsInputs()) {
    radio.addEventListener("change", () => {
      syncSampleIdBounds();
      if (!webcamStream && currentSampleMeta) {
        handleGenerateSample();
      } else if (!webcamStream && lastSourceImage) {
        detectCanvas(lastSourceImage, false);
      }
    });
  }

  el.sampleId.addEventListener("change", () => {
    syncSampleIdBounds();
    if (!webcamStream && currentSampleMeta) {
      handleGenerateSample();
    }
  });
  el.sampleCross.addEventListener("change", () => {
    if (!webcamStream && currentSampleMeta) {
      handleGenerateSample();
    }
  });

  for (const btn of el.presetButtons()) {
    btn.addEventListener("click", () => {
      applyStressPreset(btn.dataset.preset);
    });
  }
  for (const slider of [
    el.stressTilt,
    el.stressRot,
    el.stressBlur,
    el.stressNoise,
    el.stressContrast,
    el.stressOcclusion,
  ]) {
    slider.addEventListener("input", () => {
      updateStressLabels(getStressParams());
      syncPresetHighlight(null);
      scheduleStressRender();
    });
  }

  el.reliableOnly.addEventListener("change", () => {
    if (!webcamStream && lastSourceImage) {
      detectCanvas(lastSourceImage, false);
    }
  });

  el.dropZone.addEventListener("click", () => el.fileInput.click());
  el.dropZone.addEventListener("keydown", (e) => {
    if (e.key === "Enter" || e.key === " ") {
      e.preventDefault();
      el.fileInput.click();
    }
  });
  el.dropZone.addEventListener("dragover", (e) => {
    e.preventDefault();
    el.dropZone.classList.add("drag-over");
  });
  el.dropZone.addEventListener("dragleave", () => {
    el.dropZone.classList.remove("drag-over");
  });
  el.dropZone.addEventListener("drop", (e) => {
    e.preventDefault();
    el.dropZone.classList.remove("drag-over");
    const file = e.dataTransfer?.files?.[0];
    if (file) handleFile(file);
  });

  el.fileInput.addEventListener("change", () => {
    const file = el.fileInput.files?.[0];
    if (file) handleFile(file);
    el.fileInput.value = "";
  });

  el.btnSample.addEventListener("click", handleGenerateSample);
  el.btnDownloadSvg.addEventListener("click", handleDownloadSvg);
  el.btnWebcam.addEventListener("click", () => {
    if (webcamStream) {
      stopWebcam();
      setStatus("Webcam stopped.");
    } else {
      startWebcam();
    }
  });
  el.btnExportJson.addEventListener("click", handleExportJson);
  el.btnExportCsv.addEventListener("click", handleExportCsv);

  el.btnExpand.addEventListener("click", () => openViewerModal());
  el.canvas.addEventListener("click", () => openViewerModal());
  el.btnModalClose.addEventListener("click", closeViewerModal);
  el.btnZoomIn.addEventListener("click", () => zoomAroundCenter(1.25));
  el.btnZoomOut.addEventListener("click", () => zoomAroundCenter(1 / 1.25));
  el.btnZoomFit.addEventListener("click", fitToViewport);
  el.btnZoomActual.addEventListener("click", setActualSize);
  el.modalPixelated.addEventListener("change", () => {
    el.modalCanvas.classList.toggle("pixelated", el.modalPixelated.checked);
  });

  el.viewerStage.addEventListener(
    "wheel",
    (e) => {
      if (!viewerState.open) return;
      e.preventDefault();
      const factor = Math.exp(-e.deltaY * 0.0015);
      zoomAt(viewerState.scale * factor, e.clientX, e.clientY);
    },
    { passive: false }
  );

  el.viewerStage.addEventListener("dblclick", (e) => {
    if (!viewerState.open) return;
    const rect = el.viewerStage.getBoundingClientRect();
    const fitScale = clampScale(
      Math.min(
        Math.max(1, rect.width - 64) / Math.max(1, el.modalCanvas.width),
        Math.max(1, rect.height - 64) / Math.max(1, el.modalCanvas.height)
      )
    );
    if (viewerState.scale > fitScale * 1.15) {
      fitToViewport();
    } else {
      zoomAt(Math.max(2.5, fitScale * 2.5), e.clientX, e.clientY);
    }
  });

  el.viewerStage.addEventListener("pointerdown", (e) => {
    if (!viewerState.open || e.button !== 0) return;
    el.viewerStage.setPointerCapture(e.pointerId);
    viewerState.pointers.set(e.pointerId, { x: e.clientX, y: e.clientY });
    if (viewerState.pointers.size === 1) {
      el.viewerStage.classList.add("is-dragging");
      viewerState.lastPinchDist = null;
      viewerState.lastPinchCenter = null;
    } else if (viewerState.pointers.size === 2) {
      const [p1, p2] = Array.from(viewerState.pointers.values());
      viewerState.lastPinchDist = Math.hypot(p2.x - p1.x, p2.y - p1.y);
      viewerState.lastPinchCenter = { x: (p1.x + p2.x) / 2, y: (p1.y + p2.y) / 2 };
    }
  });

  el.viewerStage.addEventListener("pointermove", (e) => {
    if (!viewerState.open || !viewerState.pointers.has(e.pointerId)) return;
    const prev = viewerState.pointers.get(e.pointerId);
    const curr = { x: e.clientX, y: e.clientY };
    viewerState.pointers.set(e.pointerId, curr);

    if (viewerState.pointers.size === 1) {
      viewerState.tx += curr.x - prev.x;
      viewerState.ty += curr.y - prev.y;
      applyModalTransform();
    } else if (viewerState.pointers.size === 2) {
      const [p1, p2] = Array.from(viewerState.pointers.values());
      const dist = Math.hypot(p2.x - p1.x, p2.y - p1.y);
      const center = { x: (p1.x + p2.x) / 2, y: (p1.y + p2.y) / 2 };
      if (viewerState.lastPinchCenter) {
        viewerState.tx += center.x - viewerState.lastPinchCenter.x;
        viewerState.ty += center.y - viewerState.lastPinchCenter.y;
      }
      if (viewerState.lastPinchDist && viewerState.lastPinchDist > 0 && dist > 0) {
        zoomAt(viewerState.scale * (dist / viewerState.lastPinchDist), center.x, center.y);
      } else {
        applyModalTransform();
      }
      viewerState.lastPinchDist = dist;
      viewerState.lastPinchCenter = center;
    }
  });

  const endPointer = (e) => {
    if (!viewerState.pointers.has(e.pointerId)) return;
    viewerState.pointers.delete(e.pointerId);
    if (viewerState.pointers.size < 2) {
      viewerState.lastPinchDist = null;
      viewerState.lastPinchCenter = null;
    }
    if (viewerState.pointers.size === 0) {
      el.viewerStage.classList.remove("is-dragging");
    }
  };
  el.viewerStage.addEventListener("pointerup", endPointer);
  el.viewerStage.addEventListener("pointercancel", endPointer);

  document.addEventListener("keydown", (e) => {
    if (!viewerState.open) return;
    if (e.key === "Escape") {
      e.preventDefault();
      closeViewerModal();
    } else if (e.key === "+" || e.key === "=") {
      e.preventDefault();
      zoomAroundCenter(1.25);
    } else if (e.key === "-") {
      e.preventDefault();
      zoomAroundCenter(1 / 1.25);
    } else if (e.key === "0") {
      e.preventDefault();
      fitToViewport();
    } else if (e.key === "1") {
      e.preventDefault();
      setActualSize();
    }
  });

  window.addEventListener("resize", () => {
    if (viewerState.open) {
      fitToViewport();
    }
  });

  window.addEventListener("pagehide", stopWebcam);
  document.addEventListener("visibilitychange", () => {
    if (document.hidden && webcamStream) {
      stopWebcam();
    }
  });
}

initTheme();
syncSampleIdBounds();
wireEvents();
loadWasm();
