// Voxlumeo broadcast overlay renderer (OBS Browser Source).
// Read-only: it receives approved program text over SSE and renders it with
// textContent only. It shows nothing (fully transparent) until an approved
// payload arrives, and clears itself after a prolonged disconnect.
(function () {
  "use strict";
  var stage = document.getElementById("stage");
  var base = location.pathname.replace(/\/+$/, "");
  var LAYOUTS = { lowerThird: 1, center: 1, fullscreen: 1 };
  var ALIGNS = { left: 1, center: 1, right: 1 };
  var PLATES = { none: 1, translucent: 1, solid: 1 };
  var CLEAR_AFTER_MS = 5000;
  var epoch = null;
  var revision = -1;
  var clearTimer = null;
  var retryTimer = null;
  var backoff = 1000;
  var source = null;

  function clamp(n, lo, hi, fallback) {
    return typeof n === "number" && isFinite(n) ? Math.min(hi, Math.max(lo, n)) : fallback;
  }

  function clear() {
    stage.dataset.visible = "false";
    stage.replaceChildren();
  }

  function render(p) {
    var s = p.style || {};
    stage.dataset.layout = LAYOUTS[s.layout] ? s.layout : "lowerThird";
    stage.dataset.align = ALIGNS[s.align] ? s.align : "center";
    stage.dataset.plate = PLATES[s.plate] ? s.plate : "none";
    stage.style.setProperty("--vx-scale", String(clamp(s.fontScale, 0.5, 2.5, 1)));
    stage.style.setProperty("--vx-margin", String(clamp(s.margin, 0, 20, 6)));
    var lines = Array.isArray(p.lines) ? p.lines : [];
    if (p.visible !== true || lines.length === 0) {
      clear();
      return;
    }
    var box = document.createElement("div");
    box.className = "vx-stage__box";
    var text = document.createElement("p");
    text.className = "vx-stage__text";
    for (var i = 0; i < lines.length && i < 12; i++) {
      var line = document.createElement("span");
      line.className = "vx-stage__line";
      line.textContent = String(lines[i]);
      text.appendChild(line);
    }
    box.appendChild(text);
    if (typeof p.meta === "string" && p.meta) {
      var meta = document.createElement("p");
      meta.className = "vx-stage__meta";
      meta.textContent = p.meta;
      box.appendChild(meta);
    }
    stage.replaceChildren(box);
    stage.dataset.visible = "true";
  }

  function onRender(event) {
    var p;
    try {
      p = JSON.parse(event.data);
    } catch {
      return;
    }
    if (!p || typeof p.revision !== "number") return;
    backoff = 1000;
    if (clearTimer) {
      clearTimeout(clearTimer);
      clearTimer = null;
    }
    if (p.epoch !== epoch) {
      // Voxlumeo restarted: start over from its (blank) program.
      epoch = p.epoch;
      revision = -1;
    }
    if (p.revision < revision) return; // stale
    revision = p.revision;
    render(p);
  }

  function scheduleReconnect() {
    if (retryTimer) return;
    retryTimer = setTimeout(function () {
      retryTimer = null;
      connect();
    }, backoff);
    backoff = Math.min(backoff * 2, 30000);
  }

  function connect() {
    if (source) source.close();
    source = new EventSource(base + "/events");
    source.addEventListener("render", onRender);
    source.addEventListener("shutdown", function () {
      clear();
      source.close();
      scheduleReconnect();
    });
    source.onerror = function () {
      if (!clearTimer) clearTimer = setTimeout(clear, CLEAR_AFTER_MS);
      if (source.readyState === EventSource.CLOSED) scheduleReconnect();
    };
  }

  connect();
})();
