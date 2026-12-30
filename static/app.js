/* PlayFrame Frontend — Zero video preload, pagination, queue, A-B loop, zoom/pan, resume memory */
const PAGE_SIZE = 80;
const S = {
  items: [],
  shownLimit: PAGE_SIZE,
  roots: [],
  kind: "all",
  sort: "newest",
  query: "",
  view: "grid",
  curItem: null,
  curIdx: -1,
  queue: [],
  recent: JSON.parse(localStorage.getItem("pf_recent") || "[]"),
  resume: JSON.parse(localStorage.getItem("pf_resume") || "{}"),
  loop: false,
  shuffle: false,
  abA: null,
  abB: null,
  rotation: 0,
  mirror: false,
  zoom: 1,
  panX: 0,
  panY: 0,
  vizMode: "bars",
  adjBright: 1,
  adjContrast: 1,
  adjSat: 1,
  adjWarm: 0,
  dragging: false,
  dragStartX: 0,
  dragStartY: 0,
  cover: false,
  transcode: false,
  audioCtx: null,
  analyser: null,
  vizRaf: null,
};

const $ = (id) => document.getElementById(id);
const fmtBytes = (b) => {
  if (b < 1024) return `${b} B`;
  const u = ["KB", "MB", "GB"];
  let v = b, i = -1;
  do { v /= 1024; i++; } while (v >= 1024 && i < 2);
  return `${v.toFixed(v >= 100 ? 0 : 1)} ${u[i]}`;
};
const fmtTime = (sec) => {
  if (!Number.isFinite(sec) || sec < 0) return "00:00";
  const m = Math.floor(sec / 60), s = Math.floor(sec % 60);
  return `${String(m).padStart(2, "0")}:${String(s).padStart(2, "0")}`;
};
const esc = (s) => String(s).replace(/[&<>"']/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" }[c]));

function kindSvg(kind) {
  if (kind === "video") {
    return `<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><rect x="3" y="4" width="18" height="16" rx="4"/><polygon points="10,8.5 16,12 10,15.5" fill="currentColor" stroke="none"/></svg>`;
  }
  if (kind === "audio") {
    return `<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M9 18V6l12-2v12"/><circle cx="6" cy="18" r="3"/><circle cx="18" cy="16" r="3"/></svg>`;
  }
  return `<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><rect x="3" y="4" width="18" height="16" rx="3"/><circle cx="8.5" cy="9.5" r="1.5" fill="currentColor" stroke="none"/><path d="m21 15-4.5-4.5L7 20"/></svg>`;
}

function kindIcon(kind) {
  const k = kind === "video" || kind === "audio" ? kind : "image";
  return `<span class="kind-icon ${k}" aria-hidden="true">${kindSvg(k)}</span>`;
}

function toast(msg) {
  const el = $("toast");
  el.textContent = msg;
  el.classList.remove("hidden");
  clearTimeout(el._t);
  el._t = setTimeout(() => el.classList.add("hidden"), 2500);
}

function saveRecent(it) {
  S.recent = [it, ...S.recent.filter((r) => r.path !== it.path)].slice(0, 40);
  localStorage.setItem("pf_recent", JSON.stringify(S.recent));
}

function saveResume(path, time, dur) {
  if (!dur || dur < 15) return;
  if (time < 3 || time > dur - 5) delete S.resume[path];
  else S.resume[path] = time;
  localStorage.setItem("pf_resume", JSON.stringify(S.resume));
}

function activeMedia() {
  if (!S.curItem) return null;
  if (S.curItem.kind === "video") return $("videoEl");
  if (S.curItem.kind === "audio") return $("audioEl");
  return null;
}

async function loadLibrary(resetPage = true) {
  if (resetPage) S.shownLimit = PAGE_SIZE;
  if (S.kind === "recent") {
    const q = S.query.toLowerCase();
    S.items = S.recent.filter((it) => !q || it.name.toLowerCase().includes(q) || it.path.toLowerCase().includes(q));
    renderLibrary();
    return;
  }
  const res = await fetch(`/api/library?kind=${encodeURIComponent(S.kind)}&q=${encodeURIComponent(S.query)}`);
  const data = await res.json();
  S.roots = data.roots || [];
  $("cntAll").textContent = data.total;
  $("cntVideo").textContent = data.counts.video;
  $("cntAudio").textContent = data.counts.audio;
  $("cntImage").textContent = data.counts.image;
  $("cntFav").textContent = data.counts.fav || 0;
  $("scanBadge").textContent = `${data.total} files · ${data.scanMs} ms`;

  let items = data.items || [];
  if (S.sort === "oldest") items.sort((a, b) => a.mtime - b.mtime);
  else if (S.sort === "largest") items.sort((a, b) => b.size - a.size);
  else if (S.sort === "smallest") items.sort((a, b) => a.size - b.size);
  else if (S.sort === "name") items.sort((a, b) => a.name.localeCompare(b.name));
  else items.sort((a, b) => b.mtime - a.mtime);

  S.items = items;
  renderLibrary();
}

function renderLibrary() {
  const box = $("library");
  if (!S.items.length) {
    box.className = "grid";
    box.innerHTML = `<div class="empty">No matching media files.</div>`;
    $("loadMoreWrap").classList.add("hidden");
    return;
  }
  const slice = S.items.slice(0, S.shownLimit);
  $("loadMoreWrap").classList.toggle("hidden", S.items.length <= S.shownLimit);
  $("btnLoadMore").textContent = `Load more (${S.items.length - slice.length} remaining)`;

  if (S.view === "list") {
    box.className = "list";
    box.innerHTML = slice.map((it, i) => `
      <div class="lrow" data-idx="${i}">
        ${kindIcon(it.kind)}
        <span style="overflow:hidden;text-overflow:ellipsis;white-space:nowrap">${it.fav ? "♥ " : ""}${esc(it.name)}</span>
        <span class="mono" style="color:#38bdf8;font-size:11px;text-transform:uppercase">${esc(it.ext)}</span>
        <span class="mono" style="text-align:right">${fmtBytes(it.size)}</span>
        <span class="mono" style="color:#8491a7;font-size:11px">${new Date(it.mtime * 1000).toLocaleDateString()}</span>
        <button class="btn btn-sm btn-ghost" data-qadd="${i}">+ Queue</button>
      </div>
    `).join("");
  } else {
    box.className = "grid";
    box.innerHTML = slice.map((it, i) => {
      const url = `/api/stream?path=${encodeURIComponent(it.path)}`;
      let thumb = it.kind === "image"
        ? `<img src="${url}" loading="lazy" decoding="async" alt="" />`
        : it.kind === "video"
          ? `<div class="card-vid-bg"><div class="card-thumb-icon video">${kindSvg("video")}</div><img class="card-vid-thumb" src="/api/thumb?path=${encodeURIComponent(it.path)}" loading="lazy" decoding="async" alt="" onerror="this.remove()" /></div>`
          : `<div class="card-aud-bg"><div class="card-thumb-icon audio">${kindSvg("audio")}</div></div>`;
      return `
        <div class="card" data-idx="${i}">
          <div class="card-thumb">
            ${thumb}
            ${it.fav ? '<span class="card-fav-dot">♥</span>' : ""}
            <span class="card-kind-badge ${it.kind}" title="${it.kind}">${kindSvg(it.kind)}</span>
            <span class="card-ext">${esc(it.ext)}</span>
            <div class="card-hover">
              <button class="hbtn" data-qadd="${i}" title="Add to Queue">+Q</button>
              <button class="hbtn" data-favcard="${i}" title="Favorite">${it.fav ? "♥" : "♡"}</button>
            </div>
          </div>
          <div class="card-info">
            <div class="card-name" title="${esc(it.path)}">${esc(it.name)}</div>
            <div class="card-meta"><span>${fmtBytes(it.size)}</span><span>${it.kind}</span></div>
          </div>
        </div>
      `;
    }).join("");
  }

  box.querySelectorAll("[data-idx]").forEach((el) =>
    el.addEventListener("click", () => openItem(S.items[Number(el.dataset.idx)], Number(el.dataset.idx)))
  );
  box.querySelectorAll("[data-qadd]").forEach((b) =>
    b.addEventListener("click", (e) => {
      e.stopPropagation();
      addToQueue(S.items[Number(b.dataset.qadd)]);
    })
  );
  box.querySelectorAll("[data-favcard]").forEach((b) =>
    b.addEventListener("click", async (e) => {
      e.stopPropagation();
      const it = S.items[Number(b.dataset.favcard)];
      await toggleFav(it);
      renderLibrary();
    })
  );
}

/* Queue */
function addToQueue(it) {
  if (!it) return;
  if (!S.queue.some((q) => q.path === it.path)) {
    S.queue.push(it);
    $("queueCount").textContent = S.queue.length;
    renderQueue();
    toast(`Queued: ${it.name}`);
  }
}
function renderQueue() {
  const el = $("queueList");
  if (!S.queue.length) {
    el.innerHTML = `<div class="empty" style="padding:24px">Queue is empty. Hover any item and click +Q.</div>`;
    return;
  }
  el.innerHTML = S.queue.map((it, i) => `
    <div class="q-item" data-qplay="${i}">
      <div class="q-main">
        ${kindIcon(it.kind)}
        <span class="q-name" title="${esc(it.name)}">${esc(it.name)}</span>
      </div>
      <button class="btn btn-sm btn-ghost" data-qrm="${i}">✕</button>
    </div>
  `).join("");
  el.querySelectorAll("[data-qplay]").forEach((row) =>
    row.addEventListener("click", () => {
      const it = S.queue.splice(Number(row.dataset.qplay), 1)[0];
      $("queueCount").textContent = S.queue.length;
      renderQueue();
      openItem(it, -1);
    })
  );
  el.querySelectorAll("[data-qrm]").forEach((b) =>
    b.addEventListener("click", (e) => {
      e.stopPropagation();
      S.queue.splice(Number(b.dataset.qrm), 1);
      $("queueCount").textContent = S.queue.length;
      renderQueue();
    })
  );
}

/* Image & video visual transforms */
function applyImgTransform() {
  const sx = S.mirror ? -S.zoom : S.zoom;
  $("imageEl").style.transform = `translate(${S.panX}px, ${S.panY}px) rotate(${S.rotation}deg) scale(${sx}, ${S.zoom})`;
  $("btnZoomReset").textContent = `${Math.round(S.zoom * 100)}%`;
  applyFilters();
}
function applyFilters() {
  const f = `brightness(${S.adjBright}) contrast(${S.adjContrast}) saturate(${S.adjSat}) sepia(${S.adjWarm})`;
  $("videoEl").style.filter = f;
  $("imageEl").style.filter = f;
  $("videoEl").style.transform = S.mirror ? "scaleX(-1)" : "";
}
function showOSD(text) {
  const el = $("osdBadge");
  el.textContent = text;
  el.classList.remove("hidden");
  clearTimeout(el._t);
  el._t = setTimeout(() => el.classList.add("hidden"), 1100);
}

/* A-B loop */
function updateABBand() {
  const m = activeMedia();
  const band = $("abBand");
  if (!m || !m.duration || S.abA == null) {
    band.classList.add("hidden");
    $("btnAB").classList.remove("active");
    $("btnAB").textContent = "A–B";
    return;
  }
  const end = S.abB != null ? S.abB : m.duration;
  const left = Math.max(0, Math.min(100, (S.abA / m.duration) * 100));
  const width = Math.max(0.5, Math.min(100 - left, ((end - S.abA) / m.duration) * 100));
  band.style.left = `${left}%`;
  band.style.width = `${width}%`;
  band.classList.remove("hidden");
  $("btnAB").classList.add("active");
  $("btnAB").textContent = S.abB == null ? `A:${fmtTime(S.abA)}` : `${fmtTime(S.abA)}–${fmtTime(S.abB)}`;
}

function cycleAB() {
  const m = activeMedia();
  if (!m) return;
  if (S.abA == null) {
    S.abA = m.currentTime;
    toast(`A point set: ${fmtTime(S.abA)}`);
  } else if (S.abB == null) {
    if (m.currentTime <= S.abA + 0.3) return toast("Move forward before setting B");
    S.abB = m.currentTime;
    toast(`A–B loop: ${fmtTime(S.abA)} → ${fmtTime(S.abB)}`);
  } else {
    S.abA = null; S.abB = null;
    toast("A–B loop cleared");
  }
  updateABBand();
}

function openItem(it, idx, forceTranscode = false) {
  if (!it) return;
  S.curItem = it;
  S.curIdx = idx;
  S.transcode = forceTranscode;
  S.abA = null; S.abB = null;
  S.rotation = 0; S.mirror = false; S.zoom = 1; S.panX = 0; S.panY = 0;
  saveRecent(it);

  const v = $("videoEl"), a = $("audioEl"), img = $("imageEl"), aw = $("audioWrap");
  v.pause(); a.pause();
  v.classList.add("hidden"); aw.classList.add("hidden"); img.classList.add("hidden");
  $("stage").classList.remove("hidden");
  $("stageTitle").textContent = it.name;
  $("stagePath").textContent = `${it.path}  ·  ${fmtBytes(it.size || 0)}`;
  $("btnFav").textContent = it.fav ? "♥" : "♡";
  $("btnTranscode").classList.toggle("active", forceTranscode);
  $("btnTranscode").classList.toggle("hidden", it.kind !== "video" || Boolean(it.remoteUrl));
  $("btnShot").classList.toggle("hidden", it.kind !== "video");
  $("btnSaveClip").classList.toggle("hidden", it.kind !== "video" || Boolean(it.remoteUrl));
  $("btnRotate").classList.toggle("hidden", it.kind !== "image");
  $("btnZoomReset").classList.toggle("hidden", it.kind !== "image");
  $("btnMirror").classList.toggle("hidden", it.kind === "audio");
  $("btnAdjust").classList.toggle("hidden", it.kind === "audio");
  $("controlsBar").classList.toggle("hidden", it.kind === "image");
  applyFilters();
  updateABBand();

  const src = it.remoteUrl
    ? it.remoteUrl
    : forceTranscode
      ? `/api/transcode?path=${encodeURIComponent(it.path)}`
      : `/api/stream?path=${encodeURIComponent(it.path)}`;

  if (it.kind === "video") {
    v.src = src;
    v.loop = S.loop;
    v.playbackRate = Number($("speedSel").value);
    v.volume = Number($("volBar").value);
    v.classList.remove("hidden");
    const saved = S.resume[it.path];
    if (saved && !forceTranscode) {
      v.addEventListener("loadedmetadata", () => {
        if (saved < v.duration - 5) {
          v.currentTime = saved;
          toast(`Resumed at ${fmtTime(saved)}`);
        }
      }, { once: true });
    }
    v.play().catch(() => {
      if (it.remoteUrl) {
        toast("Stream failed to play — try Download MP4.");
      } else if (!forceTranscode) {
        toast("Switching to FFmpeg live transcode…");
        openItem(it, idx, true);
      }
    });
    $("btnPlay").textContent = "⏸";
  } else if (it.kind === "audio") {
    a.src = src;
    a.loop = S.loop;
    a.playbackRate = Number($("speedSel").value);
    a.volume = Number($("volBar").value);
    $("audioTitle").textContent = it.name;
    aw.classList.remove("hidden");
    a.play().catch(() => {});
    startVisualizer(a);
    $("btnPlay").textContent = "⏸";
  } else {
    img.onload = () => {
      if (S.curItem?.kind === "image") {
        $("stagePath").textContent = `${img.naturalWidth} × ${img.naturalHeight}  ·  ${fmtBytes(it.size || 0)}  ·  ${it.path}`;
      }
    };
    img.src = src;
    applyImgTransform();
    img.classList.remove("hidden");
  }
}

function closeStage() {
  const m = activeMedia();
  if (m && S.curItem) saveResume(S.curItem.path, m.currentTime, m.duration);
  $("videoEl").pause(); $("videoEl").removeAttribute("src");
  $("audioEl").pause(); $("audioEl").removeAttribute("src");
  if (S.vizRaf) cancelAnimationFrame(S.vizRaf);
  $("stage").classList.add("hidden");
  S.curItem = null;
}

function togglePlay() {
  const m = activeMedia();
  if (!m) return;
  if (m.paused) { m.play(); $("btnPlay").textContent = "⏸"; }
  else { m.pause(); $("btnPlay").textContent = "▶"; }
}

function nextItem() {
  if (S.queue.length) {
    const it = S.queue.shift();
    $("queueCount").textContent = S.queue.length;
    renderQueue();
    return openItem(it, -1);
  }
  if (!S.items.length) return;
  const idx = S.shuffle ? Math.floor(Math.random() * S.items.length) : (S.curIdx + 1) % S.items.length;
  openItem(S.items[idx], idx);
}

function prevItem() {
  if (!S.items.length) return;
  const idx = (S.curIdx - 1 + S.items.length) % S.items.length;
  openItem(S.items[idx], idx);
}

function screenshot() {
  const v = $("videoEl");
  if (v.classList.contains("hidden") || !v.videoWidth) return;
  const c = document.createElement("canvas");
  c.width = v.videoWidth; c.height = v.videoHeight;
  c.getContext("2d").drawImage(v, 0, 0);
  const a = document.createElement("a");
  a.href = c.toDataURL("image/png");
  a.download = `${S.curItem.name}_frame.png`;
  a.click();
  toast("Saved PNG screenshot");
}

function startVisualizer(audioEl) {
  try {
    if (!S.audioCtx) {
      S.audioCtx = new (window.AudioContext || window.webkitAudioContext)();
      const src = S.audioCtx.createMediaElementSource(audioEl);
      S.analyser = S.audioCtx.createAnalyser();
      S.analyser.fftSize = 128;
      src.connect(S.analyser);
      S.analyser.connect(S.audioCtx.destination);
    }
    if (S.audioCtx.state === "suspended") S.audioCtx.resume();
    const cv = $("vizCanvas"), ctx = cv.getContext("2d");
    const freq = new Uint8Array(S.analyser.frequencyBinCount);
    const wave = new Uint8Array(S.analyser.fftSize);
    const draw = () => {
      S.vizRaf = requestAnimationFrame(draw);
      ctx.clearRect(0, 0, cv.width, cv.height);
      const W = cv.width, H = cv.height;
      if (S.vizMode === "wave") {
        S.analyser.getByteTimeDomainData(wave);
        ctx.lineWidth = 3;
        ctx.strokeStyle = "#38bdf8";
        ctx.beginPath();
        const sw = W / wave.length;
        for (let i = 0; i < wave.length; i++) {
          const y = (wave[i] / 255) * H;
          if (i === 0) ctx.moveTo(0, y);
          else ctx.lineTo(i * sw, y);
        }
        ctx.stroke();
      } else if (S.vizMode === "circle") {
        S.analyser.getByteFrequencyData(freq);
        const cx = W / 2, cy = H / 2, r = 56;
        ctx.beginPath();
        ctx.arc(cx, cy, r - 6, 0, Math.PI * 2);
        ctx.strokeStyle = "rgba(56,189,248,0.28)";
        ctx.lineWidth = 2;
        ctx.stroke();
        const n = 48;
        for (let i = 0; i < n; i++) {
          const ang = (i / n) * Math.PI * 2 - Math.PI / 2;
          const amp = (freq[i % freq.length] / 255) * 62;
          const x1 = cx + Math.cos(ang) * r, y1 = cy + Math.sin(ang) * r;
          const x2 = cx + Math.cos(ang) * (r + amp), y2 = cy + Math.sin(ang) * (r + amp);
          ctx.strokeStyle = `hsl(${195 + (i / n) * 45}, 90%, 62%)`;
          ctx.lineWidth = 4;
          ctx.beginPath();
          ctx.moveTo(x1, y1);
          ctx.lineTo(x2, y2);
          ctx.stroke();
        }
      } else {
        S.analyser.getByteFrequencyData(freq);
        const bw = W / freq.length;
        for (let i = 0; i < freq.length; i++) {
          const h = (freq[i] / 255) * (H - 22);
          const g = ctx.createLinearGradient(0, H, 0, H - h);
          g.addColorStop(0, "#2563eb");
          g.addColorStop(1, "#38bdf8");
          ctx.fillStyle = g;
          ctx.fillRect(i * bw + 1, H - h, bw - 3, h);
        }
      }
    };
    draw();
  } catch {}
}

function wireTime(el) {
  el.addEventListener("timeupdate", () => {
    if (!el.duration) return;
    if (S.abA != null && S.abB != null && el.currentTime >= S.abB) {
      el.currentTime = S.abA;
    }
    $("curTime").textContent = fmtTime(el.currentTime);
    $("durTime").textContent = fmtTime(el.duration);
    $("seekBar").value = Math.round((el.currentTime / el.duration) * 1000);
    if (S.curItem && Math.floor(el.currentTime) % 3 === 0) saveResume(S.curItem.path, el.currentTime, el.duration);
  });
  el.addEventListener("ended", () => { if (!S.loop) nextItem(); });
}
wireTime($("videoEl"));
wireTime($("audioEl"));
$("videoEl").addEventListener("error", () => {
  if (!S.transcode && S.curItem?.kind === "video") {
    toast("Codec needs FFmpeg — transcoding live…");
    openItem(S.curItem, S.curIdx, true);
  }
});

// Photo zoom/pan
$("stageBody").addEventListener("wheel", (e) => {
  if (S.curItem?.kind !== "image") return;
  e.preventDefault();
  const delta = e.deltaY < 0 ? 1.15 : 0.87;
  S.zoom = Math.max(0.4, Math.min(6, S.zoom * delta));
  applyImgTransform();
}, { passive: false });
$("imageEl").addEventListener("mousedown", (e) => {
  S.dragging = true;
  S.dragStartX = e.clientX - S.panX;
  S.dragStartY = e.clientY - S.panY;
});
window.addEventListener("mousemove", (e) => {
  if (!S.dragging) return;
  S.panX = e.clientX - S.dragStartX;
  S.panY = e.clientY - S.dragStartY;
  applyImgTransform();
});
window.addEventListener("mouseup", () => { S.dragging = false; });

async function toggleFav(it) {
  const r = await (await fetch("/api/fav", { method: "POST", body: JSON.stringify({ path: it.path }) })).json();
  it.fav = r.fav;
  toast(r.fav ? "Added to Favorites" : "Removed from Favorites");
}

// Wire controls
document.querySelectorAll("#navFilters .nav-item").forEach((b) =>
  b.addEventListener("click", () => {
    document.querySelectorAll("#navFilters .nav-item").forEach((x) => x.classList.remove("active"));
    b.classList.add("active");
    S.kind = b.dataset.kind;
    loadLibrary(true);
  })
);
$("sortSelect").addEventListener("change", (e) => { S.sort = e.target.value; loadLibrary(true); });
$("searchInput").addEventListener("input", (e) => {
  S.query = e.target.value;
  $("btnClearSearch").classList.toggle("hidden", !S.query);
  loadLibrary(true);
});
$("btnClearSearch").addEventListener("click", () => {
  $("searchInput").value = "";
  S.query = "";
  $("btnClearSearch").classList.add("hidden");
  loadLibrary(true);
});
$("btnViewMode").addEventListener("click", () => {
  S.view = S.view === "grid" ? "list" : "grid";
  $("btnViewMode").textContent = S.view === "grid" ? "List" : "Grid";
  renderLibrary();
});
$("btnLoadMore").addEventListener("click", () => { S.shownLimit += PAGE_SIZE; renderLibrary(); });

// Infinite scroll via IntersectionObserver (browse ALL 4,400+ files smoothly, low RAM with content-visibility:auto)
if ("IntersectionObserver" in window) {
  const io = new IntersectionObserver((entries) => {
    if (entries.some((e) => e.isIntersecting) && S.items.length > S.shownLimit) {
      S.shownLimit += PAGE_SIZE;
      renderLibrary();
    }
  }, { root: $("libraryWrap"), rootMargin: "320px" });
  io.observe($("loadMoreWrap"));
}
$("btnRescan").addEventListener("click", async () => {
  const r = await (await fetch("/api/scan")).json();
  toast(`Scanned ${r.count} files in ${r.scanMs} ms`);
  loadLibrary(true);
});

$("btnQueueToggle").addEventListener("click", () => { renderQueue(); $("queueDrawer").classList.toggle("hidden"); });
$("btnQueueClose").addEventListener("click", () => $("queueDrawer").classList.add("hidden"));
$("btnQueueClear").addEventListener("click", () => { S.queue = []; $("queueCount").textContent = 0; renderQueue(); });

$("btnPlay").addEventListener("click", togglePlay);
$("btnPrev").addEventListener("click", prevItem);
$("btnNext").addEventListener("click", nextItem);
$("btnBack5").addEventListener("click", () => {
  const m = activeMedia();
  if (m) { m.currentTime = Math.max(0, m.currentTime - 5); showOSD(`-5 sec  |  ${fmtTime(m.currentTime)} / ${fmtTime(m.duration)}`); }
});
$("btnFwd5").addEventListener("click", () => {
  const m = activeMedia();
  if (m) { m.currentTime = Math.min(m.duration || 0, m.currentTime + 5); showOSD(`+5 sec  |  ${fmtTime(m.currentTime)} / ${fmtTime(m.duration)}`); }
});
$("btnSidePrev").addEventListener("click", prevItem);
$("btnSideNext").addEventListener("click", nextItem);

// Visualizer style switcher
document.querySelectorAll("#vizSwitch .chip-viz").forEach((b) =>
  b.addEventListener("click", () => {
    document.querySelectorAll("#vizSwitch .chip-viz").forEach((x) => x.classList.remove("active"));
    b.classList.add("active");
    S.vizMode = b.dataset.viz;
  })
);

// Picture & Sound panel (E)
$("btnAdjust").addEventListener("click", () => $("adjustPanel").classList.toggle("hidden"));
["adjBright", "adjContrast", "adjSat", "adjWarm"].forEach((id) =>
  $(id).addEventListener("input", (e) => { S[id] = Number(e.target.value); applyFilters(); })
);
$("btnAdjReset").addEventListener("click", () => {
  S.adjBright = 1; S.adjContrast = 1; S.adjSat = 1; S.adjWarm = 0;
  $("adjBright").value = 1; $("adjContrast").value = 1; $("adjSat").value = 1; $("adjWarm").value = 0;
  applyFilters();
});

$("btnMirror").addEventListener("click", () => {
  S.mirror = !S.mirror;
  $("btnMirror").classList.toggle("active", S.mirror);
  applyImgTransform();
});

// Save A-B clip via FFmpeg stream copy
$("btnSaveClip").addEventListener("click", async () => {
  const m = activeMedia();
  if (!S.curItem || !m) return;
  if (S.abA == null || S.abB == null || S.abB <= S.abA) {
    return toast("Set A and B markers first (press A then B)");
  }
  toast("Exporting clip via FFmpeg…");
  const r = await (await fetch("/api/clip", {
    method: "POST",
    body: JSON.stringify({ path: S.curItem.path, start: String(S.abA), end: String(S.abB) }),
  })).json();
  if (r.ok) {
    toast(`Saved clip: ${r.path.split("\\").pop()}`);
    loadLibrary(false);
  } else {
    toast(r.error || "Clip export failed");
  }
});

// Seek-bar hover timestamp tooltip
$("seekTrack").addEventListener("mousemove", (e) => {
  const m = activeMedia();
  if (!m || !m.duration) return;
  const rect = e.currentTarget.getBoundingClientRect();
  const pct = Math.max(0, Math.min(1, (e.clientX - rect.left) / rect.width));
  const tip = $("seekTip");
  tip.textContent = fmtTime(pct * m.duration);
  tip.style.left = `${pct * 100}%`;
  tip.classList.remove("hidden");
});
$("seekTrack").addEventListener("mouseleave", () => $("seekTip").classList.add("hidden"));

// Double-click image toggles Fit vs zoomed 1:1
$("imageEl").addEventListener("dblclick", () => {
  if (S.zoom !== 1) { S.zoom = 1; S.panX = 0; S.panY = 0; }
  else { S.zoom = 2; }
  applyImgTransform();
});
$("btnFrameBack").addEventListener("click", () => { const v = $("videoEl"); v.pause(); v.currentTime = Math.max(0, v.currentTime - 1 / 30); });
$("btnFrameFwd").addEventListener("click", () => { const v = $("videoEl"); v.pause(); v.currentTime += 1 / 30; });
$("btnAB").addEventListener("click", cycleAB);
$("seekBar").addEventListener("input", (e) => {
  const m = activeMedia();
  if (m && m.duration) m.currentTime = (Number(e.target.value) / 1000) * m.duration;
});
$("speedSel").addEventListener("change", (e) => {
  const v = Number(e.target.value);
  $("videoEl").playbackRate = v;
  $("audioEl").playbackRate = v;
});
$("volBar").addEventListener("input", (e) => {
  const v = Number(e.target.value);
  $("videoEl").volume = v;
  $("audioEl").volume = v;
});
$("btnMute").addEventListener("click", () => {
  const m = activeMedia();
  if (!m) return;
  m.muted = !m.muted;
  $("btnMute").textContent = m.muted ? "🔇" : "🔊";
});
$("btnLoop").addEventListener("click", () => {
  S.loop = !S.loop;
  $("videoEl").loop = S.loop;
  $("audioEl").loop = S.loop;
  $("btnLoop").classList.toggle("active", S.loop);
});
$("btnShuffle").addEventListener("click", () => {
  S.shuffle = !S.shuffle;
  $("btnShuffle").classList.toggle("active", S.shuffle);
});
$("btnPiP").addEventListener("click", async () => {
  try {
    if (document.pictureInPictureElement) await document.exitPictureInPicture();
    else await $("videoEl").requestPictureInPicture();
  } catch {}
});
$("btnFull").addEventListener("click", () => {
  if (!document.fullscreenElement) $("stage").requestFullscreen().catch(() => {});
  else document.exitFullscreen().catch(() => {});
});
$("btnCloseStage").addEventListener("click", closeStage);
$("btnShot").addEventListener("click", screenshot);
$("btnRotate").addEventListener("click", () => { S.rotation = (S.rotation + 90) % 360; applyImgTransform(); });
$("btnZoomReset").addEventListener("click", () => { S.zoom = 1; S.panX = 0; S.panY = 0; applyImgTransform(); });
$("btnFit").addEventListener("click", () => {
  S.cover = !S.cover;
  $("videoEl").classList.toggle("cover", S.cover);
  $("imageEl").classList.toggle("cover", S.cover);
  $("btnFit").textContent = S.cover ? "Cover" : "Fit";
});
$("btnTranscode").addEventListener("click", () => openItem(S.curItem, S.curIdx, !S.transcode));
$("btnFav").addEventListener("click", async () => {
  if (!S.curItem) return;
  await toggleFav(S.curItem);
  $("btnFav").textContent = S.curItem.fav ? "♥" : "♡";
  renderLibrary();
});
$("btnReveal").addEventListener("click", () => {
  if (S.curItem) fetch("/api/reveal", { method: "POST", body: JSON.stringify({ path: S.curItem.path }) });
});
$("btnTrash").addEventListener("click", async () => {
  if (!S.curItem || !confirm(`Move "${S.curItem.name}" to Recycle Bin?`)) return;
  const r = await (await fetch("/api/delete", { method: "POST", body: JSON.stringify({ path: S.curItem.path }) })).json();
  if (r.ok) { toast("Moved to Recycle Bin"); closeStage(); loadLibrary(false); }
  else toast(r.error || "Failed");
});

// Folders modal
function renderRoots() {
  $("rootsList").innerHTML = S.roots.map((r) => `
    <div class="root-row">
      <span>${esc(r)}</span>
      <button class="btn btn-sm btn-danger" data-rm="${esc(r)}">Remove</button>
    </div>
  `).join("");
  $("rootsList").querySelectorAll("[data-rm]").forEach((b) =>
    b.addEventListener("click", async () => {
      await fetch("/api/roots/remove", { method: "POST", body: JSON.stringify({ path: b.dataset.rm }) });
      await loadLibrary(true);
      renderRoots();
    })
  );
}
$("btnFolders").addEventListener("click", () => { renderRoots(); $("foldersModal").classList.remove("hidden"); });
$("btnFoldersClose").addEventListener("click", () => $("foldersModal").classList.add("hidden"));
$("foldersBackdrop").addEventListener("click", () => $("foldersModal").classList.add("hidden"));
$("btnAddRoot").addEventListener("click", async () => {
  const p = $("newRootInput").value.trim();
  if (!p) return;
  const r = await (await fetch("/api/roots/add", { method: "POST", body: JSON.stringify({ path: p }) })).json();
  if (r.ok) { $("newRootInput").value = ""; toast(`Indexed ${r.count} files in ${r.scanMs} ms`); await loadLibrary(true); renderRoots(); }
  else toast(r.error || "Invalid folder");
});

$("btnShortcuts").addEventListener("click", () => $("shortcutsModal").classList.remove("hidden"));
$("btnShortcutsClose").addEventListener("click", () => $("shortcutsModal").classList.add("hidden"));
$("shortcutsBackdrop").addEventListener("click", () => $("shortcutsModal").classList.add("hidden"));

// Online URL / yt-dlp modal
$("btnOnline").addEventListener("click", () => { $("urlModal").classList.remove("hidden"); $("ytUrlInput").focus(); });
$("btnUrlClose").addEventListener("click", () => $("urlModal").classList.add("hidden"));
$("urlBackdrop").addEventListener("click", () => $("urlModal").classList.add("hidden"));

$("btnYtPlay").addEventListener("click", async () => {
  const url = $("ytUrlInput").value.trim();
  if (!url) return;
  $("ytStatus").textContent = "Resolving stream with yt-dlp…";
  const r = await (await fetch("/api/ytdlp/resolve", { method: "POST", body: JSON.stringify({ url }) })).json();
  if (r.ok) {
    $("urlModal").classList.add("hidden");
    $("ytStatus").textContent = "Stream resolved.";
    openItem({ path: url, name: r.title || "Online Video", ext: "mp4", kind: "video", size: 0, mtime: 0, fav: false, remoteUrl: r.url }, -1);
  } else {
    $("ytStatus").textContent = r.error || "Could not resolve stream";
  }
});

async function runYtDownload(mode) {
  const url = $("ytUrlInput").value.trim();
  if (!url) return;
  $("ytStatus").textContent = mode === "audio" ? "Downloading MP3 with yt-dlp…" : "Downloading MP4 with yt-dlp…";
  const r = await (await fetch("/api/ytdlp/download", { method: "POST", body: JSON.stringify({ url, mode }) })).json();
  if (r.ok) {
    $("ytStatus").textContent = `Saved to ${r.dir}`;
    toast(`Downloaded to ${r.dir}`);
    loadLibrary(true);
  } else {
    $("ytStatus").textContent = r.error || "Download failed";
  }
}
$("btnYtDlVideo").addEventListener("click", () => runYtDownload("video"));
$("btnYtDlAudio").addEventListener("click", () => runYtDownload("audio"));

document.addEventListener("keydown", (e) => {
  if (e.target.tagName === "INPUT" || e.target.tagName === "SELECT") {
    if (e.key === "Escape") e.target.blur();
    return;
  }
  const k = e.key.toLowerCase();
  if (e.key === "/") { e.preventDefault(); $("searchInput").focus(); return; }
  if (e.key === "?") { $("shortcutsModal").classList.toggle("hidden"); return; }
  if (k === "q") { $("btnQueueToggle").click(); return; }
  if ($("stage").classList.contains("hidden")) return;

  const m = activeMedia();
  if (e.key === "Escape") closeStage();
  else if (e.key === " ") { e.preventDefault(); togglePlay(); }
  else if (e.key === "ArrowLeft" && m) { m.currentTime = Math.max(0, m.currentTime - 5); showOSD(`-5 sec  |  ${fmtTime(m.currentTime)} / ${fmtTime(m.duration)}`); }
  else if (e.key === "ArrowRight" && m) { m.currentTime = Math.min(m.duration || 0, m.currentTime + 5); showOSD(`+5 sec  |  ${fmtTime(m.currentTime)} / ${fmtTime(m.duration)}`); }
  else if (k === "e") $("adjustPanel").classList.toggle("hidden");
  else if (e.key === "," && m) { m.pause(); m.currentTime = Math.max(0, m.currentTime - 1 / 30); }
  else if (e.key === "." && m) { m.pause(); m.currentTime += 1 / 30; }
  else if (e.key === "[") prevItem();
  else if (e.key === "]") nextItem();
  else if (k === "a" && m) { S.abA = m.currentTime; toast(`A: ${fmtTime(S.abA)}`); updateABBand(); }
  else if (k === "b" && m) { if (S.abA != null) { S.abB = m.currentTime; toast(`A–B: ${fmtTime(S.abA)}–${fmtTime(S.abB)}`); updateABBand(); } }
  else if (k === "m" && m) { m.muted = !m.muted; $("btnMute").textContent = m.muted ? "🔇" : "🔊"; }
  else if (k === "l") $("btnLoop").click();
  else if (k === "f") $("btnFull").click();
  else if (k === "p") $("btnPiP").click();
  else if (k === "s") screenshot();
  else if (k === "r") $("btnRotate").click();
  else if (k === "h") $("btnFav").click();
  else if (e.key === "ArrowUp" && m) { const nv = Math.min(1, m.volume + 0.05); m.volume = nv; $("volBar").value = nv; }
  else if (e.key === "ArrowDown" && m) { const nv = Math.max(0, m.volume - 0.05); m.volume = nv; $("volBar").value = nv; }
});

// Boot + ?open= support
loadLibrary(true).then(() => {
  const openParam = new URLSearchParams(location.search).get("open");
  if (!openParam) return;
  const idx = S.items.findIndex((i) => i.path.toLowerCase() === openParam.toLowerCase());
  if (idx >= 0) return openItem(S.items[idx], idx);
  const ext = (openParam.split(".").pop() || "").toLowerCase();
  const kind = ["png","jpg","jpeg","webp","gif","bmp","svg","avif","ico","tif","tiff"].includes(ext)
    ? "image"
    : ["mp3","wav","flac","ogg","m4a","aac","opus","wma"].includes(ext) ? "audio" : "video";
  openItem({ path: openParam, name: openParam.split("\\").pop(), ext, kind, size: 0, mtime: 0, fav: false }, -1);
});
