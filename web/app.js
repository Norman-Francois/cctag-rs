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
let webcamStream = null;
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
    setStatus(
      `Detected ${lastMarkers.length} marker${lastMarkers.length === 1 ? "" : "s"} in ${elapsedMs.toFixed(1)} ms.`
    );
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

async function handleGenerateSample() {
  if (!wasm) return;
  stopWebcam();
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
    const size = 512;
    loadBitmapIntoSource(size, size, (c) => {
      c.drawImage(img, 0, 0, size, size);
    });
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
      if (!webcamStream && lastSourceImage) {
        detectCanvas(lastSourceImage, false);
      }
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
