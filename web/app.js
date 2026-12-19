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
  canvasEmpty: document.getElementById("canvas-empty"),
  canvas: document.getElementById("output-canvas"),
  video: document.getElementById("webcam-video"),
  tbody: document.getElementById("markers-tbody"),
};

const ctx = el.canvas.getContext("2d", { willReadFrequently: true });
const offscreen = document.createElement("canvas");
const offCtx = offscreen.getContext("2d", { willReadFrequently: true });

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
    el.tbody.appendChild(tr);
  }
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
