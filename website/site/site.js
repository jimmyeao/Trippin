// Point download buttons at the latest release assets (falls back to the releases page).
fetch("https://api.github.com/repos/jimmyeao/Trippin/releases/latest").then(r=>r.ok?r.json():null).then(j=>{
  if(!j) return;
  const f=re=>(j.assets||[]).find(a=>re.test(a.name));
  const set=(sel,a)=>{ if(a) document.querySelectorAll(sel).forEach(e=>e.href=a.browser_download_url) };
  set(".dl-win",f(/^Trippin-Setup-.*\.exe$/i)); set(".dl-mac",f(/^Trippin-macOS-.*\.pkg$/i)); set(".dl-mac-zip",f(/^Trippin-macOS-.*\.zip$/i));
  set(".dl-agent-win",f(/^TrippinAgent-Windows-.*\.zip$/i)); set(".dl-agent-mac",f(/^TrippinAgent-macOS-.*\.zip$/i));
  const v=j.tag_name.replace(/^v/,""), d=new Date(j.published_at).toLocaleDateString(undefined,{year:"numeric",month:"short",day:"numeric"});
  document.querySelectorAll(".ver").forEach(e=>e.textContent="Version "+v+" · "+d);
}).catch(()=>{});
document.getElementById("yr").textContent=new Date().getFullYear();
const io=new IntersectionObserver(es=>es.forEach(e=>{if(e.isIntersecting){e.target.classList.add("in");io.unobserve(e.target)}}),{threshold:.12});
document.querySelectorAll(".reveal").forEach(el=>io.observe(el));
// Ambient videos may play in view. The film and gallery only play on request.
const reduceMotion = matchMedia("(prefers-reduced-motion: reduce)");
const reel = document.querySelector(".reel-bg video");
const visible = new Set();
let stopped = reduceMotion.matches || Boolean(navigator.connection?.saveData);
let screening = false;

function syncVideos() {
  for (const video of document.querySelectorAll("video:not(dialog video)")) {
    const allowed = video === reel ? !stopped : !reduceMotion.matches;
    if (!allowed || !visible.has(video) || document.hidden || screening) {
      video.pause();
      continue;
    }
    if (video.dataset.src && !video.src) video.src = video.dataset.src;
    video.play().catch(() => {});
  }
}

const visibility = new IntersectionObserver(entries => {
  for (const e of entries) {
    if (e.intersectionRatio >= 0.25) visible.add(e.target);
    else visible.delete(e.target);
  }
  syncVideos();
}, {threshold: 0.25});
document.querySelectorAll("video").forEach(v => visibility.observe(v));
document.addEventListener("visibilitychange", syncVideos);
reduceMotion.addEventListener("change", () => {
  stopped = reduceMotion.matches || Boolean(navigator.connection?.saveData);
  syncVideos();
});

if (reel) {
  const tag = document.querySelector(".reel-tag");
  const label = document.getElementById("reel-scene");
  const toggle = tag.querySelector("button");
  function updateButton() {
    toggle.classList.toggle("paused", reel.paused);
    toggle.setAttribute("aria-label", (reel.paused ? "Play" : "Pause") + " background video");
  }
  toggle.addEventListener("click", () => {
    stopped = !reel.paused;
    syncVideos();
  });
  reel.addEventListener("play", updateButton);
  reel.addEventListener("pause", updateButton);
  updateButton();
  tag.hidden = false;
  fetch("img/reel.json?v=038").then(r => r.json()).then(({cuts}) => {
    const update = () => {
      let title = cuts[0][1];
      for (const [start, name] of cuts) {
        if (start > reel.currentTime) break;
        title = name;
      }
      if (label.textContent !== title) label.textContent = title;
    };
    reel.addEventListener("timeupdate", update);
    update();
  }).catch(() => { label.hidden = true; });
}

const filters = document.querySelector(".filters");
if (filters) {
  const scenes = [...document.querySelectorAll(".scene")];
  const groups = new Set(scenes.map(scene => scene.dataset.group));
  for (const name of ["All", ...groups]) {
    const button = document.createElement("button");
    button.type = "button";
    button.className = "btn";
    button.textContent = name;
    button.setAttribute("aria-pressed", name === "All");
    button.addEventListener("click", () => {
      for (const item of filters.children) item.setAttribute("aria-pressed", item === button);
      for (const scene of scenes) scene.hidden = name !== "All" && scene.dataset.group !== name;
    });
    filters.append(button);
  }
  filters.hidden = false;
}

// Keep ordinary video links usable without JavaScript or dialog support.
if (window.HTMLDialogElement && document.querySelector("[data-watch]")) {
  const dialog = document.createElement("dialog");
  dialog.className = "screening";
  dialog.setAttribute("aria-labelledby", "film-title");
  dialog.innerHTML = '<header><h2 id="film-title"></h2><button type="button" aria-label="Close video">×</button></header>';
  document.body.append(dialog);
  dialog.querySelector("button").onclick = () => dialog.close();
  dialog.onclick = e => { if (e.target === dialog) dialog.close(); };
  dialog.onclose = () => {
    const video = dialog.querySelector("video");
    video.pause();
    video.removeAttribute("src");
    video.load();
    video.remove();
    screening = false;
    syncVideos();
  };
  for (const link of document.querySelectorAll("[data-watch]")) {
    link.addEventListener("click", e => {
      if (e.metaKey || e.ctrlKey || e.shiftKey || e.altKey) return;
      e.preventDefault();
      screening = true;
      syncVideos();
      const film = link.dataset.watch === "film";
      const video = document.createElement("video");
      video.controls = video.playsInline = true;
      video.loop = video.muted = !film;
      video.poster = film ? "img/showcase/blade-field.webp" : link.querySelector("img").src;
      dialog.querySelector("h2").textContent = film ? "Trippin · Launch film" : link.querySelector(".scene-name").textContent;
      if (film) {
        const track = document.createElement("track");
        Object.assign(track, {kind:"captions", label:"English", srclang:"en", src:"img/launch.vtt"});
        video.append(track);
      } else {
        video.setAttribute("aria-label", link.querySelector("img").alt);
      }
      video.src = link.href;
      dialog.append(video);
      dialog.showModal();
      video.play().catch(() => {});
    });
  }
}
// Click a screenshot to enlarge it; click it again for 1:1 pixels (scroll to pan). Esc or a click outside closes.
(function(){
  const sel=".frame img,.tablet img,.phones .phone img,.gal img";
  let ov=null;
  const close=()=>{ if(ov){ ov.remove(); ov=null; document.documentElement.style.overflow=""; } };
  const open=im=>{
    ov=document.createElement("div"); ov.className="lightbox";
    const big=document.createElement("img"); big.src=im.currentSrc||im.src; big.alt=im.alt||"";
    const hint=document.createElement("div"); hint.className="hint"; hint.textContent="Click the image for full size · Esc to close";
    ov.append(big,hint);
    ov.addEventListener("click",e=>{ if(e.target===big){ ov.classList.toggle("full"); } else close(); });
    document.body.append(ov); document.documentElement.style.overflow="hidden";
  };
  document.addEventListener("keydown",e=>{ if(e.key==="Escape") close(); });
  document.addEventListener("click",e=>{ const im=e.target.closest&&e.target.closest(sel); if(im&&im.tagName==="IMG"&&!ov) open(im); });
})();
