/* ============================================================
   Écho — logique de l'application
   ============================================================ */

const { invoke, convertFileSrc } = window.__TAURI__.core;
const { open: openDialog, save: saveDialog } = window.__TAURI__.dialog;
const { listen } = window.__TAURI__.event;

const ROW_HEIGHT = 52;

const state = {
  settings: null,
  folders: [],
  foldersMissing: [],
  tracks: [],
  formats: [],
  cacheBytes: 0,
  view: "home",
  queue: [],
  queueIndex: -1,
  search: "",
  tvSearch: "",
  sort: "title",
  allSort: "recent",
  libView: "grid",
  homeFilter: "all",
  setSearch: "",
  plSearch: "",
  plSort: "custom",
  rpTab: "file",
  tvAlbum: null,
  seeking: false,
  resuming: null,
  shuffle: false,
  repeat: "off",
  listOrder: [],
  /// Écoutes et favoris (playlists automatiques), gardés par le cœur.
  stats: { plays: {}, favorites: [] },
  playlists: [],
  playlistOpen: null,
  /// Bibliothèque : onglet (morceaux, albums, artistes), page ouverte et tris.
  libTab: "songs",
  libOpen: null,
  albumSort: "name",
  artistSort: "name",
};

const el = (id) => document.getElementById(id);

/* ---------------- petits outils ---------------- */

function normalize(text) {
  return (text || "")
    .toLowerCase()
    .normalize("NFD")
    .replace(/[\u0300-\u036f]/g, "");
}

function formatTime(ms) {
  if (!ms || ms < 0) return "0:00";
  const total = Math.floor(ms / 1000);
  const h = Math.floor(total / 3600);
  const m = Math.floor((total % 3600) / 60);
  const s = total % 60;
  const ss = String(s).padStart(2, "0");
  if (h > 0) return `${h}:${String(m).padStart(2, "0")}:${ss}`;
  return `${m}:${ss}`;
}

function hueFor(text) {
  let h = 0;
  for (let i = 0; i < text.length; i++) h = (h * 31 + text.charCodeAt(i)) % 360;
  return h;
}

const escapeHtml = EchoLogic.escapeHtml;

/// Table id → morceau, refaite à chaque nouvelle bibliothèque.
let trackIndex = new Map();
function trackById(id) {
  return trackIndex.get(id) || null;
}

/// Tri « à la française », réutilisé : bien plus rapide que localeCompare à chaque comparaison.
const COLLATOR = new Intl.Collator("fr", { sensitivity: "base" });

/// Texte de recherche d'un morceau, préparé une fois (sans accents, en minuscules).
function searchKey(track) {
  if (track._q === undefined) track._q = normalize(`${track.title}\u0001${track.artist}\u0001${track.album}`);
  return track._q;
}
function currentId() {
  return state.queue[state.queueIndex] || null;
}
function currentTrack() {
  return trackById(currentId());
}
/// Fichier sans son : vidéo seule. Les noms en « .f616.webm » sont des morceaux
/// intermédiaires de yt-dlp (image et son téléchargés à part, jamais assemblés).
function silentReason(track) {
  return /\.f\d+\.[a-z0-9]+$/i.test(track.path || "")
    ? "Téléchargement incomplet : ce fichier n'est que l'image du clip, le son n'a jamais été ajouté. Retélécharge-le."
    : "Vidéo sans piste son : le fichier ne contient que l'image.";
}

function muteBadge(track, cls = "badge mute-badge") {
  return `<span class="${cls}" title="${escapeHtml(silentReason(track))}">${/\.f\d+\./i.test(track.path || "") ? "incomplet" : "muet"}</span>`;
}

/// Monte ou baisse le volume (en points de pourcentage) et le montre brièvement.
function nudgeVolume(delta) {
  const v = Math.min(100, Math.max(0, Math.round((state.settings.volume + delta) / 5) * 5));
  if (Sound.muted && delta > 0) Sound.setMuted(false);
  Sound.setVolume(v / 100);
  saveSettings({ volume: v }, { refresh: false });
  const slider = el("volume");
  if (slider) {
    slider.value = String(v);
    slider.style.setProperty("--p", `${v}%`);
  }
  refreshToggles();
  toast(`Volume : ${v} %`);
}

/// Déplace la lecture, bornée au morceau. Durée encore inconnue (MP3 sans durée dans
/// ses tags) : seul le début borne, sinon la lecture repartirait de 0:00.
function seekTo(seconds) {
  const media = mediaEl();
  const end = isFinite(media.duration) && media.duration > 0 ? media.duration : Infinity;
  media.currentTime = Math.min(end, Math.max(0, seconds));
}

function audioTracks() {
  return state.tracks;
}

function mediaEl() {
  return audio;
}

/* ---------------- icônes écrites dans le HTML ---------------- */

function applyIcons(root = document) {
  root.querySelectorAll("[data-icon]").forEach((node) => {
    const name = node.dataset.icon;
    if (!ICONS[name]) return;
    node.innerHTML = ICONS[name];
    const size = node.dataset.size;
    if (size) {
      node.style.width = `${size}px`;
      node.style.height = `${size}px`;
    }
    node.classList.add("ic");
  });
}

/* ---------------- pochettes ---------------- */

/// Adresse (protocole d'asset) de chaque pochette déjà connue. Le navigateur gère
/// lui-même le cache des images : rien n'est recopié en mémoire ici.
const coverUrls = new Map();
/// Vignette de 128 px de chaque pochette, pour les petits affichages (listes, mini-lecteur).
const thumbUrls = new Map();
const coverPending = new Map();

function rememberCover(id, paths) {
  coverUrls.set(id, paths ? convertFileSrc(paths.full) : null);
  if (paths && paths.thumb) thumbUrls.set(id, convertFileSrc(paths.thumb));
}

/// Petit affichage : la vignette suffit, l'image entière y serait décodée pour rien.
/// La plus grande dimension compte : une tranche haute et étroite a besoin de l'image entière.
function isSmallCover(node) {
  if (node.classList.contains("thumb")) return true;
  if (!node.dataset.coverSize) {
    const size = Math.max(node.offsetWidth, node.offsetHeight);
    if (!size) return false;
    node.dataset.coverSize = size * (window.devicePixelRatio || 1) <= 128 ? "s" : "l";
  }
  return node.dataset.coverSize === "s";
}

function coverSrc(id) {
  if (coverUrls.has(id)) return Promise.resolve(coverUrls.get(id));
  if (!coverPending.has(id)) {
    const request = invoke("get_cover_path", { id })
      .then((paths) => {
        rememberCover(id, paths);
        return coverUrls.get(id);
      })
      .catch(() => {
        // Adresse introuvable : la pochette est traitée comme absente (dégradé), pas en attente.
        rememberCover(id, null);
        return null;
      })
      .finally(() => coverPending.delete(id));
    coverPending.set(id, request);
  }
  return coverPending.get(id);
}

/// Pose la pochette (ou un dégradé) sur un élément, sans toucher à sa taille.
/// Sans pochette du tout, le dégradé porte le titre et l'artiste.
function paintCover(node, track, label = true) {
  const id = track && track.cover;
  const url = id ? (isSmallCover(node) && thumbUrls.get(id)) || coverUrls.get(id) : null;
  if (url) {
    node.style.background = `var(--cover-bg) url("${url}") center / cover no-repeat`;
    coverLabel(node, null);
    return;
  }
  // Pochette connue mais adresse pas encore arrivée : un fond neutre, pas le dégradé
  // « sans pochette » qui serait remplacé une fraction de seconde plus tard.
  if (id && !coverUrls.has(id)) {
    node.style.background = "var(--cover-bg)";
    coverLabel(node, null);
    return;
  }
  const hue = hueFor(track && track.id ? track.id : "x");
  node.style.background = `linear-gradient(140deg, hsl(${hue} 45% 30%), hsl(${(hue + 45) % 360} 45% 17%))`;
  coverLabel(node, label && track && !track.cover ? track : null);
}

/// Titre et artiste écrits sur une pochette vide (masqués sur les petites vignettes).
function coverLabel(node, track) {
  let label = node.querySelector(":scope > .cover-label");
  if (!track) {
    if (label) label.remove();
    return;
  }
  if (!label) {
    if (!node.dataset.positioned) {
      node.dataset.positioned = "1";
      if (getComputedStyle(node).position === "static") node.style.position = "relative";
    }
    label = document.createElement("span");
    label.className = "cover-label";
    label.setAttribute("aria-hidden", "true");
    label.append(document.createElement("b"), document.createElement("i"));
    node.appendChild(label);
  }
  label.firstChild.textContent = track.title || "Sans titre";
  label.lastChild.textContent = track.artist || "";
}

function noCover(node) {
  delete node.dataset.shown;
  delete node.dataset.coverOf;
  node.classList.add("no-cover");
  node.style.background = "";
  node.innerHTML = icon("note", 16);
}

/// `label` : faux pour une pochette d'album ou de playlist (le titre d'un morceau y tromperait).
function fillCover(node, track, label = true) {
  if (!node) return;
  if (!track || !state.settings.show_covers) {
    noCover(node);
    return;
  }
  // Déjà affichée telle quelle : la repeindre la ferait clignoter.
  // La vignette compte pour les petits affichages : quand elle arrive, elle remplace l'image entière.
  const thumb = node.classList.contains("thumb") || node.dataset.coverSize === "s" ? thumbUrls.has(track.cover) : 0;
  const shown = `${track.id}|${track.cover || ""}|${coverUrls.has(track.cover) ? 1 : 0}|${thumb ? 1 : 0}|${label}`;
  if (node.dataset.shown === shown && !node.classList.contains("no-cover")) return;
  node.dataset.shown = shown;
  // Pour `repaintCovers` : quel morceau cet élément montre.
  node.dataset.coverOf = track.id;
  node.dataset.coverLabel = label ? "1" : "0";
  node.classList.remove("no-cover");
  node.innerHTML = "";
  // Les petites vignettes des listes restent sans texte : illisible, et redessiné au défilement.
  if (node.classList.contains("thumb") || isSmallCover(node)) label = false;
  paintCover(node, track, label);

  if (!track.cover || coverUrls.has(track.cover)) return;
  // La pochette est reconnue : on la pose dès que son adresse est prête.
  const wanted = track.cover;
  coverSrc(wanted).then(() => {
    // L'élément montre peut-être déjà un autre morceau : on ne le repeint que s'il
    // attend toujours celui-ci.
    if (node.dataset.shown === shown) fillCover(node, track, label);
  });
}

/// Des pochettes sont arrivées (adresses, images de clips) : seules les pochettes
/// affichées qui changent vraiment sont repeintes, rien n'est reconstruit.
function repaintCovers() {
  document.querySelectorAll("[data-cover-of]").forEach((node) => {
    const track = trackById(node.dataset.coverOf);
    if (track) fillCover(node, track, node.dataset.coverLabel === "1");
  });
}

/* ============================================================
   Réglages
   ============================================================ */

const PALETTES = [
  { id: "nuit", name: "Sable & orange", colors: ["#0b0a09", "#ff6b35", "#f3efe8"] },
  { id: "aurore", name: "Aurore", colors: ["#131011", "#fb7185", "#fbbf24"] },
  { id: "menthe", name: "Menthe", colors: ["#0a1211", "#34d399", "#22d3ee"] },
  { id: "prune", name: "Prune", colors: ["#0f0b14", "#a78bfa", "#f472b6"] },
];

const FONTS = [
  { id: "space", name: "Space Grotesk", desc: "Par défaut · singulière, un peu rétro" },
  { id: "sora", name: "Sora", desc: "Large et nette, très lisible" },
  { id: "outfit", name: "Outfit", desc: "Douce et neutre" },
];

const MODES = [
  { id: "normal", name: "Normale" },
  { id: "tv", name: "Mode TV" },
];

const FORMAT_NAMES = { autres: "Autres" };

const EQ_CHOICES = [
  { value: "flat", label: "Neutre" },
  { value: "bass", label: "Basses" },
  { value: "rap", label: "Rap" },
  { value: "vocal", label: "Voix" },
  { value: "treble", label: "Aigus" },
  { value: "acoustic", label: "Acoustique" },
];

function systemPrefersDark() {
  return window.matchMedia("(prefers-color-scheme: dark)").matches;
}

function resolvedTheme() {
  const t = state.settings.theme;
  if (t === "system") return systemPrefersDark() ? "dark" : "light";
  return t;
}

function applySettings() {
  const s = state.settings;
  const body = document.body;
  // Thème ou palette qui changent : tout bascule d'un coup, sans fondus décalés
  // (fonds instantanés, boutons en fondu : on verrait un éclair).
  if (body.dataset.theme !== resolvedTheme() || body.dataset.palette !== s.palette) {
    const root = document.documentElement;
    root.classList.add("switching");
    requestAnimationFrame(() => requestAnimationFrame(() => root.classList.remove("switching")));
  }
  body.dataset.theme = resolvedTheme();
  body.dataset.palette = s.palette;
  body.dataset.font = s.font;
  // Anciennes dispositions des réglages déjà enregistrés : la Compacte devient
  // le Mode TV, la Minimaliste disparaît au profit de la Normale.
  if (s.mode === "compact") s.mode = "tv";
  if (s.mode === "minimal") s.mode = "normal";
  body.dataset.mode = s.mode;
  body.dataset.anim = s.animations ? "on" : "off";
  body.dataset.visual = s.visualizer === "off" ? "off" : "on";
  syncSettingsNav();
  document.documentElement.dataset.text = s.text_size;
  body.style.setProperty("--radius", `${s.radius}px`);
  body.style.setProperty("--radius-soft", `${(s.radius * 0.83).toFixed(1)}px`);
  body.style.setProperty("--radius-md", `${(s.radius * 1.17).toFixed(1)}px`);
  body.style.setProperty("--radius-lg", `${(s.radius * 1.5).toFixed(1)}px`);
  Sound.configure(s);
  updateSoundBadge();
  const volume = el("volume");
  if (volume) {
    volume.value = String(s.volume);
    volume.style.setProperty("--p", `${s.volume}%`);
  }
  // Disposition ou visualiseur changés : la vidéo et le spectre suivent.
  if (typeof updateVisual === "function" && state.tracks) {
    visual.colors = null;
    updateVisual();
  }
}

let saveTimer = null;
function saveSettings(patch = {}, { refresh = true } = {}) {
  const modeChanged = patch.mode !== undefined && patch.mode !== state.settings.mode;
  Object.assign(state.settings, patch);
  applySettings();
  // Chaque disposition ne se dessine que quand elle est affichée.
  if (modeChanged) renderAll();
  clearTimeout(saveTimer);
  saveTimer = setTimeout(async () => {
    try {
      // Une bibliothèque ne revient que si elle a été relue (formats changés).
      const snap = await invoke("set_settings", { newSettings: state.settings });
      if (snap) applySnapshot(snap);
    } catch (err) {
      console.error("réglages non enregistrés", err);
    }
  }, 350);
  if (refresh) refreshSettingsPanel();
}

/* ---------------- fabrique de la page de réglages ---------------- */

function rowSwitch(label, desc, field, value, action = null, pending = false) {
  const attr = pending ? "" : action ? `data-action="${action}"` : `data-toggle="${field}"`;
  return `<div class="set-row">
    <div class="left">
      <div class="lab">${label}${pending ? ' <span class="badge">bientôt</span>' : ""}</div>
      <div class="desc">${desc}</div>
    </div>
    <div class="set-ctl"><button type="button" role="switch" aria-label="${label}" aria-checked="${value ? "true" : "false"}" class="switch${value ? " on" : ""}${pending ? " disabled" : ""}" ${attr}${pending ? " disabled" : ""}><i></i></button></div>
  </div>`;
}

function rowSeg(label, desc, field, options, value) {
  return `<div class="set-row">
    <div class="left"><div class="lab">${label}</div><div class="desc">${desc}</div></div>
    <div class="set-ctl"><span class="seg">${options
      .map((o) => `<button class="${String(o.value) === String(value) ? "on" : ""}" data-set="${field}" data-value="${o.value}">${o.label}</button>`)
      .join("")}</span></div>
  </div>`;
}

function rowButton(label, desc, buttons) {
  return `<div class="set-row">
    <div class="left"><div class="lab">${label}</div><div class="desc">${desc}</div></div>
    <div class="set-ctl">${buttons}</div>
  </div>`;
}

function sectionApparence() {
  const s = state.settings;
  const swatches = PALETTES.map(
    (p) => `<button class="swatch${s.palette === p.id ? " sel" : ""}" data-set="palette" data-value="${p.id}">
      ${s.palette === p.id ? `<span class="chk">${icon("check", 15)}</span>` : ""}
      <span class="dots">${p.colors.map((c) => `<i style="background:${c}"></i>`).join("")}</span>
      <span class="nm">${p.name}</span>
    </button>`
  ).join("");

  const fontcards = FONTS.map(
    (f) => `<button class="fontcard${s.font === f.id ? " sel" : ""}" data-set="font" data-value="${f.id}" data-font="${f.id}">
      <span class="radio">${s.font === f.id ? icon("check", 14) : ""}</span>
      <div class="fprev">Écho</div>
      <div class="fname">${f.name}</div>
      <div class="fdesc">${f.desc}</div>
    </button>`
  ).join("");

  const thumbs = MODES.map((m) => {
    const inner =
      m.id === "normal"
        ? `<div class="th-side"></div><div class="th-col"><div class="th-line long"></div><div class="th-line"></div><div class="th-line"></div><div class="th-bar"></div></div>`
        : `<div class="th-col center"><div class="th-sq"></div><div class="th-line mid"></div><div class="th-line short"></div><div class="th-thin"></div></div><div class="th-side"></div>`;
    return `<button class="mthumb${s.mode === m.id ? " sel" : ""}" data-set="mode" data-value="${m.id}">
      <div class="th">${inner}</div><div class="mname">${m.name}</div></button>`;
  }).join("");

  return `
  <section class="settings-section" id="set-apparence">
    <div class="set-sec-head"><span class="sec-ic">${icon("palette", 20)}</span><div><h2>Apparence</h2><p>Thème, couleurs, police et disposition de l'interface.</p></div></div>
    <div class="card">
      ${rowSeg("Couleurs de l'application", "Suivre le système ou forcer clair / sombre", "theme", [
        { value: "system", label: "Système" },
        { value: "light", label: "Clair" },
        { value: "dark", label: "Sombre" },
      ], s.theme)}
    </div>
    <div class="set-sub">Palette</div>
    <div class="swatches">${swatches}</div>
    <div class="set-sub">Police</div>
    <div class="fontcards">${fontcards}</div>
    <div class="set-sub">Disposition</div>
    <div class="mthumbs">${thumbs}</div>
    <div class="set-sub">Détails de l'affichage</div>
    <div class="card">
      ${rowSwitch("Animations", "Transitions douces à l'ouverture des vues", "animations", s.animations)}
      ${rowSwitch("Afficher les pochettes", "Sinon, une note remplace la pochette", "show_covers", s.show_covers)}
      <div class="set-row">
        <div class="left"><div class="lab">Coins arrondis</div><div class="desc">Forme des cartes et des pochettes</div></div>
        <div class="set-ctl"><span class="slider"><input type="range" min="0" max="20" value="${s.radius}" data-slider="radius" aria-label="Coins arrondis" /><span class="hint" id="radius-value">${s.radius} px</span></span></div>
      </div>
      ${rowSeg("Taille du texte", "S'applique à toute l'application", "text_size", [
        { value: "petit", label: "Petit" },
        { value: "normal", label: "Normal" },
        { value: "grand", label: "Grand" },
      ], s.text_size)}
    </div>
  </section>`;
}

function sectionLecture() {
  const s = state.settings;
  return `
  <section class="settings-section" id="set-lecture">
    <div class="set-sec-head"><span class="sec-ic">${icon("headphones", 20)}</span><div><h2>Lecture</h2><p>Reprise, répétition, fondu, son et contenus en ligne.</p></div></div>
    <div class="card">
      ${rowSwitch("Reprendre au dernier morceau", "À l'ouverture, la lecture repart où tu l'as laissée", "resume_last", s.resume_last)}
      ${rowSwitch("Mémoriser la position", "Même au milieu d'un titre", "remember_position", s.remember_position)}
      ${rowSwitch("Aléatoire au démarrage", "Commence en mode mélangé", "shuffle_default", s.shuffle_default)}
      ${rowSwitch("Passer au suivant en cas de problème", "Si un fichier est illisible, on continue", "next_on_error", s.next_on_error)}
      ${rowSeg("Répétition par défaut", "Ce que fait Écho à la fin d'un titre", "repeat_default", [
        { value: "off", label: "Aucune" },
        { value: "all", label: "La file" },
        { value: "one", label: "Un titre" },
      ], s.repeat_default)}
      <div class="set-row">
        <div class="left"><div class="lab">Saut avant / arrière</div><div class="desc">Durée des boutons et des flèches du clavier</div></div>
        <div class="set-ctl">${[5, 10, 30]
          .map((v) => `<button class="chip${s.skip_seconds === v ? " on" : ""}" data-set="skip_seconds" data-value="${v}">${v} s</button>`)
          .join("")}</div>
      </div>
      ${rowSeg("Fondu enchaîné", "Le titre suivant démarre en douceur pendant que l'autre s'éteint", "crossfade", [
        { value: 0, label: "Aucun" },
        { value: 3, label: "3 s" },
        { value: 6, label: "6 s" },
        { value: 10, label: "10 s" },
      ], s.crossfade)}
    </div>
    <div class="set-sub">Son</div>
    <div class="card">
      ${rowSwitch("Volume égal", "Rattrape les différences de niveau entre les morceaux, sans jamais saturer", "loudness", s.loudness)}
      ${rowButton("Vitesse et effets", "Vitesse, tonalité, « slowed + reverb », et le volume propre à un morceau. Aussi sur le bouton à côté des paroles.", `<button class="ghost-btn" data-action="sound">${icon("gauge", 15)} Régler</button>`)}
      ${rowSeg("Visualiseur", "Le son mis en image dans le Mode TV et derrière les paroles", "visualizer", [
        { value: "bars", label: "Barres" },
        { value: "wave", label: "Onde" },
        { value: "off", label: "Aucun" },
      ], s.visualizer)}
      <div class="set-row eq-row">
        <div class="left"><div class="lab">Égaliseur</div><div class="desc">Couleur du son, appliquée à tous les morceaux</div></div>
        <div class="set-ctl eq-ctl">${EQ_CHOICES.map(
          (o) => `<button class="chip${s.eq === o.value ? " on" : ""}" data-set="eq" data-value="${o.value}">${o.label}</button>`
        ).join("")}</div>
      </div>
    </div>
    <div class="set-sub">Paroles, pochettes et photos</div>
    <div class="card">
      ${rowSwitch("Chercher les paroles en ligne", "Sur LRCLIB, une base libre, quand le fichier n'en a pas. Seuls l'artiste, le titre et la durée sont envoyés.", "lyrics_online", s.lyrics_online)}
      ${rowSwitch("Chercher les pochettes en ligne", "Pour les morceaux sans pochette ou avec une image de clip : MusicBrainz et Cover Art Archive (bases libres), Deezer en secours. Seuls l'artiste, le titre et l'album sont envoyés. Une pochette choisie à la main n'est jamais remplacée.", "covers_online", s.covers_online)}
      ${rowSwitch("Photos des artistes en ligne", "Pour la vue Artistes : la photo de l'artiste sur Deezer, seulement si son nom correspond exactement. Seul le nom de l'artiste est envoyé.", "artist_photos", s.artist_photos)}
      ${rowSeg("Pochette préférée", "Auto : celle de l'album s'il est dans les tags du fichier, sinon celle du single", "covers_prefer", [
        { value: "auto", label: "Auto" },
        { value: "album", label: "Album" },
        { value: "single", label: "Single" },
      ], s.covers_prefer)}
    </div>
  </section>`;
}

function sectionBiblio() {
  const s = state.settings;
  const folders = state.folders.length
    ? state.folders
        .map(
          (f) => `<div class="path-row">
        <span class="path" title="${escapeHtml(f)}">${escapeHtml(f)}</span>
        <button class="icon-btn" data-remove-folder="${escapeHtml(f)}" title="Retirer">${icon("close", 15)}</button>
      </div>`
        )
        .join("")
    : `<div class="path-row"><span class="hint">Aucun dossier pour l'instant. Ajoute celui où tu ranges ta musique.</span></div>`;

  const formats = state.formats
    .map(
      (f) => `<button class="chip${s.formats.includes(f) ? " on" : ""}" data-set="formats" data-value="${f}">${FORMAT_NAMES[f] || f}</button>`
    )
    .join("");

  const mo = (state.cacheBytes / (1024 * 1024)).toFixed(1).replace(".", ",");
  return `
  <section class="settings-section" id="set-bibliotheque">
    <div class="set-sec-head"><span class="sec-ic">${icon("library", 20)}</span><div><h2>Bibliothèque</h2><p>Dossiers de musique, formats lus, doublons et cache.</p></div></div>
    <div class="card">
      ${folders}
      <div class="path-row">
        <button class="primary-btn" data-action="add-folder">${icon("plus", 15)} Ajouter un dossier</button>
        <span class="hint">Les fichiers sont lus sur place, rien n'est copié.</span>
      </div>
    </div>
    <div class="set-sub">Formats acceptés</div>
    <div class="card">
      <div class="set-row">
        <div class="left"><div class="lab">Extensions lues par la bibliothèque</div><div class="desc">Décoche ce que tu veux éviter de voir</div></div>
        <div class="set-ctl formats-ctl">${formats}</div>
      </div>
      ${rowSwitch("Actualiser au démarrage", "Vérifie la bibliothèque à chaque ouverture", "refresh_on_start", s.refresh_on_start)}
      ${rowSwitch("Ajouter les nouveaux morceaux automatiquement", "Un fichier ajouté, déplacé ou supprimé dans tes dossiers est pris en compte tout seul", "watch", s.watch)}
    </div>
    <div class="set-sub">Doublons</div>
    <div class="card">
      ${rowButton("Trouver les doublons", "Le même morceau en plusieurs fichiers (MP3 et FLAC, clip téléchargé deux fois…) : choisis lesquels masquer", `<button class="ghost-btn" data-action="duplicates">${icon("search", 15)} Chercher</button>`)}
    </div>
    <div class="set-sub">Pochettes en cache</div>
    <div class="card">
      ${rowButton("Cache (pochettes, son des clips)", `${mo} Mo sur le disque`, `<button class="ghost-btn" data-action="clear-cache">Vider</button>`)}
    </div>
    <div class="card" style="margin-top:10px">
      ${rowButton("Relire les dossiers", "Utile si tu viens d'ajouter des fichiers", `<button class="ghost-btn" data-action="rescan">${icon("refresh", 15)} Actualiser</button>`)}
    </div>
  </section>`;
}

function sectionSysteme() {
  const s = state.settings;
  return `
  <section class="settings-section" id="set-systeme">
    <div class="set-sec-head"><span class="sec-ic">${icon("settings", 20)}</span><div><h2>Système</h2><p>Touches média, démarrage, barre système, Discord et mises à jour.</p></div></div>
    <div class="card">
      ${rowSwitch("Touches média du clavier", "Les boutons lecture / suivant de ton clavier", "media_keys", s.media_keys)}
      ${rowSwitch("Démarrer avec la session", "Écho s'ouvre à l'allumage de l'ordinateur", "autostart", s.autostart)}
      ${rowSwitch("Icône dans la barre du système", "Lecture, suivant, précédent et retour à la fenêtre, depuis la barre", "tray", s.tray)}
      ${rowSwitch("Notification à chaque morceau", "Un petit bandeau quand le titre change et qu'Écho est en arrière-plan", "notify", s.notify)}
      ${rowSwitch("Statut Discord", "Affiche « Écoute… » avec le titre, l'artiste et la pochette sur ton profil Discord. La pochette est cherchée sur Deezer (seuls l'artiste et le titre sont envoyés) ; sans résultat, le logo d'Écho.", "discord", s.discord)}
      ${rowSeg("Quand je ferme la fenêtre", s.tray ? "Ce que fait le bouton de fermeture" : "« Réduire » range Écho dans la barre du système (à activer ci-dessus)", "close", [
        { value: "quit", label: "Quitter" },
        { value: "ask", label: "Demander" },
        ...(s.tray ? [{ value: "tray", label: "Réduire" }] : []),
      ], s.close_to_tray && s.tray ? "tray" : s.ask_before_quit ? "ask" : "quit")}
    </div>
    <div class="set-sub">Mises à jour</div>
    <div class="card">
      ${rowSeg("Mises à jour", "Versions signées : un fichier qui ne vient pas d'Écho est refusé", "updates", [
        { value: "auto", label: "Automatiques" },
        { value: "notify", label: "Me prévenir" },
        { value: "off", label: "Jamais" },
      ], s.updates)}
      ${updateRow()}
    </div>
  </section>`;
}

function sectionDonnees() {
  return `
  <section class="settings-section" id="set-donnees">
    <div class="set-sec-head"><span class="sec-ic">${icon("history", 20)}</span><div><h2>Données</h2><p>Emplacement des réglages, sauvegarde et réinitialisation.</p></div></div>
    <div class="card">
      <div class="path-row">
        <span class="path">~/.config/com.echo.player</span>
        <button class="ghost-btn" data-action="open-config">${icon("folder", 15)} Ouvrir le dossier</button>
      </div>
      ${rowButton("Sauvegarde des réglages", "Un fichier que tu peux garder de côté", `
        <button class="ghost-btn" data-action="export">${icon("share", 15)} Exporter…</button>
        <button class="ghost-btn" data-action="import">${icon("download", 15)} Importer…</button>`)}
      ${rowButton("Réinitialiser les réglages", "Remet tout à l'état d'origine", `<button class="ghost-btn" data-action="reset" style="color:var(--danger);border-color:color-mix(in srgb, var(--danger) 35%, transparent)">Réinitialiser</button>`)}
    </div>
  </section>`;
}

function sectionAbout() {
  return `
  <section class="settings-section" id="set-apropos">
    <div class="set-sec-head"><span class="sec-ic">${icon("dashboard", 20)}</span><div><h2>À propos</h2><p>Écho, en quelques mots.</p></div></div>
    <div class="card">
      <div class="about">
        <div class="about-mark">${icon("disc", 30)}</div>
        <div>
          <div class="about-name">Écho <span class="badge">${escapeHtml(state.version || "")}</span></div>
          <div class="about-desc">Lecteur de musique, pour tes fichiers, sur ton ordinateur.</div>
          <div class="about-facts">
            <span>${icon("dashboard", 13)} Léger sur la mémoire</span>
            <span>${icon("check", 13)} Gratuit et libre</span>
            <span>${icon("sparkles", 13)} Icônes Hugeicons</span>
            <span>${icon("magic", 13)} Police Space Grotesk</span>
          </div>
          <div class="about-promise">Aucun compte, aucune publicité, aucune connexion : tout reste chez toi.</div>
        </div>
      </div>
    </div>
  </section>`;
}

/// Recherche dans les réglages : lignes, cartes et sections sans correspondance se cachent.
function applySettingsSearch() {
  const panel = el("settings-panel");
  if (!panel) return;
  const body = panel.querySelector(".settings-body");
  if (!body) return;
  const q = normalize(state.setSearch || "").trim();
  let anySection = false;
  body.querySelectorAll(".settings-section").forEach((sec) => {
    let visible = 0;
    sec.querySelectorAll(".set-row, .path-row").forEach((row) => {
      const show = !q || normalize(row.textContent).includes(q);
      row.style.display = show ? "" : "none";
      if (show) visible++;
    });
    sec.querySelectorAll(".swatches, .fontcards, .mthumbs").forEach((block) => {
      const show = !q || normalize(block.textContent).includes(q);
      block.style.display = show ? "" : "none";
      if (show) visible++;
    });
    sec.querySelectorAll(".card").forEach((card) => {
      const any = [...card.querySelectorAll(".set-row, .path-row")].some((r) => r.style.display !== "none");
      card.style.display = !q || any ? "" : "none";
    });
    sec.querySelectorAll(".set-sub").forEach((sub) => {
      const sib = sub.nextElementSibling;
      sub.style.display = !q || (sib && sib.style.display !== "none") ? "" : "none";
    });
    sec.style.display = !q || visible > 0 ? "" : "none";
    if (!q || visible > 0) anySection = true;
    const idx = SET_SECTIONS.indexOf(sec.id);
    const navBtn = document.querySelectorAll(".settings-nav button")[idx];
    if (navBtn) navBtn.classList.toggle("dim", !!q && visible === 0);
  });
  const noRes = el("set-no-results");
  if (noRes) noRes.hidden = anySection;
}

function buildSettingsPanel() {
  const panel = document.createElement("div");
  panel.className = "settings-panel";
  panel.id = "settings-panel";
  panel.dataset.home = "settings-host-normal";
  panel.innerHTML = `
    <div class="set-head">
      <h2>Réglages</h2>
      <label class="set-search">${icon("search", 16)}<input id="set-search" type="search" placeholder="Rechercher un réglage… (ex. fondu, pochette)" value="${escapeHtml(state.setSearch || "")}" aria-label="Rechercher dans les réglages"></label>
    </div>
    <div class="settings-grid">
    <div class="settings-nav">
      ${[
        ["Apparence", "palette"],
        ["Lecture", "headphones"],
        ["Bibliothèque", "library"],
        ["Système", "settings"],
        ["Données", "history"],
        ["À propos", "dashboard"],
      ]
        .map(([name, ic], i) => `<button data-goto="${i}" class="${i === 0 ? "on" : ""}" aria-label="${name}" title="${name}">${icon(ic, 15)}<span>${name}</span></button>`)
        .join("")}
    </div>
    <div class="settings-body" id="settings-body">
      <div class="no-results" id="set-no-results" hidden><b>Aucun réglage trouvé</b>Essaie « fondu », « pochette », « volume »…</div>
      ${sectionApparence()}
      ${sectionLecture()}
      ${sectionBiblio()}
      ${sectionSysteme()}
      ${sectionDonnees()}
      ${sectionAbout()}
    </div>
    </div>`;
  bindSettings(panel);
  return panel;
}

/// Un sélecteur qui retrouve le même contrôle après reconstruction du panneau.
function controlSelector(node) {
  if (node.dataset.set) return `[data-set="${node.dataset.set}"][data-value="${node.dataset.value}"]`;
  if (node.dataset.toggle) return `[data-toggle="${node.dataset.toggle}"]`;
  if (node.dataset.slider) return `[data-slider="${node.dataset.slider}"]`;
  if (node.dataset.action) return `[data-action="${node.dataset.action}"]`;
  if (node.dataset.goto) return `[data-goto="${node.dataset.goto}"]`;
  return null;
}

/// Met `a` à l'image de `b` en ne touchant qu'à ce qui diffère : les éléments restent
/// les mêmes (interrupteurs qui glissent, survol et focus gardés, rien ne clignote).
function morph(a, b) {
  if (a.nodeType !== b.nodeType || a.nodeName !== b.nodeName) {
    a.replaceWith(b);
    return;
  }
  if (a.nodeType === Node.TEXT_NODE || a.nodeType === Node.COMMENT_NODE) {
    if (a.nodeValue !== b.nodeValue) a.nodeValue = b.nodeValue;
    return;
  }
  if (a.nodeType !== Node.ELEMENT_NODE) return;
  for (const { name } of [...a.attributes]) if (!b.hasAttribute(name)) a.removeAttribute(name);
  for (const { name, value } of [...b.attributes]) if (a.getAttribute(name) !== value) a.setAttribute(name, value);
  if ((a.tagName === "INPUT" || a.tagName === "SELECT") && a.value !== b.value && document.activeElement !== a) a.value = b.value;
  const ac = [...a.childNodes];
  const bc = [...b.childNodes];
  const n = Math.min(ac.length, bc.length);
  for (let i = 0; i < n; i++) morph(ac[i], bc[i]);
  for (let i = n; i < ac.length; i++) ac[i].remove();
  for (let i = n; i < bc.length; i++) a.appendChild(bc[i]);
}

let settingsPanelDirty = false;

function refreshSettingsPanel() {
  const old = el("settings-panel");
  if (!old) return;
  // Panneau masqué : le reconstruire ne sert à rien, il sera rafraîchi à l'ouverture.
  const visible = state.view === "settings" || (!el("sheet").hidden && el("sheet-body").firstElementChild === old);
  if (!visible) {
    settingsPanelDirty = true;
    return;
  }
  settingsPanelDirty = false;
  // Mise à jour sur place : le panneau garde ses éléments (et ses écouteurs, posés sur
  // le panneau lui-même), son défilement et le focus.
  const oldBody = old.querySelector(".settings-body");
  const fresh = buildSettingsPanel();
  const freshBody = fresh.querySelector(".settings-body");
  if (oldBody && freshBody) {
    morph(oldBody, freshBody);
    syncSettingsNav();
    // Le morph efface les display:none de la recherche en cours : on la réapplique.
    if (state.setSearch) applySettingsSearch();
    return;
  }
  // Le panneau est reconstruit : on garde la position de défilement et le focus clavier.
  const active = document.activeElement;
  const focusKey = active && old.contains(active) ? controlSelector(active) : null;
  const oldNav = document.querySelector(".settings-nav");
  const body = old.querySelector(".settings-body");
  const scroll = body ? body.scrollTop : 0;
  // Le nouveau panneau prend la place de l'ancien, y compris dans une fenêtre superposée :
  // sinon, à la fermeture, il ne retrouverait pas son emplacement et disparaîtrait.
  if (HOMES.has(old)) {
    HOMES.set(fresh, HOMES.get(old));
    HOMES.delete(old);
  }
  old.replaceWith(fresh);
  // La rubrique gardée à l'écran est celle d'origine (avec ses écouteurs) : on la reprend.
  const freshNav = fresh.querySelector(".settings-nav");
  if (oldNav && freshNav) freshNav.replaceWith(oldNav);
  syncSettingsNav();
  const newBody = fresh.querySelector(".settings-body");
  if (newBody) newBody.scrollTop = scroll;
  if (focusKey) {
    const again = fresh.querySelector(focusKey);
    if (again) again.focus({ preventScroll: true });
  }
  if (state.setSearch) applySettingsSearch();
}

/// En disposition normale, dans la rubrique Réglages, les rubriques prennent la place
/// de la barre latérale (comme dans les maquettes). Ailleurs, elles restent dans le panneau.
function syncSettingsNav() {
  const navEl = document.querySelector(".settings-nav");
  const panel = el("settings-panel");
  const sidebar = document.querySelector(".sidebar");
  const mainNav = el("nav");
  if (!navEl || !panel || !sidebar || !mainNav) return;
  const inSidebar = state.view === "settings" && document.body.dataset.mode === "normal";
  if (inSidebar) {
    if (navEl.parentElement !== sidebar) mainNav.after(navEl);
  } else {
    const grid = panel.querySelector(".settings-grid");
    if (grid && navEl.parentElement !== grid) grid.prepend(navEl);
  }
  // Les rubriques s'ajoutent sous les vues principales : on garde le retour à la bibliothèque.
  mainNav.hidden = false;
  panel.classList.toggle("nav-moved", inSidebar);
}

const SET_SECTIONS = ["set-apparence", "set-lecture", "set-bibliotheque", "set-systeme", "set-donnees", "set-apropos"];

function bindSettings(panel) {
  const setInput = panel.querySelector("#set-search");
  if (setInput) {
    setInput.addEventListener("input", () => {
      state.setSearch = setInput.value;
      applySettingsSearch();
    });
    if (state.setSearch) applySettingsSearch();
  }
  panel.querySelector(".settings-nav").addEventListener("click", (e) => {
    const btn = e.target.closest("[data-goto]");
    if (!btn) return;
    const target = el(SET_SECTIONS[Number(btn.dataset.goto)]);
    if (target) target.scrollIntoView({ block: "start", behavior: state.settings.animations ? "smooth" : "auto" });
    document.querySelectorAll(".settings-nav button").forEach((b) => b.classList.toggle("on", b === btn));
  });

  const body = panel.querySelector(".settings-body");
  body.addEventListener("scroll", () => {
    const top = body.scrollTop + 40;
    let index = 0;
    SET_SECTIONS.forEach((id, i) => {
      const node = el(id);
      if (node && node.offsetTop - 120 <= top) index = i;
    });
    document.querySelectorAll(".settings-nav button").forEach((b, i) => b.classList.toggle("on", i === index));
  });

  panel.addEventListener("change", (e) => {
    const slider = e.target.closest("[data-slider]");
    if (!slider) return;
    const field = slider.dataset.slider;
    const value = Number(slider.value);
    const label = slider.parentElement.querySelector("#radius-value");
    if (label) label.textContent = `${value} px`;
    saveSettings({ [field]: value });
  });

  panel.addEventListener("input", (e) => {
    const slider = e.target.closest("[data-slider]");
    if (!slider) return;
    const value = Number(slider.value);
    const label = slider.parentElement.querySelector("#radius-value");
    if (label) label.textContent = `${value} px`;
    state.settings[slider.dataset.slider] = value;
    applySettings();
  });

  panel.addEventListener("click", async (e) => {
    const toggle = e.target.closest("[data-toggle]");
    if (toggle) {
      const field = toggle.dataset.toggle;
      const on = !state.settings[field];
      // Sans icône dans la barre, la fenêtre ne peut plus s'y ranger.
      saveSettings(field === "tray" && !on ? { tray: false, close_to_tray: false } : { [field]: on });
      if (field === "discord" && on && !state.discordReady) {
        toast("Statut Discord : il manque l'identifiant de l'application Discord (voir le README).");
      }
      return;
    }

    const choice = e.target.closest("[data-set]");
    if (choice) {
      const field = choice.dataset.set;
      const value = choice.dataset.value;
      if (field === "formats") {
        const list = new Set(state.settings.formats);
        if (list.has(value)) list.delete(value);
        else list.add(value);
        if (list.size === 0) {
          toast("Garde au moins un format, sinon la bibliothèque serait vide.");
          return;
        }
        saveSettings({ formats: [...list] });
      } else if (field === "skip_seconds" || field === "crossfade") {
        saveSettings({ [field]: Number(value) });
      } else if (field === "close") {
        saveSettings({ ask_before_quit: value === "ask", close_to_tray: value === "tray" });
      } else {
        saveSettings({ [field]: value });
      }
      return;
    }

    const remove = e.target.closest("[data-remove-folder]");
    if (remove) {
      try {
        const snap = await invoke("remove_folder", { path: remove.dataset.removeFolder });
        applySnapshot(snap);
        refreshSettingsPanel();
      } catch (err) {
        console.error(err);
      }
      return;
    }

    const action = e.target.closest("[data-action]");
    if (!action) return;
    switch (action.dataset.action) {
      case "update-check":
        updateAction("check");
        break;
      case "update-install":
        updateAction("install");
        break;
      case "update-restart":
        updateAction("restart");
        break;
      case "update-page":
        updateAction("page");
        break;
      case "add-folder":
        addFolder();
        break;
      case "rescan":
        await rescan();
        refreshSettingsPanel();
        break;
      case "duplicates":
        openDuplicates();
        break;
      case "sound":
        e.stopPropagation();
        openSoundPop(action);
        break;
      case "clear-cache": {
        toast("Pochettes vidées, relecture des fichiers…");
        const cleared = await invoke("clear_cover_cache");
        coverUrls.clear();
        thumbUrls.clear();
        frameTried.clear();
        audioPaths.clear();
        state.cacheBytes = cleared.cache_bytes;
        // Mêmes morceaux, mais toutes les pochettes sont à reposer.
        snapshotSig = "";
        libraryVersion += 1;
        applySnapshot(cleared.snapshot);
        refreshSettingsPanel();
        toast("Les pochettes ont été reconstruites.");
        break;
      }
      case "open-config":
        await invoke("open_config_dir").catch(() => toast("Impossible d'ouvrir le dossier."));
        break;
      case "export": {
        const path = await saveDialog({
          title: "Où garder la sauvegarde ?",
          defaultPath: "reglages-echo.json",
          filters: [{ name: "Réglages Écho", extensions: ["json"] }],
        });
        if (!path) return;
        try {
          await invoke("export_settings", { path });
          toast("Réglages exportés.");
        } catch (err) {
          toast(String(err));
        }
        break;
      }
      case "import": {
        const picked = await openDialog({
          title: "Choisir une sauvegarde de réglages",
          filters: [{ name: "Réglages Écho", extensions: ["json"] }],
        });
        if (!picked) return;
        const path = typeof picked === "string" ? picked : picked.path;
        try {
          const boot = await invoke("import_settings", { path });
          await applyBootstrap(boot, { resume: false });
          toast("Réglages importés.");
        } catch (err) {
          toast(String(err));
        }
        break;
      }
      case "reset": {
        const ok = await ask("Tout remettre à zéro ?", "Tes dossiers et tes réglages reviendront à l'état d'origine.", [
          { label: "Annuler", value: false },
          { label: "Réinitialiser", value: true, primary: true },
        ]);
        if (!ok) return;
        const boot = await invoke("reset_settings");
        await applyBootstrap(boot, { resume: false });
        toast("Réglages remis à zéro.");
        break;
      }
    }
  });
}

/* ============================================================
   Liste de la bibliothèque (virtuelle)
   ============================================================ */

/// Liste filtrée et triée, gardée tant que ni la bibliothèque, ni la recherche,
/// ni le tri ne changent : inutile de tout retrier à chaque lecture.
let libraryVersion = 0;
let visibleMemo = { version: -1, search: null, sort: null, list: [] };

function visibleTracks() {
  if (
    visibleMemo.version !== libraryVersion ||
    visibleMemo.search !== state.search ||
    visibleMemo.sort !== state.sort ||
    // Écoutes et favoris comptent dans une recherche avancée (« est:favori »).
    (visibleMemo.stats !== statsVersion && EchoLogic.parseQuery(state.search).advanced)
  ) {
    visibleMemo = {
      version: libraryVersion,
      search: state.search,
      sort: state.sort,
      stats: statsVersion,
      list: computeVisibleTracks(),
    };
  }
  visibleMemo.stats = statsVersion;
  return visibleMemo.list;
}

/// Ce qu'une recherche avancée sait des morceaux, en plus de leurs tags.
function searchContext() {
  return {
    key: searchKey,
    plays: state.stats.plays || {},
    favorites: new Set(state.stats.favorites || []),
    now: Date.now(),
  };
}

/// Morceaux qui répondent à une recherche, simple (« ninho ») ou avancée
/// (« artiste:ninho année>2018 -live »), dans l'ordre de `list`.
function searchTracks(list, text) {
  const q = EchoLogic.parseQuery(text);
  if (!q.words.length && !q.advanced) return list;
  if (!q.advanced) return list.filter((t) => q.words.every((w) => searchKey(t).includes(w)));
  const ctx = searchContext();
  return list.filter((t) => EchoLogic.matchQuery(q, t, ctx));
}

function computeVisibleTracks() {
  const list = searchTracks(audioTracks(), state.search);
  const key = state.sort;
  const dir = key === "duration" ? -1 : 1;
  return [...list].sort((a, b) => {
    if (key === "duration") return (a.duration_ms - b.duration_ms) * dir;
    return COLLATOR.compare(String(a[key] || ""), String(b[key] || ""));
  });
}

function rowHtml(track, index, current, playing) {
  return `
    <div class="row-index">${current && playing ? `<span class="eq">${ICONS.waveform}</span>` : index + 1}</div>
    <div class="row-main">
      <div class="thumb"></div>
      <div class="row-text">
        <div class="row-title">${escapeHtml(track.title)}</div>
        <div class="row-artist">${escapeHtml(track.artist || "—")}</div>
      </div>
    </div>
    <div class="row-album">${escapeHtml(track.album || "—")}</div>
    <div class="row-time">${track.has_audio === false ? muteBadge(track) : track.duration_ms ? formatTime(track.duration_ms) : "—"}</div>`;
}

/// Liste virtuelle : seules les lignes visibles existent, et une ligne déjà dessinée
/// reste en place au défilement (sinon ses pochettes clignotent à chaque image).
function virtualList(container, count, rowHeight, makeRow) {
  let spacer = container.querySelector(":scope > .list-spacer");
  if (!spacer) {
    spacer = document.createElement("div");
    spacer.className = "list-spacer";
    container.replaceChildren(spacer);
  }
  spacer.style.height = `${count * rowHeight}px`;
  spacer.replaceChildren();
  const rows = new Map();
  const draw = () => {
    // Liste cachée (panneau fermé, onglet inactif) : rien à mesurer, on garde les lignes.
    if (!container.clientHeight) return;
    const top = container.scrollTop;
    // Une hauteur d'écran de marge de chaque côté : au défilement rapide, les lignes
    // sont déjà là (pas de bandes vides).
    const pad = Math.max(6, Math.ceil(container.clientHeight / rowHeight));
    const first = Math.max(0, Math.floor(top / rowHeight) - pad);
    const last = Math.min(count, Math.ceil((top + container.clientHeight) / rowHeight) + pad);
    for (const [i, node] of rows) {
      if (i < first || i >= last) {
        node.remove();
        rows.delete(i);
      }
    }
    for (let i = first; i < last; i++) {
      if (rows.has(i)) continue;
      const node = makeRow(i);
      if (!node) continue;
      node.style.top = `${i * rowHeight}px`;
      rows.set(i, node);
      spacer.appendChild(node);
    }
  };
  container.onscroll = onFrame(draw);
  container.vlDraw = draw;
  // Le panneau qui s'ouvre, la fenêtre qu'on agrandit : de nouvelles lignes deviennent visibles.
  if (!container.vlObserved && window.ResizeObserver) {
    container.vlObserved = true;
    new ResizeObserver(() => container.vlDraw && container.vlDraw()).observe(container);
  }
  draw();
  return rows;
}

/// Lignes de la bibliothèque à l'écran, et la liste qu'elles montrent.
let libRows = new Map();
let libShown = null;

function renderLibrary() {
  const listEl = el("list");
  if (!listEl) return;
  renderBrowse();
  const all = visibleTracks();
  if (all !== libShown) state.listOrder = all.map((t) => t.id);
  // Liste vide : on dit pourquoi (recherche sans résultat, ou rien encore).
  const empty = all.length
    ? ""
    : state.search
      ? `Aucun morceau pour « ${state.search} ».`
      : state.tracks.length
        ? "Aucun morceau à afficher."
        : "Aucun morceau pour l'instant.";
  if ((listEl.dataset.empty || "") !== empty) {
    if (empty) listEl.dataset.empty = empty;
    else delete listEl.dataset.empty;
  }
  paintSearchBar(all);
  // Même liste qu'avant (lecture, pause, changement de vue) : on ne met à jour que l'état.
  if (all === libShown && listEl.querySelector(":scope > .list-spacer")) {
    if (listEl.vlDraw) listEl.vlDraw();
    markLibrary();
    return;
  }
  libShown = all;
  libRows = virtualList(listEl, all.length, ROW_HEIGHT, (i) => {
    const track = all[i];
    const row = document.createElement("div");
    row.dataset.index = String(i);
    row.dataset.trackId = track.id;
    row.innerHTML = rowHtml(track, i, false, false);
    fillCover(row.querySelector(".thumb"), track);
    row.addEventListener("click", () => playFromList(i));
    paintRowState(row, i);
    return row;
  });
}

/// Sous la recherche : combien de morceaux, et de quoi les lire ou les garder.
function paintSearchBar(all) {
  const bar = el("search-bar");
  if (!bar) return;
  const text = state.search.trim();
  bar.hidden = !text;
  if (!text) return;
  const advanced = EchoLogic.parseQuery(text).advanced;
  setText(el("search-count"), `${countLabel(all.length)}${advanced ? " · recherche avancée" : ""}`);
  el("search-play").disabled = !all.length;
}

/* ---------------- aide de la recherche avancée ---------------- */

const SEARCH_HELP = [
  ["artiste:ninho", "l'artiste, featurings compris"],
  ['titre:"lettre à"', "guillemets pour garder les espaces"],
  ["album:destin", "ou genre:rap"],
  ["année>2018", "ou année:2010-2015"],
  ["durée<3:00", "ou durée>5m"],
  ["écoutes>10", "les plus écoutés"],
  ["ajouté<30j", "arrivés ce mois-ci (sem, mois, an)"],
  ["est:favori", "ou est:clip, est:jamais"],
  ["-live", "exclut un mot (ou -artiste:x)"],
];

/// Place une fenêtre flottante près de son bouton, sans jamais sortir de la fenêtre.
function placePop(pop, anchor, below) {
  const a = anchor.getBoundingClientRect();
  const w = pop.offsetWidth;
  const h = pop.offsetHeight;
  const under = a.bottom + 8;
  const over = a.top - h - 8;
  const top = below ? (under + h <= innerHeight - 8 || over < 8 ? under : over) : over >= 8 ? over : under;
  pop.style.left = `${Math.max(8, Math.min(a.right - w, innerWidth - w - 8))}px`;
  pop.style.top = `${Math.max(8, Math.min(top, innerHeight - h - 8))}px`;
}

function openSearchHelp(anchor) {
  const pop = el("search-pop");
  if (!pop.hidden) return closeSearchHelp();
  closeSoundPop();
  pop.innerHTML = `
    <div class="snd-head">
      <div class="snd-title">Recherche avancée</div>
      <button type="button" class="icon-btn" data-help="close" title="Fermer" aria-label="Fermer">${icon("close", 16)}</button>
    </div>
    <p class="snd-hint">Combine des filtres séparés par des espaces : tous doivent correspondre. Touche un exemple pour l'ajouter.</p>
    <div class="help-list">${SEARCH_HELP.map(
      ([code, desc]) => `<button type="button" class="help-item" data-example="${escapeHtml(code)}"><code>${escapeHtml(code)}</code><span>${escapeHtml(desc)}</span></button>`
    ).join("")}</div>
    <p class="snd-hint">Une recherche se garde en <b>playlist intelligente</b> : elle se remplit seule, même avec les morceaux ajoutés plus tard.</p>`;
  pop.hidden = false;
  pop.dataset.for = anchor.id;
  placePop(pop, anchor, true);
  playAnim(pop, "menu-in");
}

function closeSearchHelp() {
  el("search-pop").hidden = true;
}

function bindSearch() {
  el("search-help").addEventListener("click", (e) => {
    e.preventDefault();
    e.stopPropagation();
    openSearchHelp(e.currentTarget);
  });
  el("search-pop").addEventListener("click", (e) => {
    e.stopPropagation();
    if (e.target.closest('[data-help="close"]')) return closeSearchHelp();
    const item = e.target.closest("[data-example]");
    if (!item) return;
    const input = el("search");
    const code = item.dataset.example;
    input.value = input.value.trim() ? `${input.value.trim()} ${code}` : code;
    input.dispatchEvent(new Event("input", { bubbles: true }));
    input.focus();
  });
  document.addEventListener("click", (e) => {
    if (!el("search-pop").hidden && !e.target.closest("#search-pop")) closeSearchHelp();
  });
  el("search-play").addEventListener("click", () => {
    if (state.listOrder.length) playFromList(0);
  });
  el("search-save").addEventListener("click", () => createSmartPlaylist(state.search));
}

/// État « en cours » / « en lecture » d'une ligne, sans la redessiner.
function paintRowState(row, i) {
  const current = row.dataset.trackId === currentId();
  const playing = current && isPlaying();
  const wanted = playing ? "playing" : current ? "current" : "";
  if (row.dataset.state === wanted) return;
  row.dataset.state = wanted;
  row.className = "row" + (current ? " is-current" : "") + (playing ? " is-playing" : "");
  row.querySelector(".row-index").innerHTML = playing ? `<span class="eq">${ICONS.waveform}</span>` : String(i + 1);
}

function markLibrary() {
  for (const [i, row] of libRows) paintRowState(row, i);
}


const QUEUE_ROW = 40;

let queueShown = "";
let queueRows = new Map();

function renderQueue() {
  syncNativeQueue();
  const queue = el("queue");
  if (!queue) return;
  const ids = state.queue;
  const count = el("queue-count");
  if (count) setText(count, ids.length ? countLabel(ids.length) : "");
  el("queue-clear").disabled = ids.length <= 1;
  el("queue-save").disabled = !ids.length;

  if (ids.length === 0) {
    queueShown = "";
    queueRows = new Map();
    const p = document.createElement("div");
    p.className = "hint";
    p.textContent = "La file est vide. Choisis un morceau dans la bibliothèque.";
    queue.replaceChildren(p);
    queue.onscroll = null;
    return;
  }

  // Même file qu'avant : on ne déplace que la marque du morceau en cours.
  const key = `${libraryVersion}\n${ids.join("\n")}`;
  if (key === queueShown && queue.querySelector(":scope > .list-spacer")) {
    if (queue.vlDraw) queue.vlDraw();
    for (const [i, item] of queueRows) item.classList.toggle("is-current", i === state.queueIndex);
    return;
  }
  queueShown = key;

  // Table id → morceau globale, au lieu d'une recherche par ligne.
  queueRows = virtualList(queue, ids.length, QUEUE_ROW, (i) => {
    const id = ids[i];
    const track = trackById(id);
    if (!track) return null;
    // Une ligne, pas un bouton : elle contient le bouton « retirer ».
    const item = document.createElement("div");
    item.className = "queue-item" + (i === state.queueIndex ? " is-current" : "");
    item.dataset.trackId = id;
    item.dataset.queueIndex = String(i);
    item.tabIndex = 0;
    item.setAttribute("role", "listitem");
    item.title = "Glisser pour déplacer · Alt + ↑ ↓ au clavier";
    item.innerHTML = `<span class="queue-grip" aria-hidden="true">${icon("grip", 14)}</span>
        <span class="queue-num">${i + 1}</span>
        <span class="queue-name">${escapeHtml(track.title)}${track.artist ? " — " + escapeHtml(track.artist) : ""}</span>
        <span class="queue-time">${track.duration_ms ? formatTime(track.duration_ms) : "—"}</span>
        <button type="button" class="queue-x" title="Retirer de la file" aria-label="Retirer de la file">${icon("close", 13)}</button>`;
    return item;
  });
}

/* ---------------- file d'attente : déplacer, retirer, vider ---------------- */

/// Après un changement de la file : écran, carrousel et lecteur du cœur suivent.
function queueChanged() {
  renderQueue();
  renderTV();
  if (document.body.classList.contains("rp-open")) renderRPanel();
  syncNativeQueue();
}

/// Déplace le morceau `from` à la place `to` (indices de la file d'après le retrait).
/// Le morceau en cours reste le même, même s'il est présent deux fois dans la file.
function moveQueue(from, to) {
  const n = state.queue.length;
  if (from < 0 || from >= n) return;
  to = Math.max(0, Math.min(n - 1, to));
  if (from === to) return;
  const queue = [...state.queue];
  const [id] = queue.splice(from, 1);
  queue.splice(to, 0, id);
  let cur = state.queueIndex;
  if (cur === from) cur = to;
  else if (from < cur && to >= cur) cur -= 1;
  else if (from > cur && to <= cur) cur += 1;
  state.queue = queue;
  state.queueIndex = cur;
  queueChanged();
}

function removeFromQueue(i) {
  // Le morceau en cours reste : on le change avec Suivant.
  if (i < 0 || i >= state.queue.length || i === state.queueIndex) return;
  const queue = [...state.queue];
  queue.splice(i, 1);
  state.queue = queue;
  if (i < state.queueIndex) state.queueIndex -= 1;
  queueChanged();
}

/// Ne garde que le morceau en cours.
async function clearQueue() {
  const n = state.queue.length;
  if (n <= 1) return;
  if (n > 10) {
    const choice = await ask("Vider la file ?", `${countLabel(n - 1)} en seront retirés. Le morceau en cours continue.`, [
      { label: "Annuler", value: false },
      { label: "Vider", value: true, primary: true },
    ]);
    if (!choice) return;
  }
  const id = currentId();
  state.queue = id ? [id] : [];
  state.queueIndex = id ? 0 : -1;
  queueChanged();
  toast("File vidée.");
}

async function saveQueue() {
  const ids = [...new Set(state.queue)].filter((id) => trackById(id));
  if (!ids.length) return;
  const created = await createPlaylist(ids);
  if (created) toast(`File enregistrée dans « ${created.name} ».`);
}

/// Glisser une ligne de la file pour la déplacer. Les lignes ne bougent pas pendant le
/// geste (la liste est virtuelle) : une ligne d'insertion montre où elle ira.
function bindQueue() {
  const queue = el("queue");
  let drag = null;
  // Le clic qui suit un glisser ne lance pas le morceau (il n'arrive pas toujours :
  // seul celui des 300 ms suivantes est ignoré).
  let ignoreClickUntil = 0;
  const QUEUE_EDGE = 36;

  const slotAt = (clientY) => {
    const rect = queue.getBoundingClientRect();
    const y = clientY - rect.top + queue.scrollTop;
    return Math.max(0, Math.min(state.queue.length, Math.round(y / QUEUE_ROW)));
  };
  const paint = () => {
    if (!drag) return;
    const rect = queue.getBoundingClientRect();
    // Près d'un bord : la liste défile toute seule.
    if (drag.y < rect.top + QUEUE_EDGE) queue.scrollTop -= 10;
    else if (drag.y > rect.bottom - QUEUE_EDGE) queue.scrollTop += 10;
    drag.slot = slotAt(drag.y);
    drag.line.style.top = `${drag.slot * QUEUE_ROW - 1}px`;
    drag.ghost.style.transform = `translateY(${drag.y - drag.startY + queue.scrollTop - drag.startScroll}px)`;
    drag.frame = requestAnimationFrame(paint);
  };
  const stop = (commit) => {
    if (!drag) return;
    cancelAnimationFrame(drag.frame);
    const { from, slot, active } = drag;
    drag.ghost.classList.remove("dragging");
    drag.ghost.style.transform = "";
    drag.line.remove();
    queue.classList.remove("is-dragging");
    drag = null;
    if (commit && active) moveQueue(from, slot > from ? slot - 1 : slot);
  };

  queue.addEventListener("pointerdown", (e) => {
    if (e.button !== 0 || e.target.closest(".queue-x")) return;
    const item = e.target.closest(".queue-item");
    if (!item) return;
    drag = {
      from: Number(item.dataset.queueIndex),
      ghost: item,
      startY: e.clientY,
      y: e.clientY,
      startScroll: queue.scrollTop,
      slot: Number(item.dataset.queueIndex),
      active: false,
      pointer: e.pointerId,
      line: null,
      frame: 0,
    };
  });
  queue.addEventListener("pointermove", (e) => {
    if (!drag || e.pointerId !== drag.pointer) return;
    drag.y = e.clientY;
    // Un vrai geste (au-delà de 5 px) : sinon c'est un clic.
    if (!drag.active && Math.abs(e.clientY - drag.startY) > 5) {
      drag.active = true;
      queue.setPointerCapture(e.pointerId);
      drag.ghost.classList.add("dragging");
      queue.classList.add("is-dragging");
      drag.line = document.createElement("div");
      drag.line.className = "queue-drop";
      queue.querySelector(":scope > .list-spacer").appendChild(drag.line);
      drag.frame = requestAnimationFrame(paint);
    }
  });
  queue.addEventListener("pointerup", (e) => {
    if (!drag || e.pointerId !== drag.pointer) return;
    const was = drag.active;
    stop(true);
    if (was) ignoreClickUntil = performance.now() + 300;
  });
  queue.addEventListener("pointercancel", () => stop(false));
  queue.addEventListener("lostpointercapture", () => drag && drag.active && stop(true));

  queue.addEventListener("click", (e) => {
    if (performance.now() < ignoreClickUntil) return;
    const item = e.target.closest(".queue-item");
    if (!item) return;
    const i = Number(item.dataset.queueIndex);
    if (e.target.closest(".queue-x")) return removeFromQueue(i);
    state.queueIndex = i;
    playCurrent();
  });
  queue.addEventListener("keydown", (e) => {
    const item = e.target.closest(".queue-item");
    if (!item || e.target !== item) return;
    const i = Number(item.dataset.queueIndex);
    if (e.key === "Enter") {
      e.preventDefault();
      state.queueIndex = i;
      playCurrent();
    } else if (e.altKey && (e.key === "ArrowUp" || e.key === "ArrowDown")) {
      // Alt + flèches : la ligne monte ou descend, et garde le focus.
      e.preventDefault();
      e.stopPropagation();
      const to = i + (e.key === "ArrowUp" ? -1 : 1);
      if (to < 0 || to >= state.queue.length) return;
      moveQueue(i, to);
      requestAnimationFrame(() => {
        const moved = queue.querySelector(`.queue-item[data-queue-index="${to}"]`);
        if (moved) moved.focus({ preventScroll: false });
      });
    } else if (e.key === "Delete" || e.key === "Backspace") {
      e.preventDefault();
      e.stopPropagation();
      removeFromQueue(i);
    }
  });
  el("queue-clear").addEventListener("click", clearQueue);
  el("queue-save").addEventListener("click", saveQueue);
}

/* ============================================================
   Bibliothèque : albums et artistes
   ============================================================ */

const LIB_SORTS = {
  all: [["recent", "Récents"], ["added", "Ajoutés récemment"], ["plays", "Plus écoutés"], ["name", "Nom (A–Z)"]],
  songs: [["title", "Titre"], ["artist", "Artiste"], ["album", "Album"], ["duration", "Durée"]],
  albums: [["name", "Titre"], ["artist", "Artiste"], ["year", "Année"], ["added", "Ajout récent"]],
  artists: [["name", "Nom"], ["count", "Morceaux"], ["plays", "Écoutes"]],
};

/// Préférences d'affichage propres à cet écran (onglet, tri) : perdues sans gravité.
function loadPref(key, fallback, allowed) {
  try {
    const v = localStorage.getItem(key);
    return v && (!allowed || allowed.includes(v)) ? v : fallback;
  } catch {
    return fallback;
  }
}
function savePref(key, value) {
  try {
    localStorage.setItem(key, value);
  } catch {
    /* stockage indisponible : la préférence ne survit pas au redémarrage */
  }
}

/// Clé d'un artiste, la même que celle des listes automatiques.
function artistKey(name) {
  return normalize(name).replace(/\s+/g, " ").trim();
}

/// Numéro de piste : celui des tags, sinon celui du nom de fichier (« 03 - Titre.ogg »).
/// 0 : inconnu.
function trackNo(t) {
  if (t.track_no) return t.track_no;
  if (t._no === undefined) {
    // « 03 - », « 03. », « 03_ » : pas « 50 Cent - … ».
    const m = String(t.path || "").match(/[\\/](\d{1,3})\s*[-._)][^\\/]*$/);
    t._no = m ? Number(m[1]) : 0;
  }
  return t._no;
}

/// Albums de la bibliothèque. Un album sans « artiste de l'album » dans les tags est
/// reconnu à son nom et à son dossier : les morceaux d'une compilation restent ensemble.
let albumGroupMemo = { version: -1, list: [], byKey: new Map(), byTrack: new Map(), loose: 0 };

function albumGroups() {
  if (albumGroupMemo.version === libraryVersion) return albumGroupMemo;
  const first = new Map();
  let loose = 0;
  for (const t of audioTracks()) {
    const name = (t.album || "").trim();
    if (!name) {
      loose += 1;
      continue;
    }
    const dir = String(t.path || "").replace(/[\\/][^\\/]*$/, "");
    const key = `${normalize(name)}|${t.album_artist ? normalize(t.album_artist) : "dir:" + dir}`;
    let g = first.get(key);
    if (!g) first.set(key, (g = { name, albumArtist: t.album_artist || "", tracks: [] }));
    g.tracks.push(t);
  }
  const merged = new Map();
  for (const g of first.values()) {
    let artist = g.albumArtist;
    if (!artist) {
      // L'artiste principal le plus présent ; aucun ne domine : une compilation.
      const counts = new Map();
      for (const t of g.tracks) {
        const a = (t.artists && t.artists[0]) || t.artist || "";
        counts.set(a, (counts.get(a) || 0) + 1);
      }
      const [top, n] = [...counts.entries()].sort((x, y) => y[1] - x[1])[0];
      artist = top && n / g.tracks.length >= 0.6 ? top : "Artistes variés";
    }
    // Le même album rangé en plusieurs dossiers (CD1, CD2) : un seul album.
    const key = `${normalize(g.name)}::${normalize(artist)}`;
    const m = merged.get(key);
    if (m) m.tracks.push(...g.tracks);
    else merged.set(key, { key, name: g.name, artist, tracks: [...g.tracks] });
  }
  const list = [...merged.values()];
  const byTrack = new Map();
  for (const a of list) {
    // Numéro inconnu : après les autres, par titre.
    a.tracks.sort(
      (x, y) => (x.disc_no || 0) - (y.disc_no || 0) || (trackNo(x) || 1000) - (trackNo(y) || 1000) || COLLATOR.compare(x.title, y.title)
    );
    a.year = 0;
    a.added = 0;
    a.duration = 0;
    for (const t of a.tracks) {
      a.year = Math.max(a.year, t.year || 0);
      a.added = Math.max(a.added, t.mtime || 0);
      a.duration += t.duration_ms || 0;
      byTrack.set(t.id, a.key);
    }
    a.coverTrack = a.tracks.find((t) => t.cover) || a.tracks[0];
    a.artistKey = a.artist === "Artistes variés" ? "" : artistKey(a.artist);
  }
  albumGroupMemo = { version: libraryVersion, list, byKey: new Map(list.map((a) => [a.key, a])), byTrack, loose };
  return albumGroupMemo;
}

/// Artistes (featurings compris), une fois par version de la bibliothèque.
let artistMemo = { version: -1, index: new Map() };

function artistEntries() {
  if (artistMemo.version !== libraryVersion) {
    const index = artistIndex();
    for (const a of index.values()) {
      a.tracks = [...a.main, ...a.guest].map(trackById).filter(Boolean);
      a.coverTrack = a.tracks.find((t) => t.cover) || a.tracks[0] || null;
    }
    artistMemo = { version: libraryVersion, index };
  }
  return artistMemo.index;
}

function artistPlays(a) {
  const plays = state.stats.plays || {};
  return a.tracks.reduce((sum, t) => sum + ((plays[t.id] && plays[t.id].count) || 0), 0);
}

/// Albums et artistes qui répondent à la recherche de la bibliothèque. Une recherche
/// simple porte sur leur nom ; une recherche avancée, sur leurs morceaux.
function browseMatches(kind) {
  const text = state.search.trim();
  const q = EchoLogic.parseQuery(text);
  const { list } = albumGroups();
  const allArtists = () => [...artistEntries().values()];
  if (!text) return kind === "albums" ? list : allArtists();
  if (!q.advanced) {
    const has = (s) => q.words.every((w) => normalize(s).includes(w));
    return kind === "albums" ? list.filter((a) => has(`${a.name} ${a.artist}`)) : allArtists().filter((a) => has(a.name));
  }
  const tracks = searchTracks(audioTracks(), text);
  if (kind === "albums") {
    const { byTrack } = albumGroups();
    const keys = new Set(tracks.map((t) => byTrack.get(t.id)).filter(Boolean));
    return list.filter((a) => keys.has(a.key));
  }
  const keys = new Set();
  for (const t of tracks) {
    for (const n of [...(t.artists && t.artists.length ? t.artists : [t.artist]), ...(t.featured || [])]) if (n) keys.add(artistKey(n));
  }
  return allArtists().filter((a) => keys.has(a.key));
}

function sortedAlbums() {
  const list = [...browseMatches("albums")];
  const by = state.albumSort;
  return list.sort((x, y) => {
    if (by === "artist") return COLLATOR.compare(x.artist, y.artist) || (x.year || 9999) - (y.year || 9999) || COLLATOR.compare(x.name, y.name);
    if (by === "year") return (y.year || 0) - (x.year || 0) || COLLATOR.compare(x.name, y.name);
    if (by === "added") return y.added - x.added || COLLATOR.compare(x.name, y.name);
    return COLLATOR.compare(x.name, y.name);
  });
}

function sortedArtists() {
  const list = [...browseMatches("artists")];
  const by = state.artistSort;
  if (by === "plays") {
    const plays = new Map(list.map((a) => [a.key, artistPlays(a)]));
    return list.sort((x, y) => plays.get(y.key) - plays.get(x.key) || COLLATOR.compare(x.name, y.name));
  }
  if (by === "count") return list.sort((x, y) => y.tracks.length - x.tracks.length || COLLATOR.compare(x.name, y.name));
  return list.sort((x, y) => COLLATOR.compare(x.name, y.name));
}

/* --- photos d'artistes --- */

/// Clé d'artiste → adresse de sa photo (null : pas de photo).
const artistPhotos = new Map();
const photoWanted = [];
const photoWantedKeys = new Set();
let photoBusy = false;
let photoSetting = null;

function initials(name) {
  const words = String(name || "?").replace(/[^\p{L}\p{N} ]/gu, " ").trim().split(/\s+/);
  return ((words[0] || "?")[0] + (words.length > 1 ? words[words.length - 1][0] : "")).toUpperCase();
}

function setPhoto(node, url) {
  node.classList.remove("no-cover");
  node.innerHTML = "";
  node.style.background = `var(--cover-bg) url("${url}") center / cover no-repeat`;
  node.dataset.photo = "1";
}

/// Photo d'un artiste : la sienne (en ligne, si activé), sinon une de ses pochettes,
/// sinon ses initiales.
function paintArtistPhoto(node, a) {
  const url = artistPhotos.get(a.key);
  if (url) return setPhoto(node, url);
  if (!node.dataset.photo) {
    if (a.coverTrack && a.coverTrack.cover && state.settings.show_covers) fillCover(node, a.coverTrack, false);
    else {
      const hue = hueFor(a.key);
      node.style.background = `linear-gradient(140deg, hsl(${hue} 45% 34%), hsl(${(hue + 45) % 360} 45% 20%))`;
      node.innerHTML = `<span>${escapeHtml(initials(a.name))}</span>`;
    }
  }
  // Réglage coupé : seule une photo choisie à la main revient (rien n'est cherché).
  if (!artistPhotos.has(a.key) && !photoWantedKeys.has(a.key)) {
    const titles = (a.main || []).slice(0, 12).map(trackById).filter(Boolean).map((t) => t.title);
    photoWantedKeys.add(a.key);
    photoWanted.push({ key: a.key, name: a.name, titles });
    pumpPhotos();
  }
}

/// Fenêtre « Changer la photo » d'un artiste : photos proposées par Deezer (les noms
/// identiques d'abord), ou une image du disque. Le choix n'est jamais remplacé.
async function openArtistPhotoPicker(key, name) {
  const box = document.createElement("div");
  box.className = "edit-dialog cover-dialog";
  box.setAttribute("role", "dialog");
  box.setAttribute("aria-modal", "true");
  box.innerHTML = `<div class="edit-box cover-box">
      <div class="edit-head">
        <div><div class="modal-title">Photo de l'artiste</div><div class="cover-query">${escapeHtml(name)}</div></div>
        <button type="button" class="icon-btn" data-close title="Fermer" aria-label="Fermer">${icon("close", 16)}</button>
      </div>
      <div class="cover-prefer"><button type="button" class="ghost-btn small" data-file>${icon("folder", 14)}Image du disque…</button></div>
      <div class="cover-grid"><div class="cover-wait"><span class="spinner" aria-hidden="true"></span>Recherche des photos…</div></div>
      <p class="hint">Photos de Deezer : seul le nom de l'artiste est envoyé. Ton choix n'est jamais remplacé.</p>
    </div>`;
  document.body.appendChild(box);
  const close = () => box.remove();
  const apply = async (args) => {
    try {
      const path = await invoke("set_artist_photo", { name, ...args });
      const url = convertFileSrc(path) + `?v=${Date.now()}`;
      artistPhotos.set(key, url);
      document.querySelectorAll(`[data-artist-photo="${CSS.escape(key)}"]`).forEach((n) => setPhoto(n, url));
      close();
      toast("Photo de l'artiste changée.");
    } catch (err) {
      toast(String(err));
    }
  };
  box.addEventListener("click", async (e) => {
    if (e.target === box || e.target.closest("[data-close]")) return close();
    if (e.target.closest("[data-file]")) {
      const picked = await openDialog({ multiple: false, title: "Choisir une photo", filters: [{ name: "Images", extensions: ["jpg", "jpeg", "png", "webp"] }] }).catch(() => null);
      if (picked) apply({ file: typeof picked === "string" ? picked : picked.path, url: null });
      return;
    }
    const choice = e.target.closest("[data-url]");
    if (choice) apply({ url: choice.dataset.url, file: null });
  });
  box.addEventListener("keydown", (e) => e.key === "Escape" && close());
  box.querySelector("[data-close]").focus();
  const grid = box.querySelector(".cover-grid");
  try {
    const list = await invoke("artist_photo_choices", { name });
    grid.innerHTML = list.length
      ? list
          .map((c) => `<button type="button" class="cover-choice" data-url="${escapeHtml(c.full)}" title="${escapeHtml(c.name)}">
            <span class="cover-img round" style="background-image:url('${escapeHtml(c.small)}')"></span>
            <span class="cover-meta"><b>${escapeHtml(c.name)}</b><span>${c.fans.toLocaleString("fr-FR")} fans</span></span>
          </button>`)
          .join("")
      : `<div class="cover-wait">Aucune photo trouvée sur Deezer. Choisis une image du disque.</div>`;
  } catch {
    grid.innerHTML = `<div class="cover-wait">Pas de connexion à Deezer. Choisis une image du disque.</div>`;
  }
}

/// Une photo à la fois, sans presser Deezer.
async function pumpPhotos() {
  if (photoBusy) return;
  photoBusy = true;
  try {
    while (photoWanted.length) {
      const { key, name, titles } = photoWanted.shift();
      photoWantedKeys.delete(key);
      if (artistPhotos.has(key)) continue;
      const online = state.settings.artist_photos;
      const path = await invoke("artist_photo", { name, titles }).catch(() => null);
      // Sans photo et réglage coupé : on recherchera s'il revient.
      if (!path && !online) continue;
      const url = path ? convertFileSrc(path) + `?v=${Date.now()}` : null;
      artistPhotos.set(key, url);
      if (url) document.querySelectorAll(`[data-artist-photo="${CSS.escape(key)}"]`).forEach((n) => setPhoto(n, url));
      await new Promise((r) => setTimeout(r, 120));
    }
  } finally {
    photoBusy = false;
  }
}

/* --- affichage --- */

let browseShown = "";
const browseObservers = new Map();
/// Listes de morceaux de la page affichée (album, artiste) : lues au clic sur une ligne.
let browseSections = [];
/// Défilement de la grille, retrouvé au retour d'un album ou d'un artiste.
const gridScroll = { albums: 0, artists: 0 };

function observeBrowse(box) {
  const prev = browseObservers.get(box);
  if (prev) prev.disconnect();
  if (!window.IntersectionObserver) {
    box.querySelectorAll("[data-lazy]").forEach(paintLazy);
    return;
  }
  const obs = new IntersectionObserver(
    (entries) => {
      for (const e of entries) {
        if (!e.isIntersecting) continue;
        obs.unobserve(e.target);
        paintLazy(e.target);
      }
    },
    { root: box, rootMargin: "400px 0px" }
  );
  browseObservers.set(box, obs);
  box.querySelectorAll("[data-lazy]").forEach((n) => obs.observe(n));
}

/// Pochettes et photos posées quand elles approchent de l'écran.
function paintLazy(node) {
  const kind = node.dataset.lazy;
  if (kind === "album") {
    const a = albumGroups().byKey.get(node.dataset.album);
    if (a) fillCover(node.querySelector(".alb-cover"), a.coverTrack, false);
  } else if (kind === "artist") {
    const a = artistEntries().get(node.dataset.artist);
    if (a) paintArtistPhoto(node.querySelector(".art-photo"), a);
  } else if (kind === "row") {
    const t = trackById(node.dataset.trackId);
    if (t) fillCover(node.querySelector(".thumb"), t);
  }
}

function albumCard(a) {
  const sub = [a.artist, a.year || ""].filter(Boolean).join(" · ");
  return `<button type="button" class="alb-card" data-lazy="album" data-album="${escapeHtml(a.key)}" title="${escapeHtml(a.name)} — ${escapeHtml(a.artist)}">
    <span class="alb-art"><span class="alb-cover"></span><span class="alb-play" data-play-album title="Lire l'album">${icon("play", 18)}</span></span>
    <span class="alb-name">${escapeHtml(a.name)}</span>
    <span class="alb-sub">${escapeHtml(sub)}</span>
  </button>`;
}

function artistCard(a) {
  const n = a.main.length;
  const sub = n ? countLabel(n) : `${a.guest.length} en featuring`;
  return `<button type="button" class="alb-card art-card" data-lazy="artist" data-artist="${escapeHtml(a.key)}" title="${escapeHtml(a.name)}">
    <span class="art-photo" data-artist-photo="${escapeHtml(a.key)}"></span>
    <span class="alb-name">${escapeHtml(a.name)}</span>
    <span class="alb-sub">${escapeHtml(sub)}</span>
  </button>`;
}

function browseRow(t, n, sec, i, { guest = false, album = false } = {}) {
  const sub = album && t.album ? `${escapeHtml(t.artist || "—")} · ${escapeHtml(t.album)}` : escapeHtml(t.artist || "—");
  return `<div class="pl-row browse-row" data-lazy="row" data-track-id="${escapeHtml(t.id)}" data-sec="${sec}" data-i="${i}" data-n="${escapeHtml(String(n))}">
    <span class="trk-n">${escapeHtml(String(n))}</span>
    <div class="thumb"></div>
    <span class="pl-row-text"><span class="row-title">${escapeHtml(t.title)}</span><span class="row-artist">${guest ? `<span class="pl-feat">feat.</span>` : ""}${sub}</span></span>
    <span class="row-time">${t.has_audio === false ? muteBadge(t) : t.duration_ms ? formatTime(t.duration_ms) : "—"}</span>
    <span></span>
  </div>`;
}

/// Une liste de morceaux de la page, numérotée ; `number(t, i)` donne le numéro affiché.
function browseList(tracks, opts = {}, number = (t, i) => i + 1) {
  const sec = browseSections.push(tracks.map((t) => t.id)) - 1;
  return `<div class="pl-tracks">${tracks.map((t, i) => browseRow(t, number(t, i), sec, i, { ...opts, guest: opts.guests ? opts.guests.has(t.id) : false })).join("")}</div>`;
}

function renderBrowse() {
  const box = el("lib-browse");
  const songs = el("lib-songs");
  if (!box || !songs) return;
  const tab = state.libTab;
  el("lib-tabs").querySelectorAll("[data-tab]").forEach((b) => {
    const on = b.dataset.tab === tab;
    b.classList.toggle("on", on);
    b.setAttribute("aria-selected", String(on));
  });
  // Le tri proposé dépend de l'onglet.
  const sort = el("sort");
  if (sort.dataset.tab !== tab) {
    sort.dataset.tab = tab;
    sort.innerHTML = LIB_SORTS[tab].map(([v, label]) => `<option value="${v}">${label}</option>`).join("");
  }
  sort.value = tab === "songs" ? state.sort : tab === "albums" ? state.albumSort : tab === "artists" ? state.artistSort : state.allSort;
  el("search").placeholder = tab === "all" ? "Rechercher un titre, un album, un artiste…" : tab === "albums" ? "Rechercher un album…" : tab === "artists" ? "Rechercher un artiste…" : "Rechercher un titre, un artiste…";
  document.querySelectorAll("[data-libview]").forEach((b) => b.classList.toggle("on", b.dataset.libview === state.libView));
  songs.hidden = tab !== "songs";
  box.hidden = tab === "songs" || tab === "all";
  el("lib-all").hidden = tab !== "all";
  if (tab === "songs") {
    browseShown = "";
    return;
  }
  // Photos en ligne activées après coup : les artistes sans photo sont recherchés de nouveau.
  if (photoSetting !== state.settings.artist_photos) {
    photoSetting = state.settings.artist_photos;
    for (const [k, v] of artistPhotos) if (v === null) artistPhotos.delete(k);
  }
  if (tab === "all") {
    browseShown = "";
    renderAllMix();
    return;
  }
  const open = state.libOpen;
  const advanced = EchoLogic.parseQuery(state.search).advanced;
  const usesStats = advanced || (tab === "artists" && state.artistSort === "plays") || (open && open.type === "artist");
  const key = [
    tab, libraryVersion, usesStats ? statsVersion : "", state.search, state.albumSort, state.artistSort,
    open ? `${open.type}:${open.key}` : "", state.settings.show_covers, state.settings.artist_photos,
  ].join("|");
  if (key === browseShown && box.firstElementChild) {
    markBrowse();
    return;
  }
  const wasGrid = box.dataset.view === "grid" && box.dataset.tab === tab;
  browseShown = key;
  browseSections = [];
  if (open) {
    if (wasGrid) gridScroll[tab] = box.scrollTop;
    const ok = open.type === "album" ? renderAlbumPage(box, open.key) : renderArtistPage(box, open.key);
    if (!ok) {
      state.libOpen = null;
      browseShown = "";
      return renderBrowse();
    }
    box.dataset.view = "page";
    box.scrollTop = 0;
  } else {
    renderGrid(box, tab);
    const back = box.dataset.view === "page" && box.dataset.tab === tab;
    box.dataset.view = "grid";
    if (back) box.scrollTop = gridScroll[tab];
  }
  box.dataset.tab = tab;
  observeBrowse(box);
  markBrowse();
}

function renderGrid(box, tab) {
  if (tab === "albums") {
    const list = sortedAlbums();
    const { loose } = albumGroups();
    const note = loose && !state.search.trim()
      ? `<p class="hint browse-note">${countLabel(loose)} sans album dans leurs tags : ${loose > 1 ? "ils sont" : "il est"} dans Morceaux et Artistes.</p>`
      : "";
    box.innerHTML = list.length
      ? `<div class="browse-grid">${list.map(albumCard).join("")}</div>${note}`
      : `<div class="hint browse-empty">${state.search.trim() ? `Aucun album pour « ${escapeHtml(state.search)} ».` : "Aucun album : les morceaux n'ont pas d'album dans leurs tags."}</div>${note}`;
    return;
  }
  const list = sortedArtists();
  const hint = state.settings.artist_photos
    ? ""
    : `<p class="hint browse-note">Les photos des artistes peuvent venir de Deezer : <button type="button" class="link-btn" data-browse="photos">activer</button> (seul le nom de l'artiste est envoyé).</p>`;
  box.innerHTML = list.length
    ? `${hint}<div class="browse-grid">${list.map(artistCard).join("")}</div>`
    : `<div class="hint browse-empty">${state.search.trim() ? `Aucun artiste pour « ${escapeHtml(state.search)} ».` : "Aucun artiste pour l'instant."}</div>`;
}

function renderAlbumPage(box, key) {
  const a = albumGroups().byKey.get(key);
  if (!a) return false;
  const discs = new Set(a.tracks.map((t) => t.disc_no || 0));
  const meta = [
    a.artistKey ? `<button type="button" class="link-btn" data-goto-artist="${escapeHtml(a.artistKey)}">${escapeHtml(a.artist)}</button>` : escapeHtml(a.artist),
    a.year || "",
    countLabel(a.tracks.length),
    a.duration ? formatTime(a.duration) : "",
  ].filter(Boolean);
  // Plusieurs disques : un intertitre par disque.
  let body;
  if (discs.size > 1) {
    body = [...discs]
      .sort((x, y) => x - y)
      .map((d) => {
        const tracks = a.tracks.filter((t) => (t.disc_no || 0) === d);
        return `<div class="browse-sub">Disque ${d || "?"}</div>${browseList(tracks, {}, (t) => trackNo(t) || "—")}`;
      })
      .join("");
  } else {
    body = browseList(a.tracks, {}, (t) => trackNo(t) || "—");
  }
  box.innerHTML = `
    <div class="browse-page">
      <button type="button" class="ghost-btn small browse-back" data-browse="back">${icon("arrow_left", 14)}Albums</button>
      <div class="pl-head">
        <div class="pl-cover browse-cover"></div>
        <div class="pl-info">
          <div class="listen-kicker">Album</div>
          <div class="pl-title" title="${escapeHtml(a.name)}">${escapeHtml(a.name)}</div>
          <div class="album-meta">${meta.join(" · ")}</div>
          <div class="listen-actions">
            <button type="button" class="play-big" data-browse="play" aria-label="Lire l'album" title="Lire">${icon("play", 20)}</button>
            <button type="button" class="ghost-btn" data-browse="shuffle">${icon("shuffle", 15)}Aléatoire</button>
            <button type="button" class="ghost-btn" data-browse="queue">${icon("queue", 15)}Ajouter à la file</button>
          </div>
        </div>
      </div>
      ${body}
    </div>`;
  fillCover(box.querySelector(".browse-cover"), a.coverTrack, false);
  box.dataset.play = JSON.stringify(a.tracks.map((t) => t.id));
  return true;
}

function renderArtistPage(box, key) {
  const a = artistEntries().get(key);
  if (!a) return false;
  const plays = state.stats.plays || {};
  const count = (t) => (plays[t.id] && plays[t.id].count) || 0;
  const main = a.main.map(trackById).filter(Boolean).sort((x, y) => COLLATOR.compare(x.title, y.title));
  const guest = a.guest.map(trackById).filter(Boolean).sort((x, y) => COLLATOR.compare(x.title, y.title));
  const top = [...main, ...guest].filter((t) => count(t) > 0).sort((x, y) => count(y) - count(x)).slice(0, 5);
  const albums = albumGroups()
    .list.filter((al) => al.artistKey === key)
    .sort((x, y) => (y.year || 0) - (x.year || 0) || COLLATOR.compare(x.name, y.name));
  const total = artistPlays(a);
  const meta = [
    main.length ? countLabel(main.length) : "",
    guest.length ? `${guest.length} en featuring` : "",
    albums.length ? `${albums.length} album${albums.length > 1 ? "s" : ""}` : "",
    total ? `${total} écoute${total > 1 ? "s" : ""}` : "",
  ].filter(Boolean);
  const all = [...main, ...guest];
  box.innerHTML = `
    <div class="browse-page">
      <button type="button" class="ghost-btn small browse-back" data-browse="back">${icon("arrow_left", 14)}Artistes</button>
      <div class="pl-head">
        <div class="art-photo art-photo-big" data-artist-photo="${escapeHtml(a.key)}"></div>
        <div class="pl-info">
          <div class="listen-kicker">Artiste</div>
          <div class="pl-title" title="${escapeHtml(a.name)}">${escapeHtml(a.name)}</div>
          <div class="album-meta">${meta.join(" · ")}</div>
          <div class="listen-actions">
            <button type="button" class="play-big" data-browse="play" aria-label="Tout lire" title="Tout lire">${icon("play", 20)}</button>
            <button type="button" class="ghost-btn" data-browse="shuffle">${icon("shuffle", 15)}Aléatoire</button>
            <button type="button" class="ghost-btn" data-browse="photo" data-name="${escapeHtml(a.name)}" data-key="${escapeHtml(a.key)}">${icon("user", 15)}Changer la photo</button>
          </div>
        </div>
      </div>
      ${top.length ? `<h3 class="browse-h">Les plus écoutés</h3>${browseList(top, { album: true }, (t) => `${count(t)}×`)}` : ""}
      ${albums.length ? `<h3 class="browse-h">Albums</h3><div class="browse-grid small">${albums.map(albumCard).join("")}</div>` : ""}
      ${main.length ? `<h3 class="browse-h">Morceaux</h3>${browseList(main, { album: true })}` : ""}
      ${guest.length ? `<h3 class="browse-h">En featuring</h3>${browseList(guest, { album: true, guests: new Set(guest.map((t) => t.id)) })}` : ""}
    </div>`;
  paintArtistPhoto(box.querySelector(".art-photo-big"), a);
  box.dataset.play = JSON.stringify(all.map((t) => t.id));
  return true;
}

/// Morceau en cours dans la page affichée, marqué sans rien reconstruire.
function markBrowse() {
  const box = el("lib-browse");
  if (!box || box.hidden) return;
  const current = currentId();
  const playing = isPlaying();
  box.querySelectorAll(".browse-row").forEach((row) => {
    const on = row.dataset.trackId === current;
    row.classList.toggle("is-current", on);
    const n = row.querySelector(".trk-n");
    const html = on && playing ? `<span class="playing">${ICONS.waveform}</span>` : escapeHtml(row.dataset.n);
    if (n && n.dataset.shown !== html) {
      n.dataset.shown = html;
      n.innerHTML = html;
    }
  });
}

/// Lit une liste d'identifiants (album, artiste), au début ou à partir d'un morceau.
function playIds(ids, { startId = null, shuffle = false } = {}) {
  const tracks = ids.map(trackById).filter((t) => t && t.has_audio !== false);
  if (!tracks.length) return toast("Rien à lire ici (vidéos sans piste son).");
  state.queue = tracks.map((t) => t.id);
  if (shuffle) state.shuffle = true;
  const at = startId ? state.queue.indexOf(startId) : -1;
  state.queueIndex = at >= 0 ? at : shuffle ? Math.floor(Math.random() * tracks.length) : 0;
  refreshToggles();
  playCurrent();
}

/// Ouvre la page d'un album ou d'un artiste, dans n'importe quelle disposition.
function openBrowse(type, key) {
  if (!key) return;
  closeTrackMenu();
  closeSoundPop();
  state.libTab = type === "album" ? "albums" : "artists";
  state.libOpen = { type, key };
  savePref("echo.libTab", state.libTab);
  if (document.body.dataset.mode === "normal") {
    closeSheet();
    switchView("library");
  } else {
    openSheet(el("library-panel"), "Bibliothèque");
  }
  renderLibrary();
}

function bindBrowse() {
  state.libTab = loadPref("echo.libTab", "all", ["all", "songs", "albums", "artists"]);
  state.albumSort = loadPref("echo.albumSort", "name", LIB_SORTS.albums.map((s) => s[0]));
  state.artistSort = loadPref("echo.artistSort", "name", LIB_SORTS.artists.map((s) => s[0]));
  state.allSort = loadPref("echo.allSort", "recent", LIB_SORTS.all.map((s) => s[0]));
  state.libView = loadPref("echo.libView", "grid", ["grid", "list", "compact"]);
  el("lib-tabs").addEventListener("click", (e) => {
    const b = e.target.closest("[data-tab]");
    if (!b) return;
    state.libTab = b.dataset.tab;
    state.libOpen = null;
    savePref("echo.libTab", state.libTab);
    renderLibrary();
  });
  const box = el("lib-browse");
  box.addEventListener("click", async (e) => {
    const goArtist = e.target.closest("[data-goto-artist]");
    if (goArtist) return openBrowse("artist", goArtist.dataset.gotoArtist);
    const act = e.target.closest("[data-browse]");
    if (act) {
      const ids = JSON.parse(box.dataset.play || "[]");
      switch (act.dataset.browse) {
        case "back":
          state.libOpen = null;
          return renderLibrary();
        case "play":
          return playIds(ids);
        case "shuffle":
          return playIds(ids, { shuffle: true });
        case "queue": {
          const add = ids.filter((id) => trackById(id) && trackById(id).has_audio !== false);
          if (!add.length) return;
          if (!state.queue.length) return playIds(add);
          state.queue = [...state.queue, ...add];
          queueChanged();
          return toast(`${countLabel(add.length)} ajouté${add.length > 1 ? "s" : ""} à la file.`);
        }
        case "photo":
          return openArtistPhotoPicker(act.dataset.key, act.dataset.name);
        case "photos":
          saveSettings({ artist_photos: true });
          return renderLibrary();
      }
      return;
    }
    const card = e.target.closest(".alb-card");
    if (card) {
      if (card.dataset.album) {
        if (e.target.closest("[data-play-album]")) {
          const a = albumGroups().byKey.get(card.dataset.album);
          if (a) playIds(a.tracks.map((t) => t.id));
          return;
        }
        return openBrowse("album", card.dataset.album);
      }
      return openBrowse("artist", card.dataset.artist);
    }
    const row = e.target.closest(".browse-row");
    if (row) {
      const ids = browseSections[Number(row.dataset.sec)] || [];
      playIds(ids, { startId: row.dataset.trackId });
    }
  });
  // L'artiste du morceau en cours mène à sa page.
  for (const id of ["mini-artist"]) {
    const node = el(id);
    node.classList.add("artist-link");
    node.title = "Voir l'artiste";
    node.addEventListener("click", () => {
      const t = currentTrack();
      const name = t && ((t.artists && t.artists[0]) || t.artist);
      if (name) openBrowse("artist", artistKey(name));
    });
  }
  // Bibliothèque « Tout » : mêmes ouvertures que les grilles, listes comprises.
  el("lib-all").addEventListener("click", (e) => {
    const card = e.target.closest(".alb-card");
    if (card && (card.dataset.album || card.dataset.artist)) {
      if (card.dataset.album) {
        if (e.target.closest("[data-play-album]")) {
          const a = albumGroups().byKey.get(card.dataset.album);
          if (a) playIds(a.tracks.map((t) => t.id));
          return;
        }
        return openBrowse("album", card.dataset.album);
      }
      return openBrowse("artist", card.dataset.artist);
    }
    const mix = e.target.closest("[data-mix]");
    if (!mix) return;
    const kind = mix.dataset.mix;
    const ref = mix.dataset.ref;
    if (kind === "titre") playFromResults(ref, mixContextIds.length ? mixContextIds : [ref]);
    else if (kind === "playlist") openList(ref);
    else if (kind === "album") openBrowse("album", ref);
    else if (kind === "artiste") openBrowse("artist", ref);
  });
  el("lib-viewseg").addEventListener("click", (e) => {
    const b = e.target.closest("[data-libview]");
    if (!b) return;
    state.libView = b.dataset.libview;
    savePref("echo.libView", state.libView);
    document.querySelectorAll("[data-libview]").forEach((x) => x.classList.toggle("on", x === b));
    renderLibrary();
  });
}

/* ============================================================
   Accueil, épinglés et bibliothèque « Tout »
   ============================================================ */

function trackPlayCount(t) {
  const p = (state.stats.plays || {})[t.id];
  return p && p.count ? p.count : 0;
}
function trackLastPlay(t) {
  const p = (state.stats.plays || {})[t.id];
  return p && p.last ? p.last : 0;
}
function albumLastPlay(a) {
  return a.tracks.reduce((m, t) => Math.max(m, trackLastPlay(t)), 0);
}
function albumPlayCount(a) {
  return a.tracks.reduce((s, t) => s + trackPlayCount(t), 0);
}

let homeRecentIds = [];

/* --- épinglés de la barre latérale : des raccourcis, pas une deuxième bibliothèque --- */

let pinsShownKey = "";

function renderPins() {
  const box = el("side-pins");
  if (!box) return;
  const key = [libraryVersion, statsVersion, state.playlistOpen || "", state.view,
    state.playlists.map((p) => `${p.id}\u0001${p.name}\u0001${(p.tracks || []).join("\u0001")}\u0001${p.query || ""}`).join("\u0002")].join("|");
  if (key === pinsShownKey && box.firstElementChild) return;
  pinsShownKey = key;
  const autos = autoLists();
  const byId = (id) => autos.find((l) => l.id === id);
  const pins = [];
  const fav = byId("auto:favorites");
  if (fav) pins.push({ list: fav, label: "Favoris" });
  for (const [id, label] of [["auto:top", "Plus écoutés"], ["auto:recent", "Ajoutés récemment"], ["auto:never", "Jamais écoutés"]]) {
    const l = byId(id);
    if (l) pins.push({ list: l, label });
  }
  for (const p of state.playlists.slice(0, 3)) pins.push({ list: p, label: p.name });

  box.innerHTML = pins.length
    ? pins.map(({ list, label }) => {
        const tracks = playlistTracks(list);
        const cover = tracks.find((t) => t.cover) || tracks[0];
        const sub = list.id === "auto:favorites"
          ? `Playlist · ${countLabel(tracks.length)}`
          : list.auto ? "Playlist auto" : `Playlist · ${countLabel(tracks.length)}`;
        return `<button type="button" class="side-pin${state.playlistOpen === list.id && state.view === "playlists" ? " is-active" : ""}" data-pin="${escapeHtml(list.id)}" title="${escapeHtml(label)}">
          <span class="thumb" ${cover ? `data-cover-id="${escapeHtml(cover.id)}"` : ""}></span>
          <span class="pin-meta"><span class="pin-name">${escapeHtml(label)}</span><span class="pin-sub">${escapeHtml(sub)}</span></span>
        </button>`;
      }).join("")
    : `<p class="hint" style="padding:4px 10px">Tes playlists apparaîtront ici.</p>`;
  box.querySelectorAll("[data-cover-id]").forEach((node) => {
    const t = trackById(node.dataset.coverId);
    if (t) fillCover(node, t, false);
  });
}

/* --- accueil : listes prêtes à jouer, sons récents, artistes et nouveautés --- */

function markHome() {
  const box = el("home-tracks");
  if (!box) return;
  const current = currentId();
  const playing = isPlaying();
  box.querySelectorAll(".htrack").forEach((row, i) => {
    const on = row.dataset.trackId === current;
    row.classList.toggle("is-current", on);
    const n = row.querySelector(".trk-n");
    const html = on && playing ? `<span class="eq">${ICONS.waveform}</span>` : `${i + 1}`;
    if (n && n.dataset.shown !== html) {
      n.dataset.shown = html;
      n.innerHTML = html;
    }
  });
}

let homeShownKey = "";

function renderHome() {
  const quick = el("home-quick");
  if (!quick || !state.settings) return;
  const tracks = audioTracks();
  const has = tracks.length > 0;
  el("home-empty").hidden = has;
  const againBox = el("home-again"), tracksBox = el("home-tracks"),
    artistsBox = el("home-artists"), freshBox = el("home-fresh");
  if (!has) {
    quick.innerHTML = againBox.innerHTML = tracksBox.innerHTML = artistsBox.innerHTML = freshBox.innerHTML = "";
    homeRecentIds = [];
    homeShownKey = "";
    return;
  }
  const filter = state.homeFilter || "all";
  const key = [libraryVersion, statsVersion, filter, state.settings.show_covers ? 1 : 0].join("|");
  if (key === homeShownKey && quick.firstElementChild) {
    markHome();
    return;
  }
  homeShownKey = key;

  const albums = albumGroups().list;
  const autos = autoLists();
  const byId = (id) => autos.find((l) => l.id === id);

  /* Écoutes agrégées une seule fois par album et par artiste, pour tous les tris ci-dessous. */
  const plays = state.stats.plays || {};
  const albumPlays = new Map(), albumLast = new Map(), artistPlayMap = new Map();
  for (const a of albums) {
    let n = 0, last = 0;
    for (const t of a.tracks) {
      const st = plays[t.id];
      if (st) {
        n += st.count || 0;
        if ((st.last || 0) > last) last = st.last || 0;
      }
    }
    albumPlays.set(a.key, n);
    albumLast.set(a.key, last);
  }
  const artistList = [...artistEntries().values()];
  for (const a of artistList) artistPlayMap.set(a.key, artistPlays(a));
  const artistsByPlays = [...artistList].sort((a, b) => artistPlayMap.get(b.key) - artistPlayMap.get(a.key));
  const maxBy = (list, get) => list.reduce((best, a) => (best === null || get(a) > get(best) ? a : best), null);

  /* Tuiles rapides : des listes automatiques et tes albums/artistes du moment. */
  const tiles = [];
  const seen = new Set();
  const pushTile = (tile) => {
    const k = `${tile.kind}:${tile.label}`;
    if (seen.has(k)) return;
    seen.add(k);
    tiles.push(tile);
  };
  for (const [id, label] of [["auto:favorites", null], ["auto:top", "Plus écoutés"], ["auto:recent", "Ajoutés récemment"], ["auto:history", "Écoutés récemment"], ["auto:never", "Jamais écoutés"]]) {
    const l = byId(id);
    if (!l || !l.tracks.length) continue;
    const ts = playlistTracks(l);
    pushTile({ kind: "list", label: label || l.name, ref: l.id, cover: ts.find((t) => t.cover) || ts[0] });
  }
  const topPlayedAlbum = maxBy(albums, (a) => albumPlays.get(a.key));
  if (topPlayedAlbum) pushTile({ kind: "album", label: topPlayedAlbum.name, ref: topPlayedAlbum.key, cover: topPlayedAlbum.coverTrack });
  const freshestAlbum = maxBy(albums, (a) => a.added);
  if (freshestAlbum) pushTile({ kind: "album", label: freshestAlbum.name, ref: freshestAlbum.key, cover: freshestAlbum.coverTrack });
  const topArtist = artistsByPlays[0];
  if (topArtist) pushTile({ kind: "artist", label: topArtist.name, ref: topArtist.key, cover: topArtist.coverTrack });

  quick.innerHTML = tiles.slice(0, 8).map((t) => `
    <button type="button" class="quick-tile" data-kind="${t.kind}" data-ref="${escapeHtml(t.ref)}" title="${escapeHtml(t.label)}">
      <span class="thumb${t.kind === "artist" ? " round" : ""}" ${t.cover ? `data-cover-id="${escapeHtml(t.cover.id)}"` : ""}></span>
      <span class="quick-lbl">${escapeHtml(t.label)}</span>
      <span class="quick-play">${icon("play", 16)}</span>
    </button>`).join("");

  /* Écouter à nouveau : les albums que tu as écoutés (« Écoutés récemment » via les puces). */
  el("home-sec-tracks").hidden = filter === "albums" || filter === "artists";
  el("home-sec-artists").hidden = filter === "albums" || filter === "recent";
  el("home-sec-fresh").hidden = filter === "artists" || filter === "recent";
  if (filter === "artists") {
    const tops = artistsByPlays.slice(0, 6);
    againBox.innerHTML = tops.map(artistCard).join("") || `<p class="home-empty">Aucun artiste pour l'instant.</p>`;
  } else {
    const again = [...albums]
      .filter((a) => filter !== "recent" || albumLast.get(a.key) > 0)
      .sort((a, b) => albumLast.get(b.key) - albumLast.get(a.key) || b.added - a.added)
      .slice(0, 6);
    againBox.innerHTML = again.map(albumCard).join("") || `<p class="home-empty">Rien à reprendre pour l'instant : lance un album depuis la bibliothèque.</p>`;
  }

  /* Sons récents : tes dernières écoutes, ou les derniers arrivés si rien n'a encore joué. */
  if (filter !== "albums" && filter !== "artists") {
    const played = tracks.filter((t) => trackLastPlay(t) > 0).sort((a, b) => trackLastPlay(b) - trackLastPlay(a)).slice(0, 6);
    const recent = played.length ? played : [...tracks].sort((a, b) => (b.mtime || 0) - (a.mtime || 0)).slice(0, 6);
    homeRecentIds = recent.map((t) => t.id);
    tracksBox.innerHTML = recent.map((t, i) => `
    <button type="button" class="htrack" data-track-id="${escapeHtml(t.id)}">
      <span class="trk-n">${i + 1}</span>
      <span class="thumb" data-cover-id="${escapeHtml(t.id)}"></span>
      <span class="row-text"><span class="row-title">${escapeHtml(t.title)}</span><span class="row-artist">${escapeHtml(t.artist || "—")}</span></span>
      <span class="row-album">${escapeHtml(t.album || "—")}</span>
      <span class="row-plays">${trackPlayCount(t) ? `${trackPlayCount(t)} écoutes` : ""}</span>
      <span class="row-time">${t.has_audio === false ? muteBadge(t) : t.duration_ms ? formatTime(t.duration_ms) : "—"}</span>
    </button>`).join("");
  }

  /* Artistes les plus écoutés (repli : les plus gros catalogues). */
  if (filter !== "albums" && filter !== "recent") {
    let tops = [...artistsByPlays];
    if (!tops.length || artistPlayMap.get(tops[0].key) === 0) tops = [...tops].sort((a, b) => b.tracks.length - a.tracks.length);
    artistsBox.innerHTML = tops.slice(0, 6).map(artistCard).join("");
  }

  /* Fraîchement arrivés : les albums du moment, par date de fichier. */
  if (filter !== "artists" && filter !== "recent") {
    const fresh = [...albums].sort((a, b) => b.added - a.added).slice(0, 6);
    freshBox.innerHTML = fresh.map(albumCard).join("") || `<p class="home-empty">Aucun album avec pochette identifiable pour l'instant.</p>`;
  }

  const scroll = el("home-scroll");
  scroll.querySelectorAll("[data-cover-id]").forEach((node) => {
    const t = trackById(node.dataset.coverId);
    if (t) fillCover(node, t, false);
  });
  observeBrowse(scroll);
  markHome();
}

/* --- bibliothèque « Tout » : titres, albums, artistes et playlists dans une seule vue --- */

let mixShown = "";
let mixContextIds = [];

function mixItems() {
  const q = state.search.trim();
  const parsed = EchoLogic.parseQuery(q);
  let tracks, albums, artists;
  if (!q) {
    tracks = audioTracks();
    albums = albumGroups().list;
    artists = [...artistEntries().values()];
  } else if (!parsed.advanced) {
    const has = (s) => parsed.words.every((w) => normalize(s).includes(w));
    tracks = audioTracks().filter((t) => has(searchKey(t)));
    albums = albumGroups().list.filter((a) => has(`${a.name} ${a.artist}`));
    artists = [...artistEntries().values()].filter((a) => has(a.name));
  } else {
    tracks = searchTracks(audioTracks(), q);
    const { byTrack, list } = albumGroups();
    const albumKeys = new Set(tracks.map((t) => byTrack.get(t.id)).filter(Boolean));
    albums = list.filter((a) => albumKeys.has(a.key));
    const artistKeys = new Set();
    for (const t of tracks) {
      for (const n of [...(t.artists && t.artists.length ? t.artists : [t.artist]), ...(t.featured || [])]) if (n) artistKeys.add(artistKey(n));
    }
    artists = [...artistEntries().values()].filter((a) => artistKeys.has(a.key));
  }
  const items = [];
  for (const t of tracks) {
    items.push({ type: "titre", title: t.title, sub: `${t.artist || "—"} · ${t.album || "—"}`, track: t,
      played: trackLastPlay(t), added: t.mtime || 0, plays: trackPlayCount(t) });
  }
  for (const a of albums) {
    items.push({ type: "album", title: a.name, sub: `Album · ${a.artist}`, album: a,
      played: albumLastPlay(a), added: a.added, plays: albumPlayCount(a) });
  }
  for (const a of artists) {
    items.push({ type: "artiste", title: a.name, sub: "Artiste", artist: a,
      played: a.tracks.reduce((m, t) => Math.max(m, trackLastPlay(t)), 0),
      added: a.tracks.reduce((m, t) => Math.max(m, t.mtime || 0), 0), plays: artistPlays(a) });
  }
  for (const p of state.playlists) {
    if (q && !parsed.advanced && !normalize(p.name).includes(normalize(q))) continue;
    const ts = playlistTracks(p);
    items.push({ type: "playlist", title: p.name, sub: `Playlist · ${countLabel(ts.length)}`, playlist: p,
      coverTrack: ts.find((t) => t.cover) || ts[0],
      played: ts.reduce((m, t) => Math.max(m, trackLastPlay(t)), 0),
      added: ts.reduce((m, t) => Math.max(m, t.mtime || 0), 0),
      plays: ts.reduce((s, t) => s + trackPlayCount(t), 0) });
  }
  const by = state.allSort || "recent";
  items.sort((x, y) => {
    if (by === "added") return y.added - x.added || COLLATOR.compare(x.title, y.title);
    if (by === "plays") return y.plays - x.plays || COLLATOR.compare(x.title, y.title);
    if (by === "name") return COLLATOR.compare(x.title, y.title);
    return y.played - x.played || COLLATOR.compare(x.title, y.title);
  });
  return items;
}

function mixCard(it) {
  if (it.type === "album") return albumCard(it.album);
  if (it.type === "artiste") return artistCard(it.artist);
  const cover = it.type === "titre" ? it.track : it.coverTrack;
  const kind = it.type === "titre" ? "titre" : "playlist";
  const ref = it.type === "titre" ? it.track.id : it.playlist.id;
  return `<button type="button" class="alb-card" data-mix="${kind}" data-ref="${escapeHtml(ref)}" title="${escapeHtml(it.title)}">
    <span class="alb-art"><span class="alb-cover" ${cover ? `data-cover-id="${escapeHtml(cover.id)}"` : ""}></span><span class="alb-play" title="Lire">${icon("play", 18)}</span></span>
    <span class="alb-name">${escapeHtml(it.title)}</span>
    <span class="alb-sub">${escapeHtml(it.sub)}</span>
  </button>`;
}

function mixRow(it) {
  const typeLbl = { titre: "Titre", album: "Album", artiste: "Artiste", playlist: "Playlist" }[it.type];
  const cover = it.type === "titre" ? it.track : it.type === "album" ? it.album.coverTrack : it.type === "artiste" ? it.artist.coverTrack : it.coverTrack;
  const ref = it.type === "titre" ? it.track.id : it.type === "album" ? it.album.key : it.type === "artiste" ? it.artist.key : it.playlist.id;
  return `<button type="button" class="mix-row" data-mix="${it.type}" data-ref="${escapeHtml(ref)}" ${it.type === "titre" ? `data-track-id="${escapeHtml(it.track.id)}"` : ""} title="${escapeHtml(it.title)}">
    <span class="thumb${it.type === "artiste" ? " round" : ""}" ${cover ? `data-cover-id="${escapeHtml(cover.id)}"` : ""} ${it.type === "artiste" ? `data-artist-photo="${escapeHtml(it.artist.key)}"` : ""}></span>
    <span class="row-text"><span class="row-title">${escapeHtml(it.title)}</span><span class="row-artist">${escapeHtml(it.sub)}</span></span>
    <span class="cell">${typeLbl}</span>
    <span class="cell">${it.plays ? `${it.plays} écoutes` : "—"}</span>
    <span class="cell" style="text-align:right">${it.type === "titre" && it.track.duration_ms ? formatTime(it.track.duration_ms) : ""}</span>
  </button>`;
}

function renderAllMix() {
  const box = el("lib-all");
  if (!box) return;
  const key = [libraryVersion, statsVersion, state.search, state.allSort, state.libView, state.settings.show_covers].join("|");
  if (key === mixShown && box.firstElementChild) {
    markMix(box);
    return;
  }
  mixShown = key;
  box.classList.toggle("compact", state.libView === "compact");
  let items = mixItems();
  // Les titres en cartes sont plafonnés : au-delà, l'onglet Morceaux (liste virtuelle) prend le relais.
  let titreSeen = 0;
  items = items.filter((it) => it.type !== "titre" || ++titreSeen <= 60);
  mixContextIds = items.filter((it) => it.type === "titre").map((it) => it.track.id);
  if (!items.length) {
    box.innerHTML = `<div class="hint browse-empty">${state.search.trim() ? `Rien pour « ${escapeHtml(state.search)} ».` : "Ta bibliothèque est vide pour l'instant."}</div>`;
    return;
  }
  const note = titreSeen > 60
    ? `<p class="hint browse-note">Aperçu « Tout » : les 60 premiers titres selon le tri. L'onglet Morceaux les affiche tous.</p>` : "";
  if (state.libView === "grid") {
    box.innerHTML = `<div class="mix-grid">${items.map(mixCard).join("")}</div>${note}`;
  } else {
    box.innerHTML = `<div class="mix-list-head"><span></span><span>Titre</span><span>Type</span><span>Écoutes</span><span></span></div>${items.map(mixRow).join("")}${note}`;
  }
  box.querySelectorAll("[data-cover-id]").forEach((node) => {
    const t = trackById(node.dataset.coverId);
    if (t) fillCover(node, t, false);
  });
  observeBrowse(box);
  markMix(box);
}

function markMix(box) {
  const current = currentId();
  box.querySelectorAll("[data-track-id]").forEach((node) => {
    node.classList.toggle("is-current", node.dataset.trackId === current);
  });
}


/* ============================================================
   Mode TV : carrousel d'albums et lecteur plein écran
   ============================================================ */

/// Albums de la bibliothèque, regroupés une fois par version de la bibliothèque.
let albumMemo = { version: -1, list: [] };

function albumList() {
  if (albumMemo.version !== libraryVersion) albumMemo = { version: libraryVersion, list: computeAlbumList() };
  return albumMemo.list;
}

/// Les albums de la vue Albums (mêmes regroupements, pistes dans l'ordre du disque),
/// puis, pour chaque artiste, ses morceaux sans album.
function computeAlbumList() {
  const loose = new Map();
  for (const track of audioTracks()) {
    if ((track.album || "").trim()) continue;
    const artist = (track.artists && track.artists[0]) || track.artist || "";
    const key = `sans-album::${normalize(artist)}`;
    if (!loose.has(key)) loose.set(key, { key, name: "Sans album", artist, tracks: [] });
    loose.get(key).tracks.push(track);
  }
  for (const group of loose.values()) group.tracks.sort((x, y) => COLLATOR.compare(x.title, y.title));
  const albums = [...albumGroups().list].sort((a, b) => COLLATOR.compare(a.name, b.name) || COLLATOR.compare(a.artist, b.artist));
  return [...albums, ...[...loose.values()].sort((a, b) => COLLATOR.compare(a.artist, b.artist))];
}

/// Album sélectionné dans le carrousel TV : celui browsé, sinon celui du morceau en cours.
function tvCurrentAlbum() {
  const albums = albumList();
  if (!albums.length) return null;
  if (state.tvAlbum) {
    const found = albums.find((a) => a.key === state.tvAlbum);
    if (found) return found;
  }
  const track = currentTrack();
  if (track) {
    const found = albums.find((a) => a.tracks.some((t) => t.id === track.id));
    if (found) return found;
  }
  return albums[0];
}

/// Le bouton « … » d'une ligne ouvre le menu du morceau au lieu de le lire.
function openMenuFromDots(e) {
  const dots = e.target.closest("[data-menu]");
  if (!dots) return false;
  e.stopPropagation();
  const track = trackById(dots.dataset.menu);
  const rect = dots.getBoundingClientRect();
  if (track) openTrackMenu(track, rect.left - 180, rect.bottom + 4);
  return true;
}

function tvTrackRow(track, index, showAlbum) {
  const playing = isPlaying();
  const current = track.id === currentId();
  const left = current && playing ? `<span class="playing">${ICONS.waveform}</span>` : `<span class="trk-n">${index + 1}</span>`;
  return `<button type="button" class="tv-row${current ? " is-current" : ""}" data-tv-id="${escapeHtml(track.id)}">
    ${left}
    <span class="trk-t">${escapeHtml(track.title)}${showAlbum && track.album ? ` <span class="hint">${escapeHtml(track.album)}</span>` : ""}</span>
    <span class="trk-d">${track.has_audio === false ? muteBadge(track) : track.duration_ms ? formatTime(track.duration_ms) : "—"}</span>
  </button>`;
}

/// Morceau en cours et onde de lecture dans le panneau TV, sans le refaire.
function markTVPanel(panel) {
  const playing = isPlaying();
  panel.querySelectorAll("[data-tv-id]").forEach((node, i) => {
    const current = node.dataset.tvId === currentId();
    node.classList.toggle("is-current", current);
    const first = node.firstElementChild;
    const wantWave = current && playing;
    if (first && first.classList.contains("playing") !== wantWave) {
      first.outerHTML = wantWave ? `<span class="playing">${ICONS.waveform}</span>` : `<span class="trk-n">${i + 1}</span>`;
    }
  });
}

function renderTVPanel(album) {
  const panel = el("tv-tracks");
  if (!panel) return;
  const kick = el("tv-panel-kick"), titleEl = el("tv-panel-title"), subEl = el("tv-panel-sub");

  if (state.tvSearch.trim()) {
    const matches = searchTracks(audioTracks(), state.tvSearch);
    const results = matches.slice(0, 200);
    kick.textContent = "Résultats";
    titleEl.textContent = "Recherche";
    subEl.textContent = `${countLabel(matches.length)} pour « ${state.tvSearch} »${matches.length > results.length ? " · 200 premiers affichés" : ""}`;
    panel.dataset.shown = `q:${state.tvSearch}|${libraryVersion}`;
    panel.innerHTML = results.length
      ? results.map((t, i) => tvTrackRow(t, i, true)).join("")
      : `<p class="hint">Aucun résultat.</p>`;
    panel.querySelectorAll("[data-tv-id]").forEach((node) => {
      node.addEventListener("click", (e) => {
        if (openMenuFromDots(e)) return;
        playFromResults(node.dataset.tvId, results.map((t) => t.id));
      });
    });
    markTVPanel(panel);
    return;
  }

  kick.textContent = "Titres de l'album";
  if (!album) {
    titleEl.textContent = "Aucun album";
    subEl.textContent = "Ajoute un dossier pour commencer.";
    panel.dataset.shown = "";
    panel.innerHTML = "";
    return;
  }
  titleEl.textContent = album.name;
  const total = album.tracks.reduce((sum, t) => sum + (t.duration_ms || 0), 0);
  subEl.textContent = `${album.artist ? escapeHtml(album.artist) + " · " : ""}${countLabel(album.tracks.length)} · ${formatTime(total)}`;
  const key = `${album.key}|${libraryVersion}|${state.settings.show_covers}`;
  if (panel.dataset.shown === key && panel.querySelector("[data-tv-id]")) return markTVPanel(panel);
  panel.dataset.shown = key;
  panel.innerHTML = album.tracks.map((t, i) => tvTrackRow(t, i, false)).join("");
  panel.querySelectorAll("[data-tv-id]").forEach((node) => {
    node.addEventListener("click", (e) => {
      if (openMenuFromDots(e)) return;
      playIds(album.tracks.map((t) => t.id), { startId: node.dataset.tvId });
    });
  });
  markTVPanel(panel);
}

function renderTV() {
  const box = el("carousel");
  if (!box || !state.settings || state.settings.mode !== "tv") return;
  const albums = albumList();
  const album = tvCurrentAlbum();
  const playing = isPlaying();

  // Halo d'ambiance aux couleurs de l'album sélectionné.
  const root = el("compact");
  if (album && root) {
    const hue = hueFor(album.key);
    root.style.setProperty("--tv-g1", `hsla(${hue}, 70%, 45%, .20)`);
    root.style.setProperty("--tv-g2", `hsla(${(hue + 45) % 360}, 70%, 45%, .14)`);
  }

  const key = `${libraryVersion}|${state.settings.show_covers}|${album ? album.key : ""}`;
  if (key !== box.dataset.shown || !box.firstElementChild) {
    box.dataset.shown = key;
    box.replaceChildren();
    if (!album) {
      box.innerHTML = `<div class="car-cover now">${icon("note3", 40)}</div>`;
    } else {
      const n = albums.length;
      const idx = albums.findIndex((a) => a.key === album.key);
      for (const offset of [-2, -1, 0, 1, 2]) {
        if (n === 1 && offset !== 0) continue;
        const a = albums[(((idx + offset) % n) + n) % n];
        const node = document.createElement("div");
        node.className = `car-cover ${offset === 0 ? "now" : "side"} p${offset}`;
        node.dataset.coverSize = offset === 0 ? "l" : "s";
        node.title = a.name;
        fillCover(node, a.coverTrack || a.tracks[0], false);
        if (offset === 0 && playing) {
          node.classList.add("playing");
          const eq = document.createElement("span");
          eq.className = "playing-eq";
          eq.innerHTML = ICONS.waveform;
          node.appendChild(eq);
        }
        node.addEventListener("click", () => {
          if (offset === 0) playIds(a.tracks.map((t) => t.id));
          else {
            state.tvAlbum = a.key;
            renderTV();
          }
        });
        box.appendChild(node);
      }
    }
    el("comp-title").textContent = album ? album.name : "Rien en cours";
    el("comp-artist").textContent = album
      ? `${album.artist || "—"}${album.year ? " · " + album.year : ""}`
      : "Choisis un album dans ta bibliothèque";
  } else {
    const nowNode = box.querySelector(".car-cover.now");
    if (nowNode) {
      nowNode.classList.toggle("playing", playing);
      let eq = nowNode.querySelector(".playing-eq");
      if (playing && !eq) {
        eq = document.createElement("span");
        eq.className = "playing-eq";
        eq.innerHTML = ICONS.waveform;
        nowNode.appendChild(eq);
      } else if (!playing && eq) {
        eq.remove();
      }
    }
  }
  renderTVPanel(album);
}

function selectTVAlbum(delta) {
  const albums = albumList();
  if (!albums.length) return;
  const cur = tvCurrentAlbum();
  const i = albums.findIndex((a) => a.key === cur.key);
  const n = albums.length;
  state.tvAlbum = albums[(((i + delta) % n) + n) % n].key;
  renderTV();
}

function playTVAlbum() {
  const album = tvCurrentAlbum();
  if (album) playIds(album.tracks.map((t) => t.id));
}

function tickTVClock() {
  const t = el("tv-clock-time");
  if (!t) return;
  const d = new Date();
  t.textContent = `${String(d.getHours()).padStart(2, "0")}:${String(d.getMinutes()).padStart(2, "0")}`;
  const date = el("tv-clock-date");
  if (date) date.textContent = d.toLocaleDateString("fr-FR", { weekday: "long", day: "numeric", month: "long" });
}


/* ============================================================
   Lecture
   ============================================================ */

/// Le lecteur actif. Pendant un fondu enchaîné, l'autre lecteur finit de s'éteindre.
let audio = Sound.element;

/// Vrai quand le cœur lit la musique (Linux) : la page n'est qu'un écran et une
/// télécommande. Elle peut être fermée sans couper le son (barre du système).
let NATIVE = false;

/// Télécommande du lecteur du cœur, avec les mêmes propriétés qu'un lecteur <audio>
/// (lecture, position, durée) : le reste de la page s'en sert sans le savoir.
/// La position avance toute seule entre deux nouvelles du cœur (une par seconde).
const nativeMedia = {
  paused: true,
  duration: NaN,
  pos: 0,
  at: 0,
  /// Vitesse à laquelle la position avance (vitesse de lecture choisie).
  rate: 1,
  /// Morceau que le cœur joue (même s'il a disparu de la bibliothèque entre-temps).
  id: null,
  get currentTime() {
    if (this.paused) return this.pos;
    const t = this.pos + ((performance.now() - this.at) / 1000) * this.rate;
    return isFinite(this.duration) ? Math.min(t, this.duration) : t;
  },
  set currentTime(v) {
    this.pos = Math.max(0, v);
    this.at = performance.now();
    invoke("player_seek", { ms: Math.round(this.pos * 1000) }).catch(() => {});
  },
  play() {
    flushNativeQueue();
    this.at = performance.now();
    this.paused = false;
    invoke("player_set_playing", { playing: true }).catch(() => {});
    renderPlayState();
    return Promise.resolve();
  },
  pause() {
    if (!this.paused) this.pos = this.currentTime;
    this.paused = true;
    invoke("player_set_playing", { playing: false }).catch(() => {});
    renderPlayState();
  },
  update(s) {
    const before = this.currentTime;
    const pos = s.position_ms / 1000;
    // La position interpolée a pu prendre quelques centièmes d'avance : on ne la fait
    // pas reculer pour si peu (les paroles s'éteindraient puis se rallumeraient).
    const keep = !s.changed && s.playing && !this.paused && before - pos > 0 && before - pos < 0.25;
    this.paused = !s.playing;
    this.pos = keep ? before : pos;
    if (typeof s.rate === "number" && s.rate > 0) this.rate = s.rate;
    this.at = performance.now();
    this.id = s.id || null;
    // Durée pas encore lue par le cœur : celle des tags, sinon la barre disparaîtrait.
    const track = s.id ? trackById(s.id) : null;
    const ms = s.duration_ms > 0 ? s.duration_ms : (track && track.duration_ms) || 0;
    this.duration = ms > 0 ? ms / 1000 : NaN;
  },
};

/// Pendant la reprise d'une page rouverte, la file locale n'est pas encore la bonne :
/// rien n'est envoyé au cœur, qui garde la sienne.
let nativeAdopting = false;
/// Dernier statut reçu : les statuts arrivés en retard (d'un autre fil) sont ignorés.
let lastSeq = -1;
/// Morceau demandé au cœur, pas encore confirmé.
let nativeExpect = null;

/// Passe la lecture au cœur. Renvoie vrai si une lecture y était déjà en cours
/// (page rouverte depuis la barre du système) : la page reprend alors son état.
async function enableNative() {
  nativeAdopting = true;
  try {
    if (!NATIVE) {
      NATIVE = true;
      Sound.useNative({
        media: nativeMedia,
        setVolume: (volume, muted) => invoke("player_volume", { volume, muted }).catch(() => {}),
      });
      audio = nativeMedia;
      await listen("player", (event) => onNativeStatus(event.payload));
      await listen("player-error", (event) => toast(String(event.payload)));
      // Vitesse, tonalité, réverbération : selon les greffons GStreamer présents.
      const caps = await invoke("player_caps").catch(() => null);
      if (caps) soundCaps = { tempo: !!caps.tempo, linked: !!caps.vinyl, reverb: !!caps.reverb };
      nativeMedia.rate = soundRate();
      updateSoundBadge();
    }
    const snap = await invoke("player_snapshot").catch(() => null);
    // Volume et son coupé : ceux du cœur, qui ont pu changer pendant que la page était fermée.
    if (snap && typeof snap.volume === "number") {
      Sound.adopt(snap.volume, !!snap.muted);
      // Le curseur et les réglages suivent, sinon le prochain réglage renverrait l'ancien volume.
      state.settings.volume = Math.round(snap.volume * 100);
      const slider = el("volume");
      if (slider) {
        slider.value = String(state.settings.volume);
        slider.style.setProperty("--p", `${state.settings.volume}%`);
      }
    } else {
      Sound.configure(state.settings);
    }
    refreshToggles();
    if (!snap || !snap.status.id) return false;
    state.queue = snap.ids;
    const at = snap.ids[snap.status.index] === snap.status.id ? snap.status.index : snap.ids.indexOf(snap.status.id);
    state.queueIndex = Math.max(0, at);
    state.shuffle = snap.shuffle;
    state.repeat = snap.repeat;
    if (typeof snap.status.seq === "number") lastSeq = snap.status.seq;
    nativeMedia.update(snap.status);
    refreshToggles();
    renderAll();
    return true;
  } finally {
    nativeAdopting = false;
    clearTimeout(queueTimer);
    queueTimer = null;
    pushedQueue = queueKey();
  }
}

/// Lecture ou pause affichées dans les listes et le carrousel (seulement au changement).
let listPlaying = null;
function renderPlayState() {
  updateVisual();
  markPlaylists();
  const playing = isPlaying();
  if (playing === listPlaying) return;
  listPlaying = playing;
  renderTV();
  renderLibrary();
}

/// Nouvelles du lecteur du cœur : position, lecture/pause, changement de morceau.
function onNativeStatus(s) {
  if (typeof s.seq === "number") {
    if (s.seq <= lastSeq) return;
    lastSeq = s.seq;
  }
  // Un morceau vient d'être demandé : les nouvelles des autres (encore en route) ne
  // touchent ni l'horloge ni l'affichage, sinon la page reviendrait un instant en arrière.
  if (nativeExpect) {
    if (s.id === nativeExpect.id || performance.now() > nativeExpect.until) nativeExpect = null;
    else return;
  }
  const hadDuration = nativeMedia.duration;
  nativeMedia.update(s);
  // Le morceau du cœur fait foi : la page s'y recale, changement annoncé ou non.
  if (s.id && currentId() !== s.id) {
    const i = state.queue[s.index] === s.id ? s.index : state.queue.indexOf(s.id);
    if (i >= 0) {
      state.queueIndex = i;
      renderAll();
    }
  } else if (s.changed) {
    renderAll();
  }
  if (s.id && !(hadDuration > 0) && nativeMedia.duration > 0) learnDuration(nativeMedia, s.id);
  updateProgress();
  renderPlayState();
}

/// La file envoyée au cœur en dernier : il ne la reçoit que si elle a changé.
let pushedQueue = "";
let queueTimer = null;

function queueKey() {
  return `${state.queue.length}|${state.queue.join("\n")}|${state.shuffle}|${state.repeat}`;
}

function sendNativeQueue() {
  queueTimer = null;
  const key = queueKey();
  if (key === pushedQueue) return;
  pushedQueue = key;
  invoke("player_queue", {
    ids: state.queue,
    index: Math.max(0, state.queueIndex),
    shuffle: state.shuffle,
    repeat: state.repeat,
  }).catch(() => {});
}

/// File modifiée (ajout, retrait, ordre, aléatoire, répétition) : le cœur suit.
function syncNativeQueue() {
  if (!NATIVE || nativeAdopting) return;
  clearTimeout(queueTimer);
  queueTimer = setTimeout(sendNativeQueue, 80);
}

/// Une file en attente d'envoi part tout de suite (avant Suivant, Lecture…).
function flushNativeQueue() {
  if (!NATIVE || nativeAdopting || !queueTimer) return;
  clearTimeout(queueTimer);
  sendNativeQueue();
}

/// Sous Linux, le lecteur audio de WebKitGTK n'accepte pas asset:// : on lui donne
/// l'adresse file:// du morceau. Ailleurs (WebView2), le protocole d'asset fonctionne.
const LINUX_WEBKIT = /Linux/.test(navigator.userAgent) && !/Android/.test(navigator.userAgent) && !window.chrome;

// Sous Windows, les fichiers viennent d'une autre origine (asset) : le traitement du son
// et la capture d'images de vidéo demandent le CORS, que le protocole d'asset accorde.
if (!LINUX_WEBKIT) Sound.players.forEach((p) => (p.crossOrigin = "anonymous"));

/// Durée inconnue des tags (fichier sans en-tête complet) : on garde celle du lecteur.
function learnDuration(media, id = null) {
  const track = id ? trackById(id) : currentTrack();
  if (!track || track.duration_ms > 0 || !isFinite(media.duration) || media.duration <= 0) return;
  track.duration_ms = Math.round(media.duration * 1000);
  invoke("set_duration", { id: track.id, durationMs: track.duration_ms }).catch(() => {});
  libraryVersion += 1;
  renderLibrary();
  renderQueue();
}

function startPlayback() {
  Sound.resume();
  audio.play().catch(() => {});
}

/// Notification du système pour un nouveau morceau, quand Écho n'est pas au premier plan.
function notifyTrack(track) {
  if (NATIVE || !state.settings.notify || document.hasFocus()) return;
  invoke("notify_track", { title: track.title, body: track.artist || "Écho" }).catch(() => {});
}

/// Morceaux muets sautés d'affilée : au-delà de la taille de la file, on s'arrête.
let silentSkips = 0;

function mediaSrc(path) {
  if (!LINUX_WEBKIT) return convertFileSrc(path);
  return "file://" + path.split("/").map(encodeURIComponent).join("/");
}

function isPlaying() {
  const track = currentTrack();
  if (!track) return false;
  return !audio.paused;
}

function playFromList(index) {
  state.queue = [...state.listOrder];
  state.queueIndex = index;
  playCurrent();
}

function playFromResults(id, ids) {
  state.queue = [...ids];
  state.queueIndex = Math.max(0, ids.indexOf(id));
  playCurrent();
}

function buildQueueFromLibrary(startId) {
  const list = visibleTracks().map((t) => t.id);
  if (!list.includes(startId)) list.unshift(startId);
  state.queue = list;
  state.queueIndex = list.indexOf(startId);
}




function playCurrent({ autoplay = true } = {}) {
  const track = currentTrack();
  if (!track) return;
  // Vidéo sans son : on dit pourquoi elle est sautée (téléchargement incomplet…).
  // (Lecteur du cœur : c'est lui qui le dit, une seule fois.)
  if (track.has_audio === false && autoplay && !NATIVE) toast(`« ${track.title} » est sauté. ${silentReason(track)}`);
  if (NATIVE) {
    // Le cœur lit, enchaîne (et saute lui-même les vidéos muettes), prévient le
    // système et retient la position.
    const resume = state.resuming && state.resuming.id === track.id && state.settings.remember_position ? state.resuming.position : null;
    state.resuming = null;
    nativeMedia.update({ playing: autoplay, position_ms: resume || 0, duration_ms: track.duration_ms || 0 });
    // Les nouvelles de l'ancien morceau encore en route ne doivent pas faire revenir la page.
    nativeExpect = { id: track.id, until: performance.now() + 1500 };
    clearTimeout(queueTimer);
    queueTimer = null;
    pushedQueue = queueKey();
    invoke("player_play", {
      ids: state.queue,
      index: Math.max(0, state.queueIndex),
      autoplay,
      startMs: resume,
      shuffle: state.shuffle,
      repeat: state.repeat,
    }).catch(() => {});
    renderAll();
    return;
  }
  if (track.has_audio === false) {
    // Vidéo téléchargée sans son : rien à écouter, on passe à la suivante.
    if (autoplay && silentSkips < state.queue.length) {
      silentSkips += 1;
      setTimeout(() => step(1, true), 0);
    }
    return;
  }
  silentSkips = 0;
  Sound.cancelFade();
  const token = ++playToken;
  const begin = () => {
    // Un autre morceau a été lancé entre-temps : celui-ci n'est plus d'actualité.
    if (token !== playToken) return;
    audio = Sound.element;
    audio.src = playableSrc(track);
    Sound.beginTrack(track.id, track.gain_db || 0);
    if (autoplay) {
      startPlayback();
      notifyTrack(track);
    }
    if (state.resuming && state.resuming.id === track.id && state.settings.remember_position) {
      const target = state.resuming.position;
      state.resuming = null;
      const media = audio;
      const apply = () => {
        if (isFinite(media.duration) && media.duration > 0) {
          media.currentTime = Math.min(target / 1000, Math.max(0, media.duration - 1));
        }
        media.removeEventListener("loadedmetadata", apply);
      };
      media.addEventListener("loadedmetadata", apply);
    }
    // Le suivant est préparé pendant l'écoute : il démarrera sans attendre.
    prepareAudio(trackById(state.queue[(state.queueIndex + 1) % Math.max(1, state.queue.length)]));
  };
  if (needsAudioCopy(track)) prepareAudio(track).then(begin);
  else begin();
  pushNowPlaying(track);
  pushPlayback(true);
  renderAll();
}

/// Linux : un clip est lu par sa piste audio seule (copie préparée par le cœur), sinon
/// le lecteur de WebKit décoderait aussi toute la vidéo, pour rien.
const audioPaths = new Map();
let playToken = 0;

function needsAudioCopy(track) {
  return !NATIVE && LINUX_WEBKIT && !!track && track.video && track.has_audio !== false && !audioPaths.has(track.id);
}

function playableSrc(track) {
  const copy = LINUX_WEBKIT && track.video ? audioPaths.get(track.id) : null;
  return mediaSrc(copy || track.path);
}

/// Copies en cours de préparation : une seule demande par morceau.
const audioPending = new Map();

function prepareAudio(track) {
  if (!needsAudioCopy(track)) return Promise.resolve();
  if (!audioPending.has(track.id)) {
    const job = invoke("audio_source", { id: track.id })
      .then((path) => {
        if (path && path !== track.path) audioPaths.set(track.id, path);
      })
      .catch(() => {})
      .finally(() => audioPending.delete(track.id));
    audioPending.set(track.id, job);
  }
  return audioPending.get(track.id);
}

function togglePlay() {
  const track = currentTrack();
  // Le cœur joue un morceau qui a quitté la bibliothèque (rescan) : pause quand même.
  if (!track && NATIVE && nativeMedia.id) {
    if (audio.paused) startPlayback();
    else audio.pause();
    return;
  }
  if (!track) {
    if (state.listOrder.length) playFromList(0);
    return;
  }
  if (audio.paused) startPlayback();
  else audio.pause();
}

/// Fondu enchaîné : quelques secondes avant la fin, le morceau suivant démarre
/// sur l'autre lecteur pendant que celui-ci s'éteint.
function maybeCrossfade() {
  const seconds = state.settings.crossfade || 0;
  if (NATIVE || !seconds || Sound.fading || audio.paused || state.repeat === "one") return;
  const duration = audio.duration;
  if (!isFinite(duration) || duration < seconds * 3 || duration - audio.currentTime > seconds) return;
  const i = EchoLogic.nextIndex(playContext(), true);
  if (i < 0 || i === state.queueIndex) return;
  const next = trackById(state.queue[i]);
  if (!next || next.has_audio === false) return;
  if (state.shuffle) shuffleBag.history.push(state.queueIndex);
  state.queueIndex = i;
  Sound.other.src = playableSrc(next);
  audio = Sound.crossfade(seconds);
  prepareAudio(trackById(state.queue[(i + 1) % state.queue.length]));
  Sound.beginTrack(next.id, next.gain_db || 0);
  startPlayback();
  notifyTrack(next);
  pushNowPlaying(next);
  pushPlayback(true);
  renderAll();
}

/// Mémoire de l'aléatoire : repart de zéro dès que la file change.
let shuffleBag = EchoLogic.freshBag(null);

function playContext() {
  // Nouvelle file : nouvelle tournée. Un simple ajout (même début, plus long) la garde.
  if (shuffleBag.queue !== state.queue) {
    const old = shuffleBag.queue;
    const extended = old && state.queue.length > old.length && old.every((id, i) => state.queue[i] === id);
    if (extended) shuffleBag.queue = state.queue;
    else shuffleBag = EchoLogic.freshBag(state.queue);
  }
  return { n: state.queue.length, index: state.queueIndex, shuffle: state.shuffle, repeat: state.repeat, bag: shuffleBag };
}

function step(delta, auto = false) {
  if (NATIVE && state.queue.length) {
    flushNativeQueue();
    invoke("player_step", { delta }).catch(() => {});
    return;
  }
  if (state.queue.length === 0) {
    if (state.listOrder.length) playFromList(0);
    return;
  }
  const ctx = playContext();
  if (delta > 0) {
    const i = EchoLogic.nextIndex(ctx, auto);
    if (i < 0) {
      audio.pause();
      return;
    }
    if (i === state.queueIndex) {
      // « Un titre » : on rejoue sans recharger le fichier.
      audio.currentTime = 0;
      startPlayback();
      return;
    }
    if (state.shuffle) shuffleBag.history.push(state.queueIndex);
    state.queueIndex = i;
  } else {
    // Précédent, au milieu d'un titre : on revient d'abord au début, comme les autres lecteurs.
    if (!auto && mediaEl().currentTime > 3) {
      mediaEl().currentTime = 0;
      return;
    }
    state.queueIndex = EchoLogic.prevIndex(ctx);
  }
  playCurrent();
}

/* ---------------- avancement ---------------- */

let lastProgressPush = 0;
let lastSavedPosition = 0;

/// Dernier état affiché sur les boutons lecture (null : jamais dessinés).
let lastPlayingShown = null;

/// Regroupe les événements de défilement : une liste n'est redessinée qu'une fois par image.
function onFrame(draw) {
  let queued = false;
  return () => {
    if (queued) return;
    queued = true;
    requestAnimationFrame(() => {
      queued = false;
      draw();
    });
  };
}

/// Texte réécrit seulement s'il change (rien à repeindre sinon).
function setText(node, text) {
  if (node && node.textContent !== text) node.textContent = text;
}

/// Barre fine (compacte, minimaliste) : elle glisse d'une seconde à l'autre, mais saute
/// sans animation en arrière ou sur un grand écart (nouveau morceau, saut).
function setBar(bar, ratio) {
  if (!bar) return;
  const fill = bar.firstElementChild;
  const next = ratio * 100;
  const prev = parseFloat(fill.style.width) || 0;
  fill.style.transition = next >= prev && next - prev < 3 ? "" : "none";
  fill.style.width = `${next}%`;
}

function updateProgress() {
  const track = currentTrack();
  const media = audio;
  const dur = media.duration || 0;
  const ratio = !state.seeking && isFinite(dur) && dur > 0 ? media.currentTime / dur : null;
  const now = media.currentTime || 0;

  if (ratio !== null) {
    const seek = el("seek");
    if (seek) {
      seek.value = String(Math.round(ratio * 1000));
      seek.style.setProperty("--p", `${(ratio * 100).toFixed(2)}%`);
    }
    setBar(el("comp-bar"), ratio);
  }

  const nowText = formatTime(now * 1000);
  const totalText = formatTime((dur || 0) * 1000);
  // Pendant un glisser de la barre, le temps affiché est celui du curseur.
  if (!state.seeking) ["time-now", "comp-now"].forEach((id) => setText(el(id), nowText));
  ["time-total", "comp-total"].forEach((id) => setText(el(id), totalText));

  if (document.body.classList.contains("rp-open") && state.rpTab === "apercu") paintRPLyricsPreview();
  const playing = !media.paused;
  // Les boutons ne changent qu'au passage lecture ↔ pause, pas à chaque seconde.
  if (playing !== lastPlayingShown) {
    lastPlayingShown = playing;
    document.querySelectorAll(".ctl-play, .play-big").forEach((b) => b.classList.toggle("is-playing", playing));
    // Infobulle et nom accessible suivent l'état, sur tous les boutons lecture.
    const label = playing ? "Pause" : "Lecture";
    ["btn-play", "comp-play"].forEach((id) => {
      const b = el(id);
      if (!b) return;
      b.title = label;
      b.setAttribute("aria-label", label);
    });
    const compPlay = el("comp-play");
    if (compPlay) {
      compPlay.innerHTML = icon(playing ? "pause" : "play", 20);
      compPlay.classList.toggle("is-playing", playing);
    }
  }

  if (playing) {
    const stamp = Date.now();
    if (stamp - lastProgressPush > 5000) {
      lastProgressPush = stamp;
      pushPlayback();
    }
    if (stamp - lastSavedPosition > 15000) {
      lastSavedPosition = stamp;
      saveProgress(true);
    }
  }
}

function seekToRatio(ratio) {
  const media = mediaEl();
  const dur = media.duration || 0;
  if (dur > 0) media.currentTime = Math.min(Math.max(0, ratio), 1) * dur;
}

function bindBar(node) {
  if (!node) return;
  // La barre se comporte comme un curseur : elle reçoit le focus et les flèches.
  node.tabIndex = 0;
  node.setAttribute("role", "slider");
  node.setAttribute("aria-label", "Position dans le morceau");
  node.addEventListener("click", (e) => {
    const rect = node.getBoundingClientRect();
    seekToRatio((e.clientX - rect.left) / rect.width);
  });
  node.addEventListener("keydown", (e) => {
    if (e.code !== "ArrowLeft" && e.code !== "ArrowRight") return;
    e.preventDefault();
    e.stopPropagation();
    const media = mediaEl();
    const dur = media.duration || 0;
    if (!dur) return;
    seekToRatio(media.currentTime / dur + (e.code === "ArrowRight" ? 0.05 : -0.05));
  });
}

/* ---------------- touches média ---------------- */

let lastPositionPush = 0;

function pushNowPlaying(track) {
  if (!track) {
    invoke("set_now_playing", { title: "", artist: "", album: "", cover: null, durationMs: 0 }).catch(() => {});
    return;
  }
  invoke("set_now_playing", {
    title: track.title,
    artist: track.artist || "",
    album: track.album || "",
    cover: track.cover || null,
    durationMs: track.duration_ms || 0,
  }).catch(() => {});
}

function pushPlayback(force = false) {
  if (NATIVE) return;
  const track = currentTrack();
  const media = audio;
  const now = Date.now();
  if (!force && now - lastPositionPush < 5000) return;
  lastPositionPush = now;
  invoke("set_playback", {
    playing: !media.paused && !!track,
    positionMs: Math.round((media.currentTime || 0) * 1000),
  }).catch(() => {});
}

function saveProgress(force = false) {
  if (NATIVE) return;
  const track = currentTrack();
  const media = audio;
  if (!state.settings.resume_last && !force) return;
  invoke("save_progress", {
    trackId: track ? track.id : null,
    positionMs: Math.round((media.currentTime || 0) * 1000),
    playing: !media.paused && !!track,
  }).catch(() => {});
}

async function bindMediaKeys() {
  await listen("media-control", (event) => {
    const media = mediaEl();
    // Les actions avec une valeur arrivent sous la forme « action:millisecondes ».
    const [action, raw] = String(event.payload).split(":");
    const ms = Number(raw);
    if (action === "set-position" && isFinite(ms)) {
      seekTo(ms / 1000);
    } else if (action === "seek-by" && isFinite(ms)) {
      seekTo(media.currentTime + ms / 1000);
    } else if (action === "quit") {
      saveProgress(true);
      invoke("quit_app").catch(() => {});
      return;
    }
    switch (action) {
      case "play":
        startPlayback();
        break;
      case "pause":
        media.pause();
        break;
      case "toggle":
        togglePlay();
        break;
      case "stop":
        media.pause();
        media.currentTime = 0;
        break;
      case "next":
        step(1);
        break;
      case "previous":
        step(-1);
        break;
      case "seek-forward":
        seekTo(media.currentTime + state.settings.skip_seconds);
        break;
      case "seek-backward":
        media.currentTime = Math.max(0, media.currentTime - state.settings.skip_seconds);
        break;
      default:
        break;
    }
    pushPlayback(true);
  });
}

/* ============================================================
   Affichage général
   ============================================================ */

/// Dernier morceau affiché : une pochette ne s'anime que quand le morceau change.
let lastNowId = null;
let lastCarouselId = null;

/// Rejoue une animation CSS sur un élément (la classe est retirée puis remise).
function playAnim(node, cls) {
  if (document.body.dataset.anim === "off") return;
  // Élément caché : rien à animer (et l'animation se rejouerait à son retour).
  if (!node || !node.getClientRects().length) return;
  node.classList.remove(cls);
  void node.offsetWidth;
  node.classList.add(cls);
  // Classe retirée à la fin : sinon l'animation repart quand l'élément réapparaît.
  node.addEventListener("animationend", () => node.classList.remove(cls), { once: true });
}

/* ============================================================
   Panneau de droite : aperçu, file d'attente, écoutés récemment
   ============================================================ */

let rpRecentIds = [];
let rpFileKey = "";
let rpRecentMemo = { key: "", list: [] };

function relTime(ms) {
  if (!ms) return "";
  const s = (Date.now() - ms) / 1000;
  if (s < 90) return "à l'instant";
  if (s < 3600) return `il y a ${Math.max(1, Math.round(s / 60))} min`;
  if (s < 86400) return `il y a ${Math.round(s / 3600)} h`;
  if (s < 172800) return "hier";
  if (s < 30 * 86400) return `il y a ${Math.round(s / 86400)} j`;
  return new Date(ms).toLocaleDateString("fr-FR", { day: "numeric", month: "short", year: "numeric" });
}

function fmtDateAdded(ms) {
  return ms ? new Date(ms).toLocaleDateString("fr-FR", { day: "numeric", month: "short", year: "numeric" }) : "—";
}

function miniRowHTML(t, when = "", isCur = false, qIndex = null) {
  const feat = t.featured && t.featured.length ? `<span class="feat-badge">E</span>` : "";
  return `<button type="button" class="mini-row${isCur ? " is-current" : ""}" data-mini-track="${escapeHtml(t.id)}"${qIndex !== null ? ` data-qindex="${qIndex}"` : ""}>
    <span class="thumb" data-cover-id="${escapeHtml(t.id)}"></span>
    <span class="mini-text"><span class="t1">${escapeHtml(t.title)}</span><span class="t2">${feat}${escapeHtml(t.artist || "—")}${t.featured && t.featured.length ? " ft. " + escapeHtml(t.featured.join(", ")) : ""}</span></span>
    ${when ? `<span class="when">${escapeHtml(when)}</span>` : ""}
    ${qIndex !== null && !isCur ? `<span class="rm" data-qrm="${qIndex}" role="button" aria-label="Retirer de la file" title="Retirer de la file">${icon("close", 14)}</span>` : ""}
  </button>`;
}

function paintMiniCovers(scope) {
  (scope || document).querySelectorAll("[data-cover-id]").forEach((node) => {
    const t = trackById(node.dataset.coverId);
    if (t) fillCover(node, t, false);
  });
}

function renderRPApercu() {
  const t = currentTrack();
  const cover = el("rp-cover");
  if (!t) {
    cover.style.background = "";
    cover.innerHTML = icon("note3", 44);
    el("rp-title").textContent = "Rien en cours";
    el("rp-artist-btn2").textContent = "Lance un morceau pour le voir ici";
    el("rp-badges").innerHTML = "";
    el("rp-next").innerHTML = `<p class="hint" style="padding:6px 4px">La suite de la file apparaîtra ici.</p>`;
    paintRPLyricsPreview();
    return;
  }
  fillCover(cover, t, false);
  el("rp-title").textContent = t.title;
  const mainArtist = (t.artists && t.artists[0]) || t.artist || "—";
  el("rp-artist-btn2").textContent = `${mainArtist}${t.featured && t.featured.length ? " ft. " + t.featured.join(", ") : ""}`;
  const plays = trackPlayCount(t);
  el("rp-badges").innerHTML = `
    <span class="np-badge">${icon("queue", 13)}${plays ? `${plays} écoute${plays > 1 ? "s" : ""}` : "Jamais écouté"}</span>
    <span class="np-badge">${icon("dashboard", 13)}${t.duration_ms ? formatTime(t.duration_ms) : "—"}</span>
    <span class="np-badge">Ajouté le ${fmtDateAdded(t.mtime)}</span>
    <span class="np-badge">${escapeHtml(t.album || "Sans album")}</span>`;
  el("rp-album-btn").disabled = !albumGroups().byTrack.get(t.id);
  paintRPLyricsPreview();
  const q = state.queue;
  const next = [];
  for (let i = state.queueIndex + 1; i < Math.min(q.length, state.queueIndex + 4); i++) {
    const nt = trackById(q[i]);
    if (nt) next.push({ i, t: nt });
  }
  el("rp-next").innerHTML = next.length
    ? next.map(({ i, t: nt }) => miniRowHTML(nt, "", false, i)).join("")
    : `<p class="hint" style="padding:6px 4px">Rien ensuite : la file est terminée.</p>`;
  paintMiniCovers(el("rp-next"));
}

function paintRPLyricsPreview() {
  const now = el("rp-lyr-now");
  if (!now) return;
  const next = el("rp-lyr-next");
  const t = currentTrack();
  if (!t) {
    setText(now, "Aucun morceau en cours");
    setText(next, "");
    return;
  }
  if (lyricsFor !== t.id) {
    setText(now, "Chargement des paroles…");
    setText(next, "");
    loadLyrics(false).catch(() => {});
    return;
  }
  if (lyricsLines && lyricsLines.length) {
    let idx = lyricsActive;
    if (idx < 0) {
      const anchors = lyricsData ? lyricsData.anchors : [];
      const time = EchoLogic.lyricTime(anchors, mediaEl().currentTime * 1000) + 180;
      let lo = 0, hi = lyricsLines.length - 1;
      idx = -1;
      while (lo <= hi) {
        const mid = (lo + hi) >> 1;
        if (lyricsLines[mid].ms <= time) {
          idx = mid;
          lo = mid + 1;
        } else hi = mid - 1;
      }
    }
    setText(now, idx >= 0 ? lyricsLines[idx].text || "♪" : "…");
    setText(next, idx + 1 < lyricsLines.length ? lyricsLines[idx + 1].text : "");
    return;
  }
  if (lyricsData && lyricsData.plain) {
    if (!lyricsPlainLines) lyricsPlainLines = lyricsData.plain.split(/\r?\n/).filter(Boolean);
    setText(now, lyricsPlainLines[0] || "");
    setText(next, lyricsPlainLines[1] || "");
    return;
  }
  setText(now, "Aucune parole trouvée pour ce morceau.");
  setText(next, "");
}

function renderRPFile() {
  const q = state.queue;
  const i = state.queueIndex;
  // Même fenêtre de file que le rendu précédent : rien à reconstruire (les pochettes
  // déjà posées restent, pas de clignotement à chaque changement de morceau).
  const from = Math.max(0, i - 1);
  const key = `${i}|${q.length}|${libraryVersion}|${q.slice(from, i + 201).join("\u0001")}`;
  if (key === rpFileKey && el("rp-qnext").dataset.rendered === "1") return;
  rpFileKey = key;
  const nowT = i >= 0 && q[i] ? trackById(q[i]) : null;
  el("rp-qnow").innerHTML = nowT
    ? miniRowHTML(nowT, "", true, i)
    : `<p class="hint" style="padding:6px 4px">Rien en cours de lecture.</p>`;
  const nextIdx = [];
  for (let k = i + 1; k < q.length && nextIdx.length < 200; k++) {
    const t = trackById(q[k]);
    if (t) nextIdx.push({ k, t });
  }
  el("rp-qnext-title").textContent = q.length > i + 1 ? `Ensuite · ${q.length - i - 1} titres` : "Ensuite";
  el("rp-qnext").innerHTML = nextIdx.length
    ? nextIdx.map(({ k, t }) => miniRowHTML(t, "", false, k)).join("") + (q.length - i - 1 > nextIdx.length ? `<p class="hint" style="padding:6px 10px">…et ${q.length - i - 1 - nextIdx.length} de plus dans la file.</p>` : "")
    : `<p class="hint" style="padding:6px 4px">File vide après ce morceau.</p>`;
  el("rp-qnext").dataset.rendered = "1";
  paintMiniCovers(el("rp-file"));
}

function renderRPRecents() {
  // Le tri des 30 dernières écoutes ne change qu'après une écoute comptée ou une
  // nouvelle bibliothèque : entre les deux, on réutilise la liste calculée.
  const key = `${libraryVersion}|${statsVersion}`;
  if (rpRecentMemo.key !== key) {
    const rec = audioTracks()
      .filter((t) => trackLastPlay(t) > 0)
      .sort((a, b) => trackLastPlay(b) - trackLastPlay(a))
      .slice(0, 30);
    rpRecentMemo = { key, list: rec.map((t) => [t.id, trackLastPlay(t)]) };
  }
  rpRecentIds = rpRecentMemo.list.map(([id]) => id);
  el("rp-recents-list").innerHTML = rpRecentMemo.list.length
    ? rpRecentMemo.list.map(([id, last]) => {
        const t = trackById(id);
        return t ? miniRowHTML(t, relTime(last), id === currentId()) : "";
      }).join("")
    : `<p class="hint" style="padding:6px 4px">Aucune écoute récente pour l'instant.</p>`;
  paintMiniCovers(el("rp-recents-list"));
}

function renderRPanel() {
  const panel = el("rpanel");
  if (!panel) return;
  const tab = state.rpTab || "file";
  document.querySelectorAll("[data-rptab]").forEach((b) => b.classList.toggle("on", b.dataset.rptab === tab));
  el("rp-apercu").hidden = tab !== "apercu";
  el("rp-file").hidden = tab !== "file";
  el("rp-recents").hidden = tab !== "recents";
  if (tab === "apercu") renderRPApercu();
  else if (tab === "file") renderRPFile();
  else renderRPRecents();
}

function setRPanel(open, tab) {
  if (tab) {
    state.rpTab = tab;
    savePref("echo.rpTab", tab);
  }
  document.body.classList.toggle("rp-open", open);
  const btn = el("btn-rpanel");
  if (btn) {
    btn.classList.toggle("is-on", open);
    btn.setAttribute("aria-pressed", String(open));
    btn.title = open ? "Masquer le panneau latéral" : "File d'attente, détails et écoutés récemment";
  }
  savePref("echo.rpOpen", open ? "1" : "0");
  if (open) renderRPanel();
}


function renderNowPlaying() {
  const track = currentTrack();
  if ((track ? track.id : null) !== lastNowId) {
    // Premier affichage (démarrage, page rouverte) : pas d'animation de changement.
    const animate = lastNowId !== null;
    lastNowId = track ? track.id : null;
    if (lyricsOpen) loadLyrics();
    if (animate) {
      playAnim(el("mini-cover"), "swap");
      ["mini-title", "mini-artist", "tv-now-title"].forEach((id) => playAnim(el(id), "swap-text"));
    }
  }
  renderLove();
  const miniCover = el("mini-cover");

  el("mini-title").textContent = track ? track.title : "Aucun morceau";
  el("mini-artist").textContent = track ? track.artist || "—" : "—";
  // Mode TV : le gros titre reste celui de l'album sélectionné (renderTV) ; le morceau
  // en cours s'affiche dans sa ligne dédiée, égaliseur allumé quand ça joue.
  const tvNow = el("tv-now");
  if (tvNow) {
    tvNow.hidden = !track;
    el("tv-now-title").textContent = track ? `${track.title} — ${track.artist || "—"}` : "";
    const eq = el("tv-eq");
    if (eq) eq.hidden = !isPlaying();
  }

  if (track) {
    fillCover(miniCover, track);
  } else if (miniCover) {
    delete miniCover.dataset.shown;
    delete miniCover.dataset.coverOf;
    miniCover.style.background = "";
    miniCover.innerHTML = "";
  }
  markHome();
}

let bannerDismissed = null;

function renderAll() {
  const audios = audioTracks().length;
  const count = el("track-count");
  // Pendant une analyse, la pastille parle ; le compteur garde son dernier nombre.
  setText(count, countLabel(audios));

  el("empty").hidden = state.folders.length > 0;
  const banner = el("banner");
  const missingKey = state.foldersMissing.join("\n");
  // Une fois fermé, le bandeau ne revient que si la liste des dossiers manquants change.
  if (state.foldersMissing.length && missingKey !== bannerDismissed) {
    banner.hidden = false;
    el("banner-text").textContent =
      state.foldersMissing.length === 1
        ? `Dossier introuvable : ${state.foldersMissing[0]}`
        : `${state.foldersMissing.length} dossiers sont introuvables.`;
  } else {
    banner.hidden = true;
  }

  renderLibrary();
  if (state.view === "home") renderHome();
  renderPins();
  if (document.body.classList.contains("rp-open")) renderRPanel();
  renderQueue();
  renderNowPlaying();
  renderTV();
  updateProgress();
  markPlaylists();
  // Le panneau du son suit le morceau en cours (son volume propre).
  if (!el("sound-pop").hidden && soundPopFor !== currentId()) renderSoundPop();
}

function switchView(view) {
  state.view = view;
  document.querySelectorAll(".nav-item").forEach((b) => b.classList.toggle("is-active", b.dataset.view === view));
  document.querySelectorAll(".view").forEach((v) => v.classList.toggle("is-active", v.id === `view-${view}`));
  syncSettingsNav();
  if (view === "settings" && settingsPanelDirty) refreshSettingsPanel();
  if (view === "home") renderHome();
  if (view === "library") renderLibrary();
  if (view === "playlists") renderPlaylists();
  updateVisual();
}

/* ---------------- surfaces superposées ---------------- */

const HOMES = new Map();

/// Remet un élément à sa place d'origine dans la page.
function returnHome(node) {
  const home = HOMES.get(node);
  if (home && home.isConnected) {
    home.appendChild(node);
    return;
  }
  // Pas d'emplacement connu : on ne supprime jamais un panneau de l'interface.
  if (node.id === "settings-panel") el("settings-host-normal").appendChild(node);
  else if (node.id === "library-panel") el("view-library").appendChild(node);
  else if (node.id === "queue-box") el("home-scroll").appendChild(node);
  else if (node.id === "playlists-panel") el("view-playlists").appendChild(node);
  else node.remove();
}

function openSheet(node, title, { flush = false } = {}) {
  if (node && !HOMES.has(node) && node.parentElement) HOMES.set(node, node.parentElement);
  const body = el("sheet-body");
  // Un panneau déjà ouvert retourne chez lui avant d'être remplacé, sinon il serait perdu.
  const previous = body.firstElementChild;
  if (previous && previous !== node) returnHome(previous);
  el("sheet-title").textContent = title;
  body.classList.toggle("flush", flush);
  if (node) body.replaceChildren(node);
  el("sheet").hidden = false;
  requestAnimationFrame(() => {
    if (node && node.id === "library-panel") renderLibrary();
    if (node && node.id === "playlists-panel") renderPlaylists();
    if (node && node.id === "settings-panel" && settingsPanelDirty) refreshSettingsPanel();
    updateVisual();
  });
}

function closeSheet() {
  const body = el("sheet-body");
  const node = body.firstElementChild;
  if (node) returnHome(node);
  el("sheet").hidden = true;
  updateVisual();
}

/// « Aucun morceau », « 1 morceau », « 12 morceaux ».
function countLabel(n, zero = "Aucun morceau") {
  return n ? `${n} morceau${n > 1 ? "x" : ""}` : zero;
}

function toast(text) {
  let node = el("toast");
  if (!node) {
    node = document.createElement("div");
    node.id = "toast";
    // Au-dessus de tout (paroles, éditeur, fenêtres superposées) et lu par les lecteurs d'écran.
    node.className = "banner toast";
    node.setAttribute("role", "status");
    node.setAttribute("aria-live", "polite");
    document.body.appendChild(node);
  }
  node.textContent = text;
  node.hidden = false;
  clearTimeout(node._timer);
  // Le temps de lire : un message long reste affiché plus longtemps.
  node._timer = setTimeout(() => (node.hidden = true), Math.max(3200, text.length * 55));
}

/// Annule la boîte de dialogue ouverte (Échap) : renvoie « non ».
let modalCancel = null;

function ask(title, text, options, { input = null } = {}) {
  return new Promise((resolve) => {
    el("modal-title").textContent = title;
    el("modal-text").textContent = text;
    const field = el("modal-input");
    field.hidden = input === null;
    field.value = input ?? "";
    field.onkeydown = (e) => {
      if (e.key === "Enter") {
        e.preventDefault();
        finish(true);
      }
    };
    const actions = el("modal-actions");
    actions.replaceChildren();
    const finish = (value) => {
      el("modal").hidden = true;
      modalCancel = null;
      // Avec un champ : la valeur saisie si l'on valide, null sinon.
      resolve(input === null ? value : value ? field.value.trim() : null);
    };
    options.forEach((option) => {
      const btn = document.createElement("button");
      btn.className = option.primary ? "primary-btn" : "ghost-btn";
      btn.textContent = option.label;
      btn.addEventListener("click", () => finish(option.value));
      actions.appendChild(btn);
    });
    modalCancel = () => finish(false);
    el("modal").hidden = false;
    if (input !== null) {
      field.focus();
      field.select();
    }
  });
}

/* ---------------- modifier un morceau ---------------- */

/// Morceau en cours d'édition : valeurs d'origine et choix faits dans la fenêtre.
let editing = null;

const DEFAULT_COVER = "linear-gradient(140deg, var(--accent), var(--accent2))";

function paintEditCover(coverName, pickedPath = null) {
  const node = el("edit-cover");
  if (pickedPath) {
    node.style.background = `var(--cover-bg) url("${convertFileSrc(pickedPath)}") center / cover no-repeat`;
    return;
  }
  if (!coverName) {
    node.style.background = DEFAULT_COVER;
    return;
  }
  const editingId = editing && editing.id;
  coverSrc(coverName).then((url) => {
    // Un autre morceau a été ouvert entre-temps : sa pochette ne doit pas être remplacée.
    if (!editing || editing.id !== editingId) return;
    node.style.background = url ? `var(--cover-bg) url("${url}") center / cover no-repeat` : DEFAULT_COVER;
  });
}

async function openEditor(track) {
  if (!track) return;
  let original = null;
  try {
    original = await invoke("track_original", { id: track.id });
  } catch (err) {
    console.error(err);
  }
  if (!original) {
    toast("Ce morceau n'est plus dans la bibliothèque.");
    return;
  }
  editing = { id: track.id, original, pickedCover: null, clearCover: false };
  el("edit-title").value = track.title || "";
  el("edit-artist").value = track.artist || "";
  el("edit-album").value = track.album || "";
  paintEditCover(track.cover);
  el("edit-dialog").hidden = false;
  el("edit-title").focus();
}

function closeEditor() {
  el("edit-dialog").hidden = true;
  editing = null;
}

function bindEditor() {
  el("edit-close").addEventListener("click", closeEditor);
  el("edit-cancel").addEventListener("click", closeEditor);
  el("edit-dialog").addEventListener("click", (e) => {
    if (e.target === el("edit-dialog")) closeEditor();
  });

  el("edit-cover").addEventListener("click", async () => {
    if (!editing) return;
    const picked = await openDialog({
      multiple: false,
      title: "Choisir une image de pochette",
      filters: [{ name: "Images", extensions: ["jpg", "jpeg", "png", "webp", "gif"] }],
    }).catch(() => null);
    if (!picked) return;
    editing.pickedCover = typeof picked === "string" ? picked : picked.path;
    editing.clearCover = false;
    // L'image peut venir de n'importe quel dossier : le cœur l'autorise pour l'aperçu.
    await invoke("allow_preview", { path: editing.pickedCover }).catch(() => {});
    paintEditCover(null, editing.pickedCover);
  });

  el("edit-online").addEventListener("click", () => {
    if (!editing) return;
    const track = trackById(editing.id);
    if (track) openCoverPicker(track, { fromEditor: true });
  });

  // Rétablir l'original : on remet les champs et on retire toutes les corrections.
  el("edit-reset").addEventListener("click", () => {
    if (!editing) return;
    el("edit-title").value = editing.original.title;
    el("edit-artist").value = editing.original.artist;
    el("edit-album").value = editing.original.album;
    editing.pickedCover = null;
    editing.clearCover = true;
    paintEditCover(editing.original.cover);
  });

  el("edit-form").addEventListener("submit", async (e) => {
    e.preventDefault();
    if (!editing) return;
    if (!el("edit-title").value.trim()) {
      el("edit-title").focus();
      toast("Le titre ne peut pas être vide.");
      return;
    }
    el("edit-save").disabled = true;
    try {
      const updated = await invoke("edit_track", {
        id: editing.id,
        title: el("edit-title").value,
        artist: el("edit-artist").value,
        album: el("edit-album").value,
        coverPath: editing.pickedCover,
        clearCover: editing.clearCover,
      });
      const edited = editing.id;
      closeEditor();
      replaceTrack(updated);
      // Si le morceau modifié joue, la barre des médias du système suit la correction.
      if (currentId() === edited) pushNowPlaying(currentTrack());
      toast("Morceau mis à jour.");
    } catch (err) {
      toast(String(err));
    } finally {
      el("edit-save").disabled = false;
    }
  });

  // Clic droit sur n'importe quel morceau (liste, file, playlist, vue minimaliste) : son menu.
  document.addEventListener("contextmenu", (e) => {
    const node = e.target.closest("[data-track-id], [data-tv-id]");
    if (!node) return;
    const track = trackById(node.dataset.trackId || node.dataset.minId);
    if (!track) return;
    e.preventDefault();
    openTrackMenu(track, e.clientX, e.clientY, {
      playlist: node.dataset.playlist || null,
      queueAt: node.dataset.queueIndex !== undefined ? Number(node.dataset.queueIndex) : -1,
    });
  });
}

/* ---------------- pochettes en ligne ---------------- */

/// Fenêtre de choix ouverte : le morceau, la sortie voulue, et la recherche en cours.
let coverPick = null;

const RELEASE_KIND = { album: "Album", ep: "EP", single: "Single", other: "Sortie" };

/// Comme le réglage « Auto » du cœur : l'album s'il est dans les tags (et n'est pas le titre).
function preferFor(track) {
  const pref = state.settings.covers_prefer;
  if (pref === "album" || pref === "single") return pref;
  const album = normalize(track.album).trim();
  const generic = ["", "youtube", "unknown", "unknown album", "album inconnu", "inconnu", "single", "singles"];
  return !generic.includes(album) && album !== normalize(track.title).trim() && !/ (single|ep)$/.test(album) ? "album" : "single";
}

function openCoverPicker(track, { fromEditor = false } = {}) {
  if (!track) return;
  coverPick = { track, prefer: preferFor(track), fromEditor, seq: 0, candidates: null };
  setText(el("cover-query"), `${track.artist || "Artiste inconnu"} — ${track.title}`);
  el("cover-dialog").hidden = false;
  el("cover-close").focus();
  loadCoverChoices();
}

function closeCoverPicker() {
  el("cover-dialog").hidden = true;
  coverPick = null;
}

async function loadCoverChoices() {
  const pick = coverPick;
  if (!pick) return;
  const seq = ++pick.seq;
  pick.candidates = null;
  for (const b of el("cover-prefer").querySelectorAll("button")) b.classList.toggle("on", b.dataset.prefer === pick.prefer);
  const grid = el("cover-grid");
  grid.innerHTML = `<div class="cover-wait"><span class="spinner" aria-hidden="true"></span>Recherche des pochettes…</div>`;
  const stale = () => coverPick !== pick || pick.seq !== seq;
  let result;
  try {
    result = await invoke("cover_candidates", { id: pick.track.id, prefer: pick.prefer });
  } catch (err) {
    if (!stale()) grid.innerHTML = `<div class="cover-wait">${escapeHtml(String(err))}</div>`;
    return;
  }
  if (stale()) return;
  if (!result.candidates.length) {
    grid.innerHTML = `<div class="cover-wait">Aucune pochette trouvée pour ce morceau. Vérifie l'artiste et le titre (clic droit → Modifier le morceau).</div>`;
    return;
  }
  pick.candidates = result.candidates;
  grid.innerHTML = result.candidates
    .map((c, i) => {
      const kind = RELEASE_KIND[c.kind] || "Sortie";
      const label = `${kind}${c.year ? ` · ${c.year}` : ""}`;
      return `<button type="button" class="cover-choice" data-choice="${i}" title="${escapeHtml(`${c.artist} — ${c.title}`)}" aria-label="${escapeHtml(`${label} : ${c.title}`)}">
        <span class="cover-img" style="background-image:url('${escapeHtml(convertFileSrc(c.thumb))}')"></span>
        <span class="cover-meta"><b>${escapeHtml(label)}</b><span>${escapeHtml(c.title)}</span></span>
      </button>`;
    })
    .join("");
}

function bindCoverPicker() {
  el("cover-close").addEventListener("click", closeCoverPicker);
  // Une image du disque : l'éditeur du morceau s'ouvre avec la fenêtre de choix.
  el("cover-file").addEventListener("click", () => {
    const track = coverPick && coverPick.track;
    const fromEditor = coverPick && coverPick.fromEditor;
    closeCoverPicker();
    if (!track) return;
    if (!fromEditor) openEditor(track);
    el("edit-cover").click();
  });
  el("cover-dialog").addEventListener("click", (e) => {
    if (e.target === el("cover-dialog")) closeCoverPicker();
  });
  el("cover-prefer").addEventListener("click", (e) => {
    const btn = e.target.closest("[data-prefer]");
    if (!btn || !coverPick || coverPick.prefer === btn.dataset.prefer) return;
    coverPick.prefer = btn.dataset.prefer;
    loadCoverChoices();
  });
  el("cover-grid").addEventListener("click", async (e) => {
    const btn = e.target.closest("[data-choice]");
    const pick = coverPick;
    if (!btn || !pick || !pick.candidates) return;
    const choice = pick.candidates[Number(btn.dataset.choice)];
    const buttons = [...el("cover-grid").querySelectorAll("button")];
    buttons.forEach((b) => (b.disabled = true));
    btn.classList.add("busy");
    try {
      const updated = await invoke("use_online_cover", { id: pick.track.id, url: choice.full });
      replaceTrack(updated);
      // Ouverte depuis « Modifier » : l'aperçu suit, et l'enregistrement garde cette pochette.
      if (pick.fromEditor && editing && editing.id === updated.id) {
        editing.pickedCover = null;
        editing.clearCover = false;
        paintEditCover(updated.cover);
      }
      if (currentId() === updated.id) pushNowPlaying(currentTrack());
      closeCoverPicker();
      toast("Pochette mise à jour.");
    } catch (err) {
      toast(String(err));
      buttons.forEach((b) => (b.disabled = false));
      btn.classList.remove("busy");
    }
  });
}

/* ---------------- doublons ---------------- */

let dupBusy = false;
/// Résultat de la dernière recherche : les masquages le modifient sur place.
let dupData = null;

function formatSize(bytes) {
  if (!bytes) return "";
  const mo = bytes / (1024 * 1024);
  return mo >= 1 ? `${mo.toFixed(mo >= 100 ? 0 : 1).replace(".", ",")} Mo` : `${Math.max(1, Math.round(bytes / 1024))} Ko`;
}

async function openDuplicates() {
  el("dup-dialog").hidden = false;
  el("dup-close").focus();
  await renderDuplicates();
}

function closeDuplicates() {
  el("dup-dialog").hidden = true;
}

async function renderDuplicates() {
  const body = el("dup-body");
  body.innerHTML = `<div class="cover-wait"><span class="spinner" aria-hidden="true"></span>Recherche des doublons…</div>`;
  try {
    const [groups, hidden] = await Promise.all([invoke("find_duplicates"), invoke("hidden_tracks")]);
    dupData = { groups, hidden };
  } catch (err) {
    body.innerHTML = `<div class="cover-wait">${escapeHtml(String(err))}</div>`;
    return;
  }
  if (el("dup-dialog").hidden) return;
  paintDuplicates();
}

/// Dessine les doublons connus, en gardant la position du défilement.
function paintDuplicates() {
  const body = el("dup-body");
  const scroll = body.scrollTop;
  const { groups, hidden } = dupData;
  const advised = groups.filter((g) => !g.mixed).flatMap((g) => g.items.filter((i) => !i.keep).map((i) => i.id));
  const row = (i, mixed) => {
    const meta = [i.format, formatSize(i.size), i.duration_ms ? formatTime(i.duration_ms) : ""].filter(Boolean).join(" · ");
    const badge = i.keep ? `<span class="dup-keep">Meilleure qualité</span>` : mixed && i.video ? `<span class="dup-kind">Clip</span>` : "";
    return `<div class="dup-row">
      <div class="dup-text">
        <div class="dup-line"><b>${escapeHtml(meta)}</b>${badge}</div>
        <div class="dup-path" title="${escapeHtml(i.path)}"><bdi>${escapeHtml(i.path)}</bdi></div>
      </div>
      <button type="button" class="ghost-btn" data-hide="${escapeHtml(i.id)}">Masquer</button>
    </div>`;
  };
  const list = groups
    .map(
      (g) => `<div class="dup-group">
        <div class="dup-name">${escapeHtml(g.items[0].title)} <span>— ${escapeHtml(g.items[0].artist || "Artiste inconnu")}</span></div>
        ${g.mixed ? `<div class="dup-note">Le même morceau en audio et en clip : garde les deux si tu regardes le clip.</div>` : ""}
        ${g.items.map((i) => row(i, g.mixed)).join("")}
      </div>`
    )
    .join("");
  const hiddenList = hidden.length
    ? `<div class="dup-section">
        <div class="dup-section-head"><b>Morceaux masqués (${hidden.length})</b><button type="button" class="ghost-btn" data-show-all>Tout réafficher</button></div>
        ${hidden
          .map(
            (h) => `<div class="dup-row"><div class="dup-text"><div class="dup-line"><b>${escapeHtml(h.title)}</b> — ${escapeHtml(h.artist || "—")}</div><div class="dup-path" title="${escapeHtml(h.path)}"><bdi>${escapeHtml(h.path)}</bdi></div></div>
              <button type="button" class="ghost-btn" data-show="${escapeHtml(h.id)}">Réafficher</button></div>`
          )
          .join("")}
      </div>`
    : "";
  body.innerHTML = groups.length
    ? `<div class="dup-top"><span>${groups.length} morceau${groups.length > 1 ? "x" : ""} en plusieurs exemplaires.</span>${
        advised.length ? `<button type="button" class="primary-btn" data-hide-advised>Masquer les ${advised.length} moins bons</button>` : ""
      }</div>${list}${hiddenList}`
    : `<div class="cover-wait">Aucun doublon dans ta bibliothèque.</div>${hiddenList}`;
  body.dataset.advised = JSON.stringify(advised);
  body.scrollTop = scroll;
}

async function setHidden(ids, hidden) {
  if (dupBusy || !ids.length) return;
  dupBusy = true;
  try {
    const snap = await invoke("set_hidden", { ids, hidden });
    applySnapshot(snap);
    toast(hidden ? `${countLabel(ids.length)} masqué${ids.length > 1 ? "s" : ""}.` : `${countLabel(ids.length)} réaffiché${ids.length > 1 ? "s" : ""}.`);
  } catch (err) {
    toast(String(err));
    dupBusy = false;
    return;
  }
  dupBusy = false;
  if (!dupData) return renderDuplicates();
  // La liste est mise à jour sur place : pas de nouvelle recherche, pas de saut en haut.
  const set = new Set(ids);
  if (hidden) {
    for (const g of dupData.groups) {
      for (const i of g.items.filter((i) => set.has(i.id))) {
        dupData.hidden.push({ id: i.id, title: i.title, artist: i.artist, path: i.path });
      }
      g.items = g.items.filter((i) => !set.has(i.id));
    }
    dupData.groups = dupData.groups.filter((g) => g.items.length > 1);
    paintDuplicates();
  } else {
    // Un morceau réaffiché peut reformer un groupe : là, une nouvelle recherche s'impose.
    await renderDuplicates();
  }
}

function bindDuplicates() {
  el("dup-close").addEventListener("click", closeDuplicates);
  el("dup-dialog").addEventListener("click", async (e) => {
    if (e.target === el("dup-dialog")) return closeDuplicates();
    const hide = e.target.closest("[data-hide]");
    if (hide) return setHidden([hide.dataset.hide], true);
    const show = e.target.closest("[data-show]");
    if (show) return setHidden([show.dataset.show], false);
    if (e.target.closest("[data-show-all]")) {
      const ids = [...el("dup-body").querySelectorAll("[data-show]")].map((b) => b.dataset.show);
      return setHidden(ids, false);
    }
    if (e.target.closest("[data-hide-advised]")) {
      const ids = JSON.parse(el("dup-body").dataset.advised || "[]");
      const ok = await ask(
        `Masquer ${countLabel(ids.length)} ?`,
        "Pour chaque doublon, le fichier de meilleure qualité reste dans la bibliothèque. Les autres sont masqués, sans être supprimés : tu peux les réafficher ici.",
        [
          { label: "Annuler", value: false },
          { label: "Masquer", value: true, primary: true },
        ]
      );
      if (ok) setHidden(ids, true);
    }
  });
}

/* ---------------- visualiseur ---------------- */

const VISUAL_BANDS = 32;
const visual = {
  /// Valeurs affichées (lissées) et dernières reçues, de 0 à 1.
  shown: new Float32Array(VISUAL_BANDS),
  target: new Float32Array(VISUAL_BANDS),
  /// Spectre demandé au lecteur du cœur.
  asked: false,
  raf: 0,
  last: 0,
  received: 0,
  colors: null,
};

/// Toile à l'écran, selon la disposition : « Écouter » (normale), sous le titre
/// (compacte), au-dessus de la barre de lecture (minimaliste), ou les paroles.
function visualCanvases() {
  if (!state.settings || state.settings.visualizer === "off" || document.hidden) return [];
  if (lyricsOpen) return [el("visual-lyrics")];
  if (!el("sheet").hidden) return [];
  // Le spectre se dessine dans le Mode TV ; en vue Normale il ne sert que pour les paroles.
  return document.body.dataset.mode === "tv" ? [el("visual-compact")] : [];
}

/// Allume le visualiseur s'il est à l'écran et que la musique joue ; sinon il retombe
/// doucement puis s'arrête (le cœur ne calcule plus le spectre).
function updateVisual() {
  const canvases = visualCanvases();
  const want = canvases.length > 0 && isPlaying();
  if (NATIVE && want !== visual.asked) {
    visual.asked = want;
    invoke("player_visual", { on: want }).catch(() => {});
  }
  if (!want) visual.target.fill(0);
  if (canvases.length && !visual.raf) visual.raf = requestAnimationFrame(drawVisual);
}

function drawVisual(now) {
  visual.raf = 0;
  const canvases = visualCanvases();
  if (!canvases.length) return;
  const playing = isPlaying();
  // 30 images par seconde suffisent (le spectre arrive 20 fois par seconde) : deux
  // fois moins de dessin, et un mouvement plus posé.
  if (now - visual.last < 30) {
    visual.raf = requestAnimationFrame(drawVisual);
    return;
  }
  visual.last = now;
  // Lecture dans la page (Windows) : le spectre vient de la chaîne Web Audio.
  if (!NATIVE && playing && !Sound.spectrum(visual.target)) visual.target.fill(0);
  let energy = 0;
  for (let i = 0; i < VISUAL_BANDS; i++) {
    const t = visual.target[i];
    const v = visual.shown[i];
    // Montée franche mais amortie, descente lente : le rythme se lit sans à-coups.
    visual.shown[i] = v + (t - v) * (t > v ? 0.35 : 0.1);
    energy += visual.shown[i];
  }
  const style = state.settings.visualizer;
  for (const canvas of canvases) paintVisual(canvas, style);
  // Tout est retombé et rien ne joue : on s'arrête là.
  if (playing || energy > 0.01) visual.raf = requestAnimationFrame(drawVisual);
}

function paintVisual(canvas, style) {
  const dpr = window.devicePixelRatio || 1;
  const w = Math.round(canvas.clientWidth * dpr);
  const h = Math.round(canvas.clientHeight * dpr);
  if (!w || !h) return;
  if (canvas.width !== w || canvas.height !== h) {
    canvas.width = w;
    canvas.height = h;
  }
  const g = canvas.getContext("2d");
  g.clearRect(0, 0, w, h);
  // Couleurs du thème lues une seule fois (pas à chaque image) : remises à zéro
  // quand le thème ou la palette changent.
  if (!visual.colors) {
    const css = getComputedStyle(document.body);
    visual.colors = [css.getPropertyValue("--accent").trim() || "#38bdf8", css.getPropertyValue("--accent2").trim() || "#8b5cf6"];
  }
  const gradKey = `${w}|${visual.colors[0]}|${visual.colors[1]}`;
  if (visual.gradKey !== gradKey) {
    const grad = g.createLinearGradient(0, 0, w, 0);
    grad.addColorStop(0, visual.colors[0]);
    grad.addColorStop(1, visual.colors[1]);
    visual.grad = grad;
    visual.gradKey = gradKey;
  }
  g.fillStyle = visual.grad;
  // Transparence dessinée dans la toile (pas d'opacité CSS à recomposer).
  g.globalAlpha = canvas.id === "visual-lyrics" ? 0.35 : 0.75;
  const n = VISUAL_BANDS;
  if (style === "wave") {
    // Onde : une courbe lisse qui passe par chaque bande, remplie jusqu'en bas.
    g.beginPath();
    g.moveTo(0, h);
    const step = w / (n - 1);
    let px = 0;
    let py = h - visual.shown[0] * h * 0.92;
    g.lineTo(px, py);
    for (let i = 1; i < n; i++) {
      const x = i * step;
      const y = h - visual.shown[i] * h * 0.92;
      g.quadraticCurveTo(px, py, (px + x) / 2, (py + y) / 2);
      px = x;
      py = y;
    }
    g.lineTo(w, py);
    g.lineTo(w, h);
    g.closePath();
    g.globalAlpha *= 0.7;
    g.fill();
    g.globalAlpha = 1;
    return;
  }
  const gap = Math.max(2, Math.round(w / n / 4));
  const bar = (w - gap * (n - 1)) / n;
  const r = Math.min(bar / 2, 3 * dpr);
  for (let i = 0; i < n; i++) {
    const bh = Math.max(2 * dpr, visual.shown[i] * h * 0.95);
    const x = i * (bar + gap);
    const y = h - bh;
    g.beginPath();
    if (g.roundRect) g.roundRect(x, y, bar, bh, [r, r, 0, 0]);
    else g.rect(x, y, bar, bh);
    g.fill();
  }
  g.globalAlpha = 1;
}

async function bindVisual() {
  // Spectre envoyé par le cœur (Linux), vingt fois par seconde pendant la lecture.
  await listen("spectrum", (event) => {
    const bands = event.payload || [];
    for (let i = 0; i < VISUAL_BANDS; i++) visual.target[i] = (bands[i] || 0) / 255;
    visual.received = performance.now();
    if (!visual.raf && visualCanvases().length) visual.raf = requestAnimationFrame(drawVisual);
  });
  document.addEventListener("visibilitychange", updateVisual);
}

/* ---------------- menu d'un morceau ---------------- */

/* ---------------- vitesse, tonalité, réverbération, volume du morceau ---------------- */

/// Ce que le lecteur sait faire : la vitesse en gardant la voix (`tempo`), la vitesse
/// avec la tonalité qui suit, comme un disque (`linked`), la réverbération. Celui du
/// cœur (Linux) dépend des greffons GStreamer installés ; la page (Windows) sait tout.
let soundCaps = { tempo: true, linked: true, reverb: true };

const SOUND_PRESETS = [
  { id: "normal", label: "Normal", speed: 1, pitch_linked: false, reverb: 0 },
  { id: "slowed", label: "Slowed + reverb", speed: 0.85, pitch_linked: true, reverb: 35 },
  { id: "spedup", label: "Sped up", speed: 1.2, pitch_linked: true, reverb: 0 },
];

function frNum(n, digits = 2) {
  return n.toLocaleString("fr-FR", { minimumFractionDigits: digits, maximumFractionDigits: digits });
}

/// Vitesse à laquelle la musique avance vraiment (la vidéo des clips la suit).
function soundRate() {
  const s = state.settings;
  if (!s) return 1;
  const linked = s.pitch_linked && soundCaps.linked;
  if (!soundCaps.tempo && !linked) return 1;
  return s.speed || 1;
}

/// Tonalité entendue, en demi-tons : celle d'un disque joué plus vite ou plus lentement.
function soundSemitones() {
  const s = state.settings;
  return s.pitch_linked && soundCaps.linked ? 12 * Math.log2(s.speed || 1) : 0;
}

/// Préréglage qui correspond aux réglages actuels, s'il y en a un.
function currentPreset() {
  const s = state.settings;
  const linked = !!(s.pitch_linked && soundCaps.linked);
  return SOUND_PRESETS.find((p) => Math.abs(p.speed - s.speed) < 0.001 && p.reverb === s.reverb && p.pitch_linked === linked) || null;
}

function semitoneLabel(v) {
  const r = Math.round(v * 10) / 10;
  if (!r) return "d'origine";
  const n = Math.abs(r);
  return `${r > 0 ? "+" : "−"}${frNum(n, Number.isInteger(n) ? 0 : 1)} demi-ton${n >= 2 ? "s" : ""}`;
}

function dbLabel(v) {
  if (!v) return "0 dB";
  return `${v > 0 ? "+" : "−"}${frNum(Math.abs(v), Number.isInteger(v) ? 0 : 1)} dB`;
}

/// Petit repère sur les boutons du son : vitesse changée, effet actif.
function updateSoundBadge() {
  const s = state.settings;
  if (!s) return;
  const speed = soundRate();
  const effect = speed !== 1 || (soundCaps.reverb && s.reverb > 0);
  const badge = el("sound-badge");
  if (badge) {
    badge.hidden = !effect;
    badge.textContent = speed !== 1 ? `${frNum(speed)}×` : "";
    badge.classList.toggle("dot", speed === 1);
  }
  for (const id of ["btn-sound", "comp-sound"]) {
    const btn = el(id);
    if (btn) btn.classList.toggle("is-on", effect);
  }
}

/// Fond d'un curseur rempli depuis son milieu (tonalité, volume) ou depuis le début.
function paintRange(input) {
  const min = Number(input.min);
  const max = Number(input.max);
  const p = ((Number(input.value) - min) / (max - min)) * 100;
  const from = input.dataset.center !== undefined ? ((Number(input.dataset.center) - min) / (max - min)) * 100 : 0;
  input.style.setProperty("--a", `${Math.min(from, p)}%`);
  input.style.setProperty("--b", `${Math.max(from, p)}%`);
}

let soundAnchor = null;
let soundPopFor = null;
let gainTimer = null;

function renderSoundPop() {
  const pop = el("sound-pop");
  const s = state.settings;
  const track = currentTrack();
  soundPopFor = track ? track.id : null;
  const linked = s.pitch_linked && soundCaps.linked;
  const speedOk = soundCaps.tempo || linked;
  const preset = currentPreset();
  const gain = track ? track.gain_db || 0 : 0;
  const range = (id, min, max, step, value, extra = "") =>
    `<input type="range" class="snd-range" id="${id}" min="${min}" max="${max}" step="${step}" value="${value}" ${extra} />`;
  pop.innerHTML = `
    <div class="snd-head">
      <div class="snd-title">Vitesse et effets</div>
      <button type="button" class="icon-btn" data-snd="close" title="Fermer" aria-label="Fermer">${icon("close", 16)}</button>
    </div>
    <div class="snd-presets" role="group" aria-label="Préréglages">${SOUND_PRESETS.filter((p) => p.id === "normal" || soundCaps.linked)
      .map((p) => `<button type="button" class="chip${preset === p ? " on" : ""}" data-preset="${p.id}">${p.label}</button>`)
      .join("")}</div>

    <div class="snd-row"><label for="snd-speed">Vitesse</label><output id="snd-speed-out">${frNum(s.speed)}×</output></div>
    ${range("snd-speed", 0.5, 2, 0.05, s.speed, `data-center="1"${speedOk ? "" : " disabled"}`)}
    ${speedOk ? "" : `<p class="snd-hint">La vitesse sans changer la voix demande le greffon GStreamer « scaletempo » (paquet gstreamer1.0-plugins-good). Active « Tonalité liée » pour ralentir comme un disque.</p>`}

    ${soundCaps.linked ? `
    <div class="snd-switch">
      <div><div class="lab">Tonalité liée à la vitesse</div><div class="desc">Comme un disque : plus lent, plus grave. Tonalité : <span id="snd-pitch-out">${semitoneLabel(soundSemitones())}</span>.</div></div>
      <button type="button" role="switch" aria-label="Tonalité liée à la vitesse" aria-checked="${linked}" class="switch${linked ? " on" : ""}" data-snd="linked"><i></i></button>
    </div>` : ""}

    ${soundCaps.reverb ? `
    <div class="snd-row"><label for="snd-reverb">Réverbération</label><output id="snd-reverb-out">${s.reverb ? `${s.reverb} %` : "aucune"}</output></div>
    ${range("snd-reverb", 0, 100, 5, s.reverb)}` : ""}

    <div class="snd-sep"></div>
    <div class="snd-row"><label for="snd-gain">Volume de ce morceau</label><output id="snd-gain-out">${dbLabel(gain)}</output></div>
    ${range("snd-gain", -12, 12, 0.5, gain, `data-center="0"${track ? "" : " disabled"}`)}
    <div class="snd-track">${track ? `${escapeHtml(track.title)}${track.artist ? " — " + escapeHtml(track.artist) : ""} · s'ajoute au volume égal, gardé pour ce morceau` : "Aucun morceau en cours"}</div>

    <div class="snd-foot">
      <span class="snd-keys">Touches <kbd>^</kbd> et <kbd>$</kbd> : vitesse</span>
      <button type="button" class="ghost-btn small" data-snd="reset"${preset && preset.id === "normal" ? " disabled" : ""}>Remettre à la normale</button>
    </div>`;
  pop.querySelectorAll(".snd-range").forEach(paintRange);
}

/// Au-dessus du bouton (barres de lecture en bas), sinon en dessous.
function placeSoundPop() {
  const pop = el("sound-pop");
  if (pop.hidden || !soundAnchor) return;
  placePop(pop, soundAnchor, false);
}

function openSoundPop(anchor) {
  const pop = el("sound-pop");
  if (!pop.hidden && soundAnchor === anchor) return closeSoundPop();
  closeTrackMenu();
  soundAnchor = anchor;
  renderSoundPop();
  pop.hidden = false;
  placeSoundPop();
  playAnim(pop, "menu-in");
  anchor.setAttribute("aria-expanded", "true");
  const first = pop.querySelector(".chip, .snd-range");
  if (first) first.focus({ preventScroll: true });
}

function closeSoundPop() {
  const pop = el("sound-pop");
  if (pop.hidden) return;
  pop.hidden = true;
  if (soundAnchor) {
    soundAnchor.setAttribute("aria-expanded", "false");
    if (pop.contains(document.activeElement)) soundAnchor.focus({ preventScroll: true });
  }
  soundAnchor = null;
}

function setSound(patch) {
  saveSettings(patch, { refresh: false });
  if (!el("sound-pop").hidden) {
    // Les curseurs en cours de geste ne sont pas redessinés : seulement les valeurs.
    const s = state.settings;
    const out = (id, text) => el(id) && (el(id).textContent = text);
    out("snd-speed-out", `${frNum(s.speed)}×`);
    out("snd-pitch-out", semitoneLabel(soundSemitones()));
    out("snd-reverb-out", s.reverb ? `${s.reverb} %` : "aucune");
    const reset = el("sound-pop").querySelector('[data-snd="reset"]');
    const preset = currentPreset();
    if (reset) reset.disabled = !!preset && preset.id === "normal";
    el("sound-pop").querySelectorAll("[data-preset]").forEach((b) => b.classList.toggle("on", !!preset && preset.id === b.dataset.preset));
  }
}

/// Vitesse au clavier (touches à droite du P : ^ et $ en AZERTY, [ et ] en QWERTY).
function nudgeSpeed(delta) {
  const s = state.settings;
  if (!soundCaps.tempo && !(s.pitch_linked && soundCaps.linked)) return;
  const speed = Math.min(2, Math.max(0.5, Math.round((s.speed + delta) * 100) / 100));
  setSound({ speed });
  const slider = el("snd-speed");
  if (slider) {
    slider.value = String(speed);
    paintRange(slider);
  }
  toast(`Vitesse : ${frNum(speed)}×`);
}

async function setTrackGain(track, db) {
  track.gain_db = db;
  if (!NATIVE && track.id === currentId()) Sound.setTrackGain(db);
  clearTimeout(gainTimer);
  gainTimer = setTimeout(() => {
    invoke("set_track_gain", { id: track.id, db }).catch((err) => toast(String(err)));
  }, 200);
}

function bindSound() {
  const pop = el("sound-pop");
  for (const id of ["btn-sound", "comp-sound"]) {
    el(id).addEventListener("click", (e) => {
      e.stopPropagation();
      openSoundPop(e.currentTarget);
    });
  }
  pop.addEventListener("click", (e) => {
    e.stopPropagation();
    const btn = e.target.closest("[data-snd], [data-preset]");
    if (!btn) return;
    if (btn.dataset.preset) {
      const p = SOUND_PRESETS.find((x) => x.id === btn.dataset.preset);
      if (!p) return;
      setSound({ speed: p.speed, pitch_linked: p.pitch_linked && soundCaps.linked, reverb: p.reverb });
      renderSoundPop();
      return;
    }
    switch (btn.dataset.snd) {
      case "close":
        closeSoundPop();
        break;
      case "linked":
        setSound({ pitch_linked: !state.settings.pitch_linked });
        renderSoundPop();
        break;
      case "reset":
        setSound({ speed: 1, pitch_linked: false, reverb: 0 });
        renderSoundPop();
        break;
    }
  });
  // La vitesse ne s'applique qu'après une courte pause du curseur : chaque pas pendant
  // le glissement vaudrait un saut dans le moteur (donc une coupure dans le son).
  let speedTimer = null;
  pop.addEventListener("input", (e) => {
    const input = e.target.closest(".snd-range");
    if (!input) return;
    paintRange(input);
    const v = Number(input.value);
    if (input.id === "snd-speed") {
      const out = el("snd-speed-out");
      if (out) out.textContent = `${frNum(v)}×`;
      clearTimeout(speedTimer);
      speedTimer = setTimeout(() => setSound({ speed: v }), 250);
    }
    else if (input.id === "snd-reverb") setSound({ reverb: v });
    else if (input.id === "snd-gain") {
      const track = currentTrack();
      if (!track) return;
      el("snd-gain-out").textContent = dbLabel(v);
      setTrackGain(track, v);
    }
  });
  // Double-clic sur un curseur : sa valeur d'origine.
  pop.addEventListener("dblclick", (e) => {
    const input = e.target.closest(".snd-range");
    if (!input || input.disabled) return;
    input.value = input.dataset.center !== undefined ? input.dataset.center : input.min;
    input.dispatchEvent(new Event("input", { bubbles: true }));
  });
  document.addEventListener("click", (e) => {
    if (!pop.hidden && !e.target.closest("#sound-pop")) closeSoundPop();
  });
  window.addEventListener("resize", placeSoundPop);
}

function closeTrackMenu() {
  const menu = el("ctx-menu");
  if (menu) menu.hidden = true;
}

/// Insère un morceau dans la file : juste après celui en cours, ou à la fin.
function enqueue(track, next) {
  if (!state.queue.length) {
    state.queue = [track.id];
    state.queueIndex = 0;
    playCurrent();
    return;
  }
  const queue = [...state.queue];
  if (next) queue.splice(state.queueIndex + 1, 0, track.id);
  else queue.push(track.id);
  state.queue = queue;
  renderQueue();
  renderTV();
  toast(next ? "Sera lu juste après." : "Ajouté à la file.");
}

function openTrackMenu(track, x, y, { playlist = null, queueAt = -1 } = {}) {
  const menu = el("ctx-menu");
  // Artistes du morceau (featurings compris) : chacun mène à sa page.
  const seenPeople = new Set();
  const people = [
    ...(track.artists && track.artists.length ? track.artists : track.artist ? [track.artist] : []).map((name) => ({ name, guest: false })),
    ...(track.featured || []).map((name) => ({ name, guest: true })),
  ]
    .map((p) => ({ ...p, key: artistKey(p.name) }))
    .filter((p) => p.key && !seenPeople.has(p.key) && seenPeople.add(p.key));
  const albumKey = albumGroups().byTrack.get(track.id) || null;
  const item = (label, iconName, action, extra = "") =>
    `<button role="menuitem" class="ctx-item${extra}" data-act="${action}">${icon(iconName, 15)}<span>${label}</span></button>`;

  const main = () => {
    menu.innerHTML = `
      <div class="ctx-head"><div class="ctx-title">${escapeHtml(track.title)}</div><div class="ctx-sub">${escapeHtml(track.artist || "—")}</div></div>
      ${item("Lire maintenant", "play", "play")}
      ${item("Lire ensuite", "next", "next")}
      ${item("Ajouter à la file", "queue", "queue")}
      <div class="ctx-sep"></div>
      ${item("Ajouter à une playlist", "playlist", "playlists", " has-sub")}
      ${playlist ? item("Retirer de cette playlist", "close", "remove") : ""}
      ${queueAt >= 0 && queueAt !== state.queueIndex ? item("Retirer de la file", "close", "unqueue") : ""}
      <div class="ctx-sep"></div>
      ${item(isFavorite(track.id) ? "Retirer des favoris" : "Ajouter aux favoris", "heart", "love")}
      ${people.length || albumKey ? `<div class="ctx-sep"></div>` : ""}
      ${albumKey ? item(`Album : ${escapeHtml(track.album)}`, "album", "album") : ""}
      ${people.length ? `${people
        .map((p, i) => `<button role="menuitem" class="ctx-item" data-act="artist" data-i="${i}">${icon("user", 15)}<span>${p.guest ? "Invité : " : ""}${escapeHtml(p.name)}</span></button>`)
        .join("")}` : ""}
      <div class="ctx-sep"></div>
      ${item("Modifier le morceau…", "sliders", "edit")}
      ${item("Chercher une pochette en ligne…", "search", "cover")}`;
  };
  const lists = () => {
    menu.innerHTML = `
      <button class="ctx-item ctx-back" data-act="back">${icon("arrow_left", 15)}<span>Ajouter à une playlist</span></button>
      <div class="ctx-sep"></div>
      ${state.playlists
        .filter((p) => !p.query)
        .map((p) => {
          const has = p.tracks.includes(track.id);
          return `<button role="menuitemcheckbox" aria-checked="${has}" class="ctx-item" data-act="toggle" data-pl="${escapeHtml(p.id)}">${icon(has ? "check" : "playlist", 15)}<span>${escapeHtml(p.name)}</span></button>`;
        })
        .join("")}
      ${item("Nouvelle playlist…", "plus", "new")}`;
  };
  main();

  menu.onclick = async (e) => {
    const btn = e.target.closest("[data-act]");
    if (!btn) return;
    e.stopPropagation();
    switch (btn.dataset.act) {
      case "play":
        closeTrackMenu();
        buildQueueFromLibrary(track.id);
        playCurrent();
        break;
      case "next":
        closeTrackMenu();
        enqueue(track, true);
        break;
      case "queue":
        closeTrackMenu();
        enqueue(track, false);
        break;
      case "playlists":
        lists();
        break;
      case "back":
        main();
        break;
      case "toggle": {
        const list = state.playlists.find((p) => p.id === btn.dataset.pl);
        if (!list) return;
        const had = list.tracks.includes(track.id);
        const before = playlistsCopy();
        list.tracks = had ? list.tracks.filter((id) => id !== track.id) : [...list.tracks, track.id];
        if (await savePlaylists(before)) toast(had ? `Retiré de « ${list.name} ».` : `Ajouté à « ${list.name} ».`);
        lists();
        break;
      }
      case "new": {
        closeTrackMenu();
        const created = await createPlaylist([track.id]);
        if (created) toast(`Ajouté à « ${created.name} ».`);
        break;
      }
      case "remove": {
        closeTrackMenu();
        const list = state.playlists.find((p) => p.id === playlist);
        if (!list) return;
        const before = playlistsCopy();
        list.tracks = list.tracks.filter((id) => id !== track.id);
        await savePlaylists(before);
        break;
      }
      case "unqueue":
        closeTrackMenu();
        removeFromQueue(queueAt);
        break;
      case "edit":
        closeTrackMenu();
        openEditor(track);
        break;
      case "cover":
        closeTrackMenu();
        openCoverPicker(track);
        break;
      case "love":
        closeTrackMenu();
        toggleFavorite(track.id);
        break;
      case "artist": {
        closeTrackMenu();
        const person = people[Number(btn.dataset.i)];
        if (person) openBrowse("artist", person.key);
        break;
      }
      case "album":
        closeTrackMenu();
        openBrowse("album", albumKey);
        break;
    }
  };

  menu.hidden = false;
  // Le menu reste dans la fenêtre, même ouvert près d'un bord.
  const rect = menu.getBoundingClientRect();
  menu.style.left = `${Math.max(8, Math.min(x, innerWidth - rect.width - 8))}px`;
  menu.style.top = `${Math.max(8, Math.min(y, innerHeight - rect.height - 8))}px`;
  playAnim(menu, "menu-in");
  const first = menu.querySelector(".ctx-item");
  if (first) first.focus({ preventScroll: true });
}

/* ---------------- playlists ---------------- */

function newPlaylistId() {
  return `pl-${Date.now().toString(36)}-${Math.random().toString(36).slice(2, 7)}`;
}

/// Enregistre les playlists. Faux en cas d'échec : `previous` (copie d'avant la
/// modification) est alors remis, pour que l'écran ne mente pas.
async function savePlaylists(previous = null) {
  let ok = true;
  try {
    state.playlists = await invoke("save_playlists", { playlists: state.playlists });
  } catch (err) {
    ok = false;
    if (previous) state.playlists = previous;
    toast(`Playlist non enregistrée : ${err}`);
  }
  renderPlaylists();
  return ok;
}

function playlistsCopy() {
  return state.playlists.map((p) => ({ ...p, tracks: [...p.tracks] }));
}

async function createPlaylist(tracks = []) {
  const name = await ask("Nouvelle playlist", "Donne-lui un nom.", [
    { label: "Annuler", value: false },
    { label: "Créer", value: true, primary: true },
  ], { input: `Playlist ${state.playlists.length + 1}` });
  if (!name) return null;
  const list = { id: newPlaylistId(), name, tracks };
  const before = playlistsCopy();
  state.playlists = [...state.playlists, list];
  state.playlistOpen = list.id;
  return (await savePlaylists(before)) ? list : null;
}

/// Morceaux d'une playlist intelligente, recalculés quand la bibliothèque ou les
/// écoutes changent.
const smartMemo = new Map();

function playlistTracks(list) {
  if (list.query) {
    const key = `${libraryVersion}|${statsVersion}|${list.query}`;
    const memo = smartMemo.get(list.id);
    if (memo && memo.key === key) return memo.tracks;
    const tracks = searchTracks(audioTracks(), list.query);
    smartMemo.set(list.id, { key, tracks });
    return tracks;
  }
  return list.tracks.map(trackById).filter(Boolean);
}

/// Enregistre une recherche comme playlist intelligente : elle se remplit seule.
async function createSmartPlaylist(query) {
  const q = query.trim();
  if (!q) return null;
  const name = await ask("Playlist intelligente", "Elle se remplit toute seule avec les morceaux qui répondent à cette recherche, même ceux ajoutés plus tard. Donne-lui un nom.", [
    { label: "Annuler", value: false },
    { label: "Créer", value: true, primary: true },
  ], { input: q.length <= 40 ? q : "Ma sélection" });
  if (!name) return null;
  const list = { id: newPlaylistId(), name, tracks: [], query: q };
  const before = playlistsCopy();
  state.playlists = [...state.playlists, list];
  state.playlistOpen = list.id;
  if (!(await savePlaylists(before))) return null;
  toast(`Playlist intelligente « ${name} » créée.`);
  return list;
}

/* --- playlists automatiques --- */

let statsVersion = 0;
let playedRender = null;

/// Met à jour les compteurs de la colonne des listes, sans toucher au détail ouvert.
function renderPlaylistCounts() {
  const byId = new Map([...state.playlists, ...autoLists()].map((p) => [p.id, p]));
  document.querySelectorAll("#pl-list [data-open]").forEach((item) => {
    const p = byId.get(item.dataset.open);
    const count = item.querySelector(".pl-count");
    if (p && count) setText(count, String(playlistTracks(p).length));
  });
}
let autoMemo = { key: "", lists: [] };

function isFavorite(id) {
  return !!id && state.stats.favorites.includes(id);
}

/// Artistes de la bibliothèque, featurings compris : clé → nom affiché, morceaux à leur
/// nom d'abord, puis ceux où ils sont invités.
function artistIndex() {
  const index = new Map();
  const add = (name, track, guest) => {
    const key = normalize(name).replace(/\s+/g, " ").trim();
    if (!key) return;
    let entry = index.get(key);
    if (!entry) index.set(key, (entry = { key, names: new Map(), main: [], guest: [], seen: new Set() }));
    entry.names.set(name, (entry.names.get(name) || 0) + 1);
    if (entry.seen.has(track.id)) return;
    entry.seen.add(track.id);
    (guest ? entry.guest : entry.main).push(track.id);
  };
  for (const t of state.tracks) {
    const main = t.artists && t.artists.length ? t.artists : t.artist ? [t.artist] : [];
    main.forEach((n) => add(n, t, false));
    (t.featured || []).forEach((n) => add(n, t, true));
  }
  // Le nom le plus fréquent l'emporte (« Kevin MacLeod » plutôt que « KEVIN MACLEOD »).
  for (const entry of index.values()) {
    entry.name = [...entry.names.entries()].sort((a, b) => b[1] - a[1])[0][0];
  }
  return index;
}

function autoLists() {
  const key = `${libraryVersion}|${statsVersion}`;
  if (autoMemo.key === key) return autoMemo.lists;
  const plays = state.stats.plays || {};
  const byTitle = (a, b) => COLLATOR.compare(a.title, b.title);
  const ids = (list) => list.map((t) => t.id);
  const played = state.tracks.filter((t) => plays[t.id] && plays[t.id].count > 0);
  const lists = [
    {
      id: "auto:favorites", auto: true, icon: "heart", name: "Favoris",
      desc: "Les morceaux que tu aimes : le cœur dans la barre de lecture ou le clic droit.",
      tracks: state.stats.favorites.filter((id) => trackById(id)),
    },
    {
      id: "auto:recent", auto: true, icon: "sparkles", name: "Ajoutés récemment",
      desc: "Les 50 derniers fichiers arrivés dans tes dossiers.",
      tracks: ids([...state.tracks].sort((a, b) => (b.mtime || 0) - (a.mtime || 0)).slice(0, 50)),
    },
    {
      id: "auto:top", auto: true, icon: "chart", name: "Les plus écoutés",
      desc: "Ton top 50. Une écoute compte après 30 secondes.",
      tracks: ids([...played].sort((a, b) => plays[b.id].count - plays[a.id].count || byTitle(a, b)).slice(0, 50)),
    },
    {
      id: "auto:history", auto: true, icon: "history", name: "Écoutés récemment",
      desc: "Les 50 derniers morceaux écoutés.",
      tracks: ids([...played].sort((a, b) => plays[b.id].last - plays[a.id].last).slice(0, 50)),
    },
    {
      id: "auto:never", auto: true, icon: "magic", name: "Jamais écoutés",
      desc: "Jusqu'à 300 morceaux de ta bibliothèque qui attendent leur tour.",
      tracks: ids(state.tracks.filter((t) => !plays[t.id] && t.has_audio !== false).sort(byTitle).slice(0, 300)),
    },
  ];
  const artists = [...artistEntries().values()]
    .map((a) => ({ a, count: a.main.length + a.guest.length }))
    .filter(({ count }) => count >= 3)
    .sort((x, y) => y.count - x.count || COLLATOR.compare(x.a.name, y.a.name))
    .slice(0, 40)
    .map(({ a }) => {
      const order = (list) => list.map(trackById).filter(Boolean).sort(byTitle).map((t) => t.id);
      return {
        id: `artist:${a.key}`, auto: true, artist: true, icon: "user", name: a.name,
        desc: a.guest.length
          ? `${countLabel(a.main.length)} à son nom, et ${a.guest.length} en featuring.`
          : "Tous ses morceaux de ta bibliothèque.",
        tracks: [...order(a.main), ...order(a.guest)],
        guests: new Set(a.guest),
      };
    });
  autoMemo = { key, lists: [...lists, ...artists] };
  return autoMemo.lists;
}

function findList(id) {
  return state.playlists.find((p) => p.id === id) || autoLists().find((p) => p.id === id) || null;
}

/// Ouvre une liste (playlist, liste automatique ou artiste) dans la vue Playlists.
function openList(id) {
  state.playlistOpen = id;
  if (document.body.dataset.mode === "normal") {
    closeSheet();
    switchView("playlists");
  } else {
    openSheet(el("playlists-panel"), "Playlists");
    renderPlaylists();
  }
  const item = document.querySelector(`#pl-list [data-open="${CSS.escape(id)}"]`);
  if (item) item.scrollIntoView({ block: "nearest" });
}

async function toggleFavorite(id, on = !isFavorite(id)) {
  if (!id) return;
  try {
    state.stats.favorites = await invoke("set_favorite", { id, on });
  } catch (err) {
    toast(String(err));
    return;
  }
  statsVersion += 1;
  renderLove();
  renderPlaylists();
  toast(on ? "Ajouté aux favoris." : "Retiré des favoris.");
}

function renderLove() {
  const btn = el("btn-love");
  if (!btn) return;
  const id = currentId();
  const on = isFavorite(id);
  btn.disabled = !id;
  btn.classList.toggle("is-on", on);
  btn.setAttribute("aria-pressed", String(on));
  const label = on ? "Retirer des favoris" : "Ajouter aux favoris";
  btn.title = label;
  btn.setAttribute("aria-label", label);
  const rpLove = el("rp-love");
  if (rpLove) {
    rpLove.classList.toggle("is-on", on);
    rpLove.disabled = !id;
    rpLove.title = label;
    rpLove.setAttribute("aria-label", label);
  }
}

function playPlaylist(list, { shuffle = false, startId = null } = {}) {
  const all = playlistTracks(list);
  const tracks = all.filter((t) => t.has_audio !== false);
  if (!tracks.length) {
    toast(all.length ? "Aucun morceau de cette playlist n'a de son (vidéos sans piste son)." : "Cette playlist est vide.");
    return;
  }
  const start = startId ? trackById(startId) : null;
  if (start && start.has_audio === false) {
    toast(`« ${start.title} » : ${silentReason(start)}`);
    return;
  }
  state.queue = tracks.map((t) => t.id);
  state.shuffle = shuffle || state.shuffle;
  state.queueIndex = startId ? Math.max(0, state.queue.indexOf(startId)) : shuffle ? Math.floor(Math.random() * tracks.length) : 0;
  refreshToggles();
  playCurrent();
}

function plItem(p) {
  const count = playlistTracks(p).length;
  return `<button role="listitem" class="pl-item${p.id === state.playlistOpen ? " on" : ""}" data-open="${escapeHtml(p.id)}">
    <span class="pl-mark">${icon(p.icon || "playlist", 16)}</span>
    <span class="pl-name">${escapeHtml(p.name)}</span>
    <span class="pl-count">${count}</span>
  </button>`;
}

function sortedPlaylistTracks(tracks) {
  const q = normalize(state.plSearch || "").trim();
  const words = q ? q.split(/\s+/) : [];
  let arr = words.length ? tracks.filter((t) => words.every((w) => searchKey(t).includes(w))) : [...tracks];
  const by = state.plSort || "custom";
  if (by === "title") arr.sort((a, b) => COLLATOR.compare(a.title, b.title));
  else if (by === "artist") arr.sort((a, b) => COLLATOR.compare(a.artist || "", b.artist || "") || COLLATOR.compare(a.title, b.title));
  else if (by === "album") arr.sort((a, b) => COLLATOR.compare(a.album || "", b.album || "") || COLLATOR.compare(a.title, b.title));
  else if (by === "dur") arr.sort((a, b) => (a.duration_ms || 0) - (b.duration_ms || 0));
  else if (by === "added") arr.sort((a, b) => (b.mtime || 0) - (a.mtime || 0));
  return arr;
}

let playlistsDirty = true;

function playlistsShown() {
  if (document.body.dataset.mode === "tv") {
    const sheet = el("sheet");
    return !!sheet && !sheet.hidden && el("sheet-body").firstElementChild === el("playlists-panel");
  }
  return state.view === "playlists";
}

function renderPlaylists() {
  const listBox = el("pl-list");
  const detail = el("pl-detail");
  if (!listBox || !detail) return;
  if (!playlistsShown()) {
    playlistsDirty = true;
    return;
  }
  playlistsDirty = false;
  const lists = state.playlists;
  const autos = autoLists();
  if (!findList(state.playlistOpen)) state.playlistOpen = lists.length ? lists[0].id : autos[0].id;

  const generated = autos.filter((p) => !p.artist);
  const artists = autos.filter((p) => p.artist);
  listBox.innerHTML = `
    <div class="pl-group">Mes playlists</div>
    ${lists.length ? lists.map(plItem).join("") : `<div class="hint pl-empty">Aucune playlist pour l'instant.</div>`}
    <div class="pl-group">Automatiques</div>
    ${generated.map(plItem).join("")}
    ${artists.length ? `<div class="pl-group">Artistes</div>${artists.map(plItem).join("")}` : ""}`;
  paintPlaylistDetail();
}

/// Dates d'ajout du tableau, formatées une fois par morceau (pas à chaque frappe).
const plDateCache = new Map();
function plDate(ms) {
  if (!ms) return "—";
  let out = plDateCache.get(ms);
  if (!out) {
    if (plDateCache.size > 5000) plDateCache.clear();
    out = fmtDateAdded(ms);
    plDateCache.set(ms, out);
  }
  return out;
}

let plMarkSig = "";
const PL_ROW_H = 58;
const PL_VIRTUAL_MIN = 250;

function plRowInner(t, i, open, editable, favorites, curId, playing) {
  const guest = open.guests && open.guests.has(t.id) ? `<span class="pl-feat">feat.</span>` : "";
  const remove = editable
    ? `<button class="icon-btn pl-remove" data-remove="${escapeHtml(t.id)}" aria-label="Retirer de la playlist" title="Retirer">${icon("close", 14)}</button>`
    : favorites
      ? `<button class="icon-btn pl-remove" data-unlove="${escapeHtml(t.id)}" aria-label="Retirer des favoris" title="Retirer des favoris">${icon("close", 14)}</button>`
      : `<span></span>`;
  return `<span class="trk-n">${t.id === curId && playing ? `<span class="playing">${ICONS.waveform}</span>` : i + 1}</span>
    <span class="tt2"><span class="thumb"></span><span class="pl-row-text"><span class="row-title">${escapeHtml(t.title)}</span><span class="row-artist">${guest}${escapeHtml(t.artist || "—")}</span></span></span>
    <span class="row-album">${escapeHtml(t.album || "—")}</span>
    <span class="row-date">${plDate(t.mtime)}</span>
    <span class="row-time">${t.duration_ms ? formatTime(t.duration_ms) : "—"}</span>
    ${remove}`;
}

function plRowHTML(t, i, open, editable, favorites, curId, playing) {
  return `<div class="pl-row${t.id === curId ? " is-current" : ""}" data-track-id="${escapeHtml(t.id)}"${editable ? ` data-playlist="${escapeHtml(open.id)}"` : ""}>${plRowInner(t, i, open, editable, favorites, curId, playing)}</div>`;
}

/// Le détail de la playlist ouverte : hero, actions, puis le tableau des titres.
/// Quand seule la recherche ou le tri change, le hero et les actions restent en place :
/// seul le tableau est reconstruit, donc focus et défilement ne bougent pas pendant la frappe.
function paintPlaylistDetail() {
  const detail = el("pl-detail");
  if (!detail) return;
  const open = findList(state.playlistOpen);
  if (!open) {
    detail.innerHTML = "";
    detail.dataset.plId = "";
    return;
  }
  const allTracks = playlistTracks(open);
  const tracks = sortedPlaylistTracks(allTracks);
  const total = allTracks.reduce((sum, t) => sum + (t.duration_ms || 0), 0);
  const smart = !!open.query;
  const kicker = open.artist ? "Artiste" : open.auto ? "Playlist automatique" : smart ? "Playlist intelligente" : "Playlist";
  const manual = !open.auto;
  // Les morceaux d'une playlist intelligente viennent de sa recherche : rien à retirer à la main.
  const editable = manual && !smart;
  const favorites = open.id === "auto:favorites";
  const empty = favorites
    ? "Aucun favori pour l'instant : touche le cœur à côté du morceau en cours."
    : smart
      ? "Aucun morceau ne répond à cette recherche pour l'instant."
      : manual
        ? "Playlist vide : clic droit sur un morceau de la bibliothèque → « Ajouter à une playlist »."
        : "Rien ici pour l'instant.";
  const coverTrack = allTracks.find((t) => t.cover) || allTracks[0] || null;
  const hue = hueFor(coverTrack ? coverTrack.id : open.id);
  const sortOpts = [["custom", "Ordre personnalisé"], ["title", "Titre"], ["artist", "Artiste"], ["album", "Album"], ["dur", "Durée"], ["added", "Date d'ajout"]];
  const curId = currentId();
  const playing = isPlaying();
  const subHTML = `<b>Écho</b> · ${countLabel(allTracks.length)}${total ? " · " + formatTime(total) : ""}${open.desc ? ` · ${escapeHtml(open.desc)}` : ""}`;
  const paintTracks = (box) => {
    if (tracks.length > PL_VIRTUAL_MIN) {
      // Grande playlist : seules les lignes visibles existent (comme la file d'attente).
      box.classList.add("pl-virtual");
      virtualList(box, tracks.length, PL_ROW_H, (i) => {
        const t = tracks[i];
        const row = document.createElement("div");
        row.className = "pl-row" + (t.id === curId ? " is-current" : "");
        row.dataset.trackId = t.id;
        row.dataset.plIndex = String(i);
        if (editable) row.dataset.playlist = open.id;
        row.innerHTML = plRowInner(t, i, open, editable, favorites, curId, playing);
        fillCover(row.querySelector(".thumb"), t);
        return row;
      });
      return;
    }
    box.classList.remove("pl-virtual");
    box.onscroll = null;
    box.vlDraw = undefined;
    box.innerHTML = tracks.length
      ? tracks.map((t, i) => plRowHTML(t, i, open, editable, favorites, curId, playing)).join("")
      : `<div class="hint pl-empty">${state.plSearch ? `Aucun morceau pour « ${escapeHtml(state.plSearch)} » dans cette playlist.` : empty}</div>`;
    box.querySelectorAll(".pl-row").forEach((row, i) => fillCover(row.querySelector(".thumb"), tracks[i]));
  };

  const sameList = detail.dataset.plId === open.id && detail.querySelector(".pl-hero") && detail.querySelector(".pl-tracks");
  if (sameList) {
    const hero = detail.querySelector(".pl-hero");
    hero.style.setProperty("--hero", `hsla(${hue},55%,32%,.55)`);
    const sub = detail.querySelector(".pl-hero-sub");
    if (sub) sub.innerHTML = subHTML;
    const titleEl = detail.querySelector(".pl-hero-title");
    if (titleEl) {
      titleEl.textContent = open.name;
      titleEl.title = open.name;
    }
    const coverEl = detail.querySelector(".pl-hero-cover");
    if (coverEl) fillCover(coverEl, coverTrack, false);
    const exportBtn = detail.querySelector('[data-pl-act="export"]');
    if (exportBtn) exportBtn.disabled = !tracks.length;
    const shuffleBtn = detail.querySelector('[data-pl-act="shuffle"]');
    if (shuffleBtn) shuffleBtn.classList.toggle("on", !!state.shuffle);
    const box = detail.querySelector(".pl-tracks");
    const scrollTop = box.scrollTop;
    paintTracks(box);
    box.scrollTop = scrollTop;
    if (box.vlDraw) box.vlDraw();
    plMarkSig = `${curId || ""}|${playing ? 1 : 0}`;
    return;
  }

  detail.innerHTML = `
    <div class="pl-hero" style="--hero:hsla(${hue},55%,32%,.55)">
      <div class="pl-hero-row">
        <div class="pl-hero-cover" id="pl-cover"></div>
        <div class="pl-hero-meta">
          <div class="listen-kicker">${kicker}</div>
          <div class="pl-hero-title" title="${escapeHtml(open.name)}">${escapeHtml(open.name)}</div>
          <div class="pl-hero-sub">${subHTML}</div>
          ${smart ? `<div class="pl-query" title="La recherche qui remplit cette playlist">${icon("search", 13)}<code>${escapeHtml(open.query)}</code></div>` : ""}
        </div>
      </div>
    </div>
    <div class="pl-actions">
      <button type="button" class="pl-play" data-pl-act="play" aria-label="Lire la playlist" title="Lire">${icon("play", 24)}</button>
      <button type="button" class="icon-btn pl-act-ic${state.shuffle ? " on" : ""}" data-pl-act="shuffle" aria-label="Lecture aléatoire" title="Lecture aléatoire">${icon("shuffle", 20)}</button>
      <button type="button" class="icon-btn pl-act-ic" data-pl-act="queue" aria-label="Ajouter à la file" title="Ajouter toute la playlist à la file">${icon("plus", 20)}</button>
      ${manual ? `<button type="button" class="icon-btn pl-act-ic" data-pl-act="rename" aria-label="Renommer" title="Renommer">${icon("sliders", 18)}</button>` : ""}
      ${smart ? `<button type="button" class="icon-btn pl-act-ic" data-pl-act="query" aria-label="Modifier la recherche" title="Modifier la recherche">${icon("search", 18)}</button>` : ""}
      <button type="button" class="icon-btn pl-act-ic" data-pl-act="export" aria-label="Exporter en M3U" title="Exporter en M3U" ${tracks.length ? "" : "disabled"}>${icon("share", 18)}</button>
      ${manual ? `<button type="button" class="icon-btn pl-act-ic danger" data-pl-act="delete" aria-label="Supprimer" title="Supprimer">${icon("close", 18)}</button>` : ""}
      <span class="grow"></span>
      <label class="pl-search">${icon("search", 15)}<input id="pl-search" type="search" placeholder="Rechercher dans la playlist" value="${escapeHtml(state.plSearch || "")}" aria-label="Rechercher dans la playlist"></label>
      <select id="pl-sort" class="pl-sort" aria-label="Trier la playlist">
        ${sortOpts.map(([v, label]) => `<option value="${v}"${state.plSort === v ? " selected" : ""}>${label}</option>`).join("")}
      </select>
    </div>
    <div class="pl-head-row"><span>#</span><span>Titre</span><span>Album</span><span>Date d'ajout</span><span class="ta-r">Durée</span><span></span></div>
    <div class="pl-tracks"></div>`;
  detail.dataset.plId = open.id;
  fillCover(el("pl-cover"), coverTrack, false);
  paintTracks(detail.querySelector(".pl-tracks"));
  plMarkSig = `${curId || ""}|${playing ? 1 : 0}`;
}

/// Morceau en cours dans la playlist affichée : marqué sur place, sans tout redessiner.
function markPlaylists() {
  const detail = el("pl-detail");
  if (!detail || !detail.isConnected || !playlistsShown()) return;
  const current = currentId();
  const playing = isPlaying();
  const sig = `${current || ""}|${playing ? 1 : 0}`;
  if (sig === plMarkSig && detail.querySelector(".pl-row")) return;
  plMarkSig = sig;
  detail.querySelectorAll(".pl-row").forEach((row, i) => {
    const on = row.dataset.trackId === current;
    row.classList.toggle("is-current", on);
    const n = row.querySelector(".trk-n");
    const html = on && playing ? `<span class="playing">${ICONS.waveform}</span>` : String((row.dataset.plIndex !== undefined ? Number(row.dataset.plIndex) : i) + 1);
    if (n && n.dataset.shown !== html) {
      n.dataset.shown = html;
      n.innerHTML = html;
    }
  });
}

async function exportList(list) {
  const tracks = playlistTracks(list);
  if (!tracks.length) return;
  const safe = list.name.replace(/[\\/:*?"<>|]+/g, " ").trim() || "Playlist";
  const path = await saveDialog({
    title: "Exporter la playlist",
    defaultPath: `${safe}.m3u8`,
    filters: [{ name: "Playlist M3U", extensions: ["m3u8", "m3u"] }],
  }).catch(() => null);
  if (!path) return;
  try {
    const n = await invoke("export_playlist", { name: list.name, ids: tracks.map((t) => t.id), path });
    toast(`Playlist exportée (${countLabel(n)}).`);
  } catch (err) {
    toast(String(err));
  }
}

async function importLists() {
  const picked = await openDialog({
    multiple: true,
    title: "Importer des playlists",
    filters: [{ name: "Playlists M3U", extensions: ["m3u", "m3u8"] }],
  }).catch(() => null);
  if (!picked) return;
  const paths = (Array.isArray(picked) ? picked : [picked]).map((p) => (typeof p === "string" ? p : p.path));
  try {
    const result = await invoke("import_playlists", { paths });
    state.playlists = result.playlists;
    const added = result.report.filter(([, found]) => found > 0);
    const missing = result.report.reduce((sum, [, , miss]) => sum + miss, 0);
    if (!added.length) {
      toast("Aucun de ces morceaux n'est dans ta bibliothèque.");
    } else {
      const last = state.playlists[state.playlists.length - 1];
      if (last) state.playlistOpen = last.id;
      const names = added.map(([name]) => `« ${name} »`).join(", ");
      toast(`${added.length > 1 ? "Playlists importées" : "Playlist importée"} : ${names}${missing ? ` (${missing} morceau${missing > 1 ? "x" : ""} introuvable${missing > 1 ? "s" : ""})` : ""}.`);
    }
    renderPlaylists();
  } catch (err) {
    toast(String(err));
  }
}

function bindPlaylists() {
  state.plSort = loadPref("echo.plSort", "custom", ["custom", "title", "artist", "album", "dur", "added"]);
  // Recherche et tri dans la playlist ouverte : on ne redessine que le tableau,
  // après une courte pause de frappe (le champ, lui, reste en place).
  let plSearchTimer = null;
  el("pl-detail").addEventListener("input", (e) => {
    if (e.target.id !== "pl-search") return;
    state.plSearch = e.target.value;
    clearTimeout(plSearchTimer);
    plSearchTimer = setTimeout(() => paintPlaylistDetail(), 80);
  });
  el("pl-detail").addEventListener("change", (e) => {
    if (e.target.id !== "pl-sort") return;
    state.plSort = e.target.value;
    savePref("echo.plSort", state.plSort);
    paintPlaylistDetail();
  });
  el("btn-new-playlist").addEventListener("click", () => createPlaylist());
  el("btn-import-playlist").addEventListener("click", importLists);
  el("btn-love").addEventListener("click", () => toggleFavorite(currentId()));
  el("pl-list").addEventListener("click", (e) => {
    const btn = e.target.closest("[data-open]");
    if (!btn) return;
    state.playlistOpen = btn.dataset.open;
    renderPlaylists();
  });
  el("pl-detail").addEventListener("click", async (e) => {
    const open = findList(state.playlistOpen);
    if (!open) return;
    const remove = e.target.closest("[data-remove]");
    if (remove && !open.auto) {
      e.stopPropagation();
      const before = playlistsCopy();
      open.tracks = open.tracks.filter((id) => id !== remove.dataset.remove);
      await savePlaylists(before);
      return;
    }
    const unlove = e.target.closest("[data-unlove]");
    if (unlove) {
      e.stopPropagation();
      await toggleFavorite(unlove.dataset.unlove, false);
      return;
    }
    const action = e.target.closest("[data-pl-act]");
    if (action) {
      switch (action.dataset.plAct) {
        case "play":
          playPlaylist(open);
          break;
        case "shuffle":
          playPlaylist(open, { shuffle: true });
          break;
        case "queue": {
          const ids = playlistTracks(open).filter((t) => t.has_audio !== false).map((t) => t.id);
          if (!ids.length) break;
          if (!state.queue.length) {
            playPlaylist(open);
            break;
          }
          state.queue = [...state.queue, ...ids];
          queueChanged();
          toast(`${countLabel(ids.length)} ajouté${ids.length > 1 ? "s" : ""} à la file.`);
          break;
        }
        case "export":
          exportList(open);
          break;
        case "rename": {
          if (open.auto) break;
          const name = await ask("Renommer la playlist", "Nouveau nom :", [
            { label: "Annuler", value: false },
            { label: "Renommer", value: true, primary: true },
          ], { input: open.name });
          if (name) {
            const before = playlistsCopy();
            open.name = name;
            await savePlaylists(before);
          }
          break;
        }
        case "query": {
          if (!open.query) break;
          const query = await ask("Modifier la recherche", "Les morceaux qui y répondent remplissent la playlist (exemple : artiste:ninho année>2018).", [
            { label: "Annuler", value: false },
            { label: "Enregistrer", value: true, primary: true },
          ], { input: open.query });
          if (query) {
            const before = playlistsCopy();
            open.query = query;
            await savePlaylists(before);
          }
          break;
        }
        case "delete": {
          if (open.auto) break;
          const ok = await ask(`Supprimer « ${open.name} » ?`, "Les morceaux restent dans ta bibliothèque.", [
            { label: "Annuler", value: false },
            { label: "Supprimer", value: true, primary: true },
          ]);
          if (ok) {
            const before = playlistsCopy();
            state.playlists = state.playlists.filter((p) => p.id !== open.id);
            await savePlaylists(before);
          }
          break;
        }
      }
      return;
    }
    const row = e.target.closest(".pl-row");
    if (row) playPlaylist(open, { startId: row.dataset.trackId });
  });
}

/* ---------------- pochettes tirées des vidéos ---------------- */

/// Vidéos déjà essayées pendant cette session (réussite ou non).
const frameTried = new Set();
let framesRunning = false;
let framesTimer = null;

function scheduleFrames() {
  clearTimeout(framesTimer);
  framesTimer = setTimeout(extractFrames, 1500);
}

/// Image carrée prise au centre de la vidéo ; « dark » si elle est presque noire.
function squareFrame(video) {
  const w = video.videoWidth;
  const h = video.videoHeight;
  const side = Math.min(w, h);
  const canvas = document.createElement("canvas");
  canvas.width = canvas.height = 480;
  const g = canvas.getContext("2d");
  g.drawImage(video, (w - side) / 2, (h - side) / 2, side, side, 0, 0, 480, 480);
  const probe = document.createElement("canvas");
  probe.width = probe.height = 12;
  const pg = probe.getContext("2d");
  pg.drawImage(canvas, 0, 0, 12, 12);
  const px = pg.getImageData(0, 0, 12, 12).data;
  let light = 0;
  for (let i = 0; i < px.length; i += 4) light += px[i] + px[i + 1] + px[i + 2];
  const dark = light / (px.length / 4) / 3 < 18;
  const data = atob(canvas.toDataURL("image/jpeg", 0.86).split(",")[1]);
  const bytes = new Array(data.length);
  for (let i = 0; i < data.length; i++) bytes[i] = data.charCodeAt(i);
  return { bytes, dark };
}

/// Windows : ouvre la vidéo sans son, va au tiers, et capture une image (évite le noir du début).
/// Résultat : { bytes, missing } — `missing` : le fichier a bien une image (le cœur l'a
/// vu), mais le système ne sait pas la décoder (AV1 sans greffon, par exemple).
/// Rien n'est alors noté : on réessaiera au prochain lancement.
function grabFrame(track) {
  return new Promise((resolve) => {
    const video = document.createElement("video");
    video.className = "frame-grabber";
    video.muted = true;
    video.preload = "auto";
    if (!LINUX_WEBKIT) video.crossOrigin = "anonymous";
    const points = [0.33, 0.5, 0.18, 0.7];
    let attempt = 0;
    let best = null;
    let done = false;
    const finish = (bytes, missing = false) => {
      if (done) return;
      done = true;
      clearTimeout(timer);
      video.pause();
      video.removeAttribute("src");
      video.load();
      video.remove();
      resolve({ bytes, missing });
    };
    const timer = setTimeout(() => finish(best), 20000);
    video.addEventListener("loadedmetadata", () => {
      // Image annoncée de 0×0 : il manque le décodeur de ce format vidéo.
      if (!video.videoWidth) return finish(null, true);
      if (!isFinite(video.duration) || video.duration <= 0) return finish(null);
      video.currentTime = video.duration * points[0];
    });
    video.addEventListener("seeked", () => video.play().catch(() => finish(best)));
    video.addEventListener("playing", () =>
      setTimeout(() => {
        if (done) return;
        let shot;
        try {
          shot = squareFrame(video);
        } catch {
          return finish(null);
        }
        best = best || shot.bytes;
        if (!shot.dark) return finish(shot.bytes);
        attempt += 1;
        if (attempt >= points.length) return finish(best);
        video.pause();
        video.currentTime = video.duration * points[attempt];
      }, 450)
    );
    video.addEventListener("error", () => finish(null, true));
    document.body.appendChild(video);
    video.src = mediaSrc(track.path);
  });
}

/// Une vidéo à la fois, en arrière-plan : chaque image trouvée devient une pochette.
async function extractFrames() {
  if (framesRunning || !state.settings || !state.settings.show_covers) return;
  framesRunning = true;
  let missing = 0;
  try {
    for (;;) {
      const track = state.tracks.find((t) => t.video && !t.cover && !t.no_frame && !frameTried.has(t.id));
      if (!track) break;
      frameTried.add(track.id);
      if (LINUX_WEBKIT) {
        // Linux : le cœur décode une seule image avec GStreamer, sans passer par la page.
        const result = await invoke("grab_frame", { id: track.id }).catch(() => null);
        if (result && result.track) replaceTrack(result.track);
        else if (result && result.missing) missing += 1;
      } else {
        const result = await grabFrame(track);
        if (result.bytes) {
          const updated = await invoke("save_frame", { id: track.id, jpeg: result.bytes }).catch(() => null);
          if (updated) replaceTrack(updated);
        } else if (result.missing) {
          missing += 1;
        }
      }
      await new Promise((r) => setTimeout(r, 200));
    }
  } finally {
    framesRunning = false;
  }
  if (missing && !framesHintShown) {
    framesHintShown = true;
    toast(
      `${missing} vidéo${missing > 1 ? "s sont" : " est"} dans un format d'image (souvent AV1) que ton système ne décode pas : ` +
        "installe le greffon dav1d de GStreamer pour avoir leur pochette. Le son, lui, marche."
    );
  }
}

/// Le conseil « décodeur manquant » n'est donné qu'une fois par lancement.
let framesHintShown = false;

/* ---------------- dossiers ---------------- */

async function addFolder() {
  try {
    const picked = await openDialog({
      directory: true,
      multiple: false,
      title: "Choisir un dossier de musique",
    });
    if (!picked) return;
    const path = typeof picked === "string" ? picked : picked.path;
    const snap = await invoke("add_folder", { path });
    applySnapshot(snap);
    refreshSettingsPanel();
  } catch (err) {
    toast(String(err));
  }
}

async function rescan() {
  const snap = await invoke("rescan");
  applySnapshot(snap);
}

/// Chemins de toutes les pochettes en une fois : au défilement, une nouvelle ligne
/// affiche sa pochette immédiatement au lieu d'un dégradé le temps de la demander.
let coverPrefetch = null;
function prefetchCovers() {
  if (coverPrefetch) return coverPrefetch;
  coverPrefetch = invoke("get_cover_paths")
    .then((paths) => {
      const fresh = [];
      for (const [id, entry] of Object.entries(paths || {})) {
        if (coverUrls.get(id)) continue;
        rememberCover(id, entry);
        fresh.push(thumbUrls.get(id) || coverUrls.get(id));
      }
      // Les toutes premières décodées d'avance (celles visibles au démarrage) : au-delà,
      // des centaines d'images décodées pèseraient lourd en mémoire pour rien.
      fresh.slice(0, 24).forEach((url) => {
        const img = new Image();
        img.decoding = "async";
        img.src = url;
      });
      // Les pochettes affichées prennent leur image sur place : rien n'est reconstruit.
      if (fresh.length) repaintCovers();
    })
    .catch(() => {})
    .finally(() => {
      coverPrefetch = null;
    });
  return coverPrefetch;
}

/// Empreinte de la dernière bibliothèque reçue : un scan qui ne trouve rien de neuf
/// (démarrage, surveillance des dossiers, « Actualiser ») ne redessine rien.
let snapshotSig = "";

function snapshotKey(snapshot) {
  const tracks = (snapshot.tracks || [])
    .map((t) => `${t.id}\u0001${t.cover || ""}\u0001${t.duration_ms}\u0001${t.title}\u0001${t.artist}\u0001${t.album}\u0001${t.has_audio}`)
    .join("\u0002");
  return `${(snapshot.folders || []).join("|")}#${(snapshot.folders_missing || []).join("|")}#${tracks}`;
}

function applySnapshot(snapshot) {
  if (!snapshot) return;
  const sig = snapshotKey(snapshot);
  if (sig === snapshotSig) return;
  snapshotSig = sig;
  state.folders = snapshot.folders || [];
  state.foldersMissing = snapshot.folders_missing || [];
  state.tracks = snapshot.tracks || [];
  trackIndex = new Map(state.tracks.map((t) => [t.id, t]));
  // Un fichier a pu changer : sa copie audio sera redemandée (le cœur garde le cache disque).
  audioPaths.clear();
  // Sans ça, le prochain réglage enregistré renverrait l'ancienne liste de dossiers.
  EchoLogic.syncFolders(state.settings, snapshot);
  libraryVersion += 1;
  renderAll();
  renderPlaylists();
  scheduleFrames();
  if (state.settings && state.settings.show_covers) prefetchCovers();
}

/// Un seul morceau a changé (modification) : inutile de recharger toute la bibliothèque.
function replaceTrack(track) {
  if (!track) return;
  const i = state.tracks.findIndex((t) => t.id === track.id);
  if (i < 0) return;
  const before = state.tracks[i];
  snapshotSig = "";
  // Seule la pochette change (image tirée d'un clip) : elle est posée sur place. Le même
  // objet est gardé, pour que les listes déjà calculées voient la nouvelle pochette.
  const sameText =
    before.title === track.title && before.artist === track.artist && before.album === track.album &&
    before.duration_ms === track.duration_ms && before.has_audio === track.has_audio;
  if (sameText) {
    Object.assign(before, track);
    if (!coversSoon) coversSoon = setTimeout(() => ((coversSoon = null), repaintCovers()), 300);
    return;
  }
  state.tracks[i] = track;
  trackIndex.set(track.id, track);
  libraryVersion += 1;
  // Plusieurs morceaux changent d'affilée : un seul rendu pour la série.
  if (renderSoon) return;
  renderSoon = setTimeout(() => {
    renderSoon = null;
    renderAll();
    renderPlaylists();
  }, 120);
}
let coversSoon = null;
let renderSoon = null;

async function applyBootstrap(boot, { resume = true } = {}) {
  // Réglages importés ou remis à zéro : tout est redessiné, même bibliothèque ou non.
  snapshotSig = "";
  state.settings = boot.settings;
  state.formats = boot.formats || [];
  state.cacheBytes = boot.cache_bytes || 0;
  state.discordReady = !!boot.discord_ready;
  state.version = boot.version || "";
  // Aléatoire et répétition par défaut s'appliquent à chaque démarrage, reprise ou non.
  state.shuffle = !!boot.settings.shuffle_default;
  state.repeat = boot.settings.repeat_default || "off";
  applySettings();
  applySnapshot(boot.snapshot);
  // Le morceau (repris, ou celui que le cœur joue déjà) est en place avant que la
  // fenêtre n'apparaisse : pas de « Rien en cours » suivi d'un changement animé.
  // Réglages importés ou remis à zéro : la musique en cours continue.
  if (!resume) {
    refreshToggles();
    renderAll();
  } else if (boot.native_audio) {
    const adopted = await enableNative();
    if (!adopted) prepareResume();
  } else {
    prepareResume();
  }
  refreshSettingsPanel();
}

/// Prépare la reprise : le morceau et la position de la dernière fois.
function prepareResume() {
  const s = state.settings;
  if (!s.resume_last || !s.last_track) return;
  const track = trackById(s.last_track);
  if (!track) return;
  buildQueueFromLibrary(track.id);
  state.resuming = { id: track.id, position: s.remember_position ? s.last_position_ms : 0 };
  playCurrent({ autoplay: s.last_playing });
}

/* ============================================================
   Branchements
   ============================================================ */

/// Vrai quand le focus a été déplacé au clavier (Tab), faux après un clic : Espace
/// active alors le bouton choisi, sinon il reste « lecture / pause ».
let keyboardFocus = false;

function bindOnce() {
  document.addEventListener("keydown", (e) => e.key === "Tab" && (keyboardFocus = true), true);
  document.addEventListener("pointerdown", () => (keyboardFocus = false), true);
  bindEditor();
  bindCoverPicker();
  bindDuplicates();
  bindPlaylists();
  bindQueue();
  bindSound();
  bindSearch();
  bindBrowse();
  // Un clic ailleurs, un défilement ou une autre fenêtre ferment le menu d'un morceau.
  document.addEventListener("click", (e) => {
    if (!e.target.closest("#ctx-menu")) closeTrackMenu();
  });
  // Défiler ailleurs ferme le menu ; défiler sa propre liste (playlists), non.
  document.addEventListener(
    "scroll",
    (e) => {
      if (!(e.target instanceof Element) || !e.target.closest("#ctx-menu")) closeTrackMenu();
    },
    true
  );
  window.addEventListener("blur", closeTrackMenu);
  window.addEventListener("resize", closeTrackMenu);
  document.querySelectorAll(".nav-item").forEach((btn) => {
    btn.addEventListener("click", () => switchView(btn.dataset.view));
  });

  let searchTimer = null;
  el("search").addEventListener("input", (e) => {
    state.search = e.target.value;
    // Une recherche ramène à la grille des albums ou des artistes.
    state.libOpen = null;
    // À chaque lettre, la grille entière se reconstruit : on attend une courte pause.
    clearTimeout(searchTimer);
    searchTimer = setTimeout(() => renderLibrary(), 120);
  });
  el("sort").addEventListener("change", (e) => {
    const v = e.target.value;
    if (state.libTab === "albums") savePref("echo.albumSort", (state.albumSort = v));
    else if (state.libTab === "artists") savePref("echo.artistSort", (state.artistSort = v));
    else if (state.libTab === "all") savePref("echo.allSort", (state.allSort = v));
    else state.sort = v;
    renderLibrary();
  });
  el("btn-add-folder").addEventListener("click", addFolder);
  el("btn-empty-folder").addEventListener("click", addFolder);
  el("btn-banner-close").addEventListener("click", () => {
    el("banner").hidden = true;
    bannerDismissed = state.foldersMissing.join("\n");
  });
  el("btn-rescan").addEventListener("click", rescan);

  el("btn-play").addEventListener("click", togglePlay);
  el("btn-next").addEventListener("click", () => step(1));
  el("btn-prev").addEventListener("click", () => step(-1));
  el("comp-play").addEventListener("click", togglePlay);
  el("comp-next").addEventListener("click", () => step(1));
  el("comp-prev").addEventListener("click", () => step(-1));

  const toggleShuffle = () => {
    state.shuffle = !state.shuffle;
    refreshToggles();
    syncNativeQueue();
  };
  el("btn-shuffle").addEventListener("click", toggleShuffle);
  el("comp-shuffle").addEventListener("click", toggleShuffle);

  const cycleRepeat = () => {
    const order = ["off", "all", "one"];
    state.repeat = order[(order.indexOf(state.repeat) + 1) % 3];
    refreshToggles();
    syncNativeQueue();
  };
  el("btn-repeat").addEventListener("click", cycleRepeat);

  const toggleMute = () => {
    Sound.setMuted(!Sound.muted);
    refreshToggles();
  };
  el("btn-mute").addEventListener("click", toggleMute);
  el("dock-volume").addEventListener("click", toggleMute);

  el("volume").addEventListener("input", (e) => {
    const v = Number(e.target.value);
    e.target.style.setProperty("--p", `${v}%`);
    Sound.setVolume(v / 100);
    saveSettings({ volume: v }, { refresh: false });
  });
  // Pas de curseur en disposition compacte, minimaliste ou en fenêtre étroite : la
  // molette sur le bouton du son règle le volume.
  for (const id of ["dock-volume", "btn-mute"]) {
    el(id).addEventListener("wheel", (e) => {
      e.preventDefault();
      nudgeVolume(e.deltaY < 0 ? 5 : -5);
    }, { passive: false });
  }

  el("seek").addEventListener("input", (e) => {
    state.seeking = true;
    const dur = mediaEl().duration || 0;
    el("time-now").textContent = formatTime((Number(e.target.value) / 1000) * dur * 1000);
  });
  el("seek").addEventListener("change", (e) => {
    seekToRatio(Number(e.target.value) / 1000);
    state.seeking = false;
  });

  bindBar(el("comp-bar"));

  // Une rafale de molette ne change de morceau qu'une fois toutes les 350 ms.
  let lastWheelStep = 0;
  el("carousel").addEventListener("wheel", (e) => {
    if (Math.abs(e.deltaY) < 12) return;
    const now = Date.now();
    if (now - lastWheelStep < 350) return;
    lastWheelStep = now;
    selectTVAlbum(e.deltaY > 0 ? 1 : -1);
  }, { passive: true });

  // dock du mode compacte
  el("dock-listen").addEventListener("click", closeSheet);
  el("dock-search").addEventListener("click", () => {
    if (document.body.dataset.mode === "tv") {
      el("tv-search").focus();
      return;
    }
    openSheet(el("library-panel"), "Bibliothèque");
    el("search").focus();
  });
  el("dock-library").addEventListener("click", () => openSheet(el("library-panel"), "Bibliothèque"));
  const openPlaylists = () => {
    openSheet(el("playlists-panel"), "Playlists");
    renderPlaylists();
  };
  el("dock-playlists").addEventListener("click", openPlaylists);
  el("dock-settings").addEventListener("click", () => openSheet(el("settings-panel"), "Réglages", { flush: true }));
  el("comp-settings").addEventListener("click", () => openSheet(el("settings-panel"), "Réglages", { flush: true }));
  el("comp-queue").addEventListener("click", () => {
    renderQueue();
    openSheet(el("queue-box"), "File d'attente");
  });

  const toggleTheme = () => {
    const next = resolvedTheme() === "dark" ? "light" : "dark";
    saveSettings({ theme: next });
  };
  el("comp-theme").addEventListener("click", toggleTheme);

  // Accueil : puces, tuiles rapides, cartes et lignes de sons récents.
  el("home-chips").addEventListener("click", (e) => {
    const b = e.target.closest("[data-homefilter]");
    if (!b) return;
    state.homeFilter = b.dataset.homefilter;
    document.querySelectorAll("[data-homefilter]").forEach((x) => x.classList.toggle("on", x === b));
    renderHome();
  });
  el("home-scroll").addEventListener("click", (e) => {
    const tile = e.target.closest(".quick-tile");
    if (tile) {
      if (tile.dataset.kind === "list") return openList(tile.dataset.ref);
      if (tile.dataset.kind === "album") return openBrowse("album", tile.dataset.ref);
      if (tile.dataset.kind === "artist") return openBrowse("artist", tile.dataset.ref);
      return;
    }
    const card = e.target.closest(".alb-card");
    if (card) {
      if (card.dataset.album) {
        if (e.target.closest("[data-play-album]")) {
          const a = albumGroups().byKey.get(card.dataset.album);
          if (a) playIds(a.tracks.map((t) => t.id));
          return;
        }
        return openBrowse("album", card.dataset.album);
      }
      if (card.dataset.artist) return openBrowse("artist", card.dataset.artist);
      return;
    }
    const row = e.target.closest(".htrack");
    if (row) return playFromResults(row.dataset.trackId, homeRecentIds);
    const all = e.target.closest("[data-home-all]");
    if (all) {
      state.libTab = all.dataset.homeAll === "artists" ? "artists" : "albums";
      state.libOpen = null;
      savePref("echo.libTab", state.libTab);
      switchView("library");
    }
  });
  el("side-pins").addEventListener("click", (e) => {
    const pin = e.target.closest("[data-pin]");
    if (pin) openList(pin.dataset.pin);
  });

  // Barre latérale repliable en rail d'icônes (préférence locale).
  document.body.classList.toggle("side-collapsed", loadPref("echo.sideCollapsed", "0", ["0", "1"]) === "1");
  el("side-collapse").addEventListener("click", () => {
    const next = !document.body.classList.contains("side-collapsed");
    document.body.classList.toggle("side-collapsed", next);
    savePref("echo.sideCollapsed", next ? "1" : "0");
    el("side-collapse").title = next ? "Déployer la barre latérale" : "Replier la barre latérale";
  });

  // Mode TV : recherche plein écran, panneau de titres rétractable.
  el("tv-search").addEventListener("input", (e) => {
    state.tvSearch = e.target.value;
    renderTV();
  });
  {
    const autoHidden = window.matchMedia("(max-width: 1100px)").matches;
    document.body.classList.toggle("tv-panel-hidden", loadPref("echo.tvPanelHidden", autoHidden ? "1" : "0", ["0", "1"]) === "1");
  }
  el("tv-hide-panel").addEventListener("click", () => {
    document.body.classList.add("tv-panel-hidden");
    savePref("echo.tvPanelHidden", "1");
  });
  el("tv-show-panel").addEventListener("click", () => {
    document.body.classList.remove("tv-panel-hidden");
    savePref("echo.tvPanelHidden", "0");
  });
  el("comp-artist").classList.add("artist-link");
  el("comp-artist").title = "Voir l'artiste de l'album";
  el("comp-artist").addEventListener("click", () => {
    const a = tvCurrentAlbum();
    if (a && a.artistKey) openBrowse("artist", a.artistKey);
  });

  // Panneau de droite : aperçu, file d'attente, écoutés récemment.
  state.rpTab = loadPref("echo.rpTab", "file", ["apercu", "file", "recents"]);
  setRPanel(loadPref("echo.rpOpen", "0", ["0", "1"]) === "1");
  document.querySelectorAll("[data-rptab]").forEach((b) => b.addEventListener("click", () => setRPanel(true, b.dataset.rptab)));
  el("rp-close").addEventListener("click", () => setRPanel(false));
  el("btn-rpanel").addEventListener("click", () => setRPanel(!document.body.classList.contains("rp-open")));
  el("mini-cover").addEventListener("click", () => setRPanel(true, "apercu"));
  el("rp-love").addEventListener("click", () => toggleFavorite(currentId()));
  el("rp-album-btn").addEventListener("click", () => {
    const t = currentTrack();
    const k = t && albumGroups().byTrack.get(t.id);
    if (k) openBrowse("album", k);
  });
  el("rp-lyrics-btn").addEventListener("click", () => toggleLyrics(true));
  el("rp-qsave").addEventListener("click", () => saveQueue());
  el("rp-qclear").addEventListener("click", () => clearQueue());
  el("rpanel").addEventListener("click", (e) => {
    const rm = e.target.closest("[data-qrm]");
    if (rm) {
      e.stopPropagation();
      removeFromQueue(Number(rm.dataset.qrm));
      return;
    }
    const row = e.target.closest(".mini-row");
    if (!row) return;
    if (row.dataset.qindex !== undefined && row.dataset.qindex !== "") {
      const idx = Number(row.dataset.qindex);
      if (idx === state.queueIndex) return;
      state.queueIndex = idx;
      playCurrent();
      return;
    }
    if (row.dataset.miniTrack) playFromResults(row.dataset.miniTrack, rpRecentIds.length ? rpRecentIds : [row.dataset.miniTrack]);
  });

  el("sheet-close").addEventListener("click", closeSheet);
  el("sheet").addEventListener("click", (e) => {
    if (e.target === el("sheet")) closeSheet();
  });

  // Nombre de fichiers d'affilée qui n'ont pas pu être lus : au-delà, on s'arrête.
  let errorStreak = 0;

  Sound.players.forEach((media) => {
    // Seul le lecteur actif compte : celui qui s'éteint dans un fondu est ignoré.
    const on = (name, handler) => media.addEventListener(name, (e) => media === audio && handler(e));
    // WebKit envoie timeupdate quatre fois par seconde : l'affichage ne change qu'à
    // chaque seconde, inutile de redessiner entre-temps.
    let shownSecond = -1;
    on("timeupdate", () => {
      maybeCrossfade();
      const second = Math.floor(media.currentTime);
      if (second === shownSecond) return;
      shownSecond = second;
      updateProgress();
    });
    on("loadedmetadata", () => {
      updateProgress();
      learnDuration(media);
    });
    on("playing", () => {
      errorStreak = 0;
    });
    on("play", () => {
      updateProgress();
      pushPlayback(true);
      renderTV();
      renderLibrary();
    });
    on("pause", () => {
      updateProgress();
      pushPlayback(true);
      saveProgress(true);
      renderTV();
      renderLibrary();
    });
    on("ended", () => step(1, true));
    on("error", () => {
      if (!currentTrack()) return;
      errorStreak += 1;
      if (errorStreak >= 3) {
        errorStreak = 0;
        media.pause();
        toast("Plusieurs fichiers de suite ne se lisent pas : lecture arrêtée.");
        return;
      }
      toast("Ce fichier n'a pas pu être lu.");
      if (state.settings.next_on_error) setTimeout(() => step(1, true), 600);
    });
  });

  document.addEventListener("keydown", (e) => {
    if (!el("sound-pop").hidden && e.code === "Escape") {
      e.preventDefault();
      closeSoundPop();
      return;
    }
    if (!el("search-pop").hidden && e.code === "Escape") {
      e.preventDefault();
      closeSearchHelp();
      return;
    }
    if (!el("ctx-menu").hidden) {
      if (e.code === "Escape") {
        e.preventDefault();
        closeTrackMenu();
      }
      return;
    }
    if (!el("dup-dialog").hidden) {
      if (e.code === "Escape" && el("modal").hidden) {
        e.preventDefault();
        closeDuplicates();
      }
      if (el("modal").hidden) return;
    }
    // Fenêtre des pochettes (au-dessus de « Modifier ») : Échap la ferme, le reste lui revient.
    if (!el("cover-dialog").hidden) {
      if (e.code === "Escape") {
        e.preventDefault();
        closeCoverPicker();
      }
      return;
    }
    // Fenêtre « Modifier » ouverte : le clavier sert à ses champs et boutons, pas au lecteur.
    if (!el("edit-dialog").hidden && e.code !== "Escape") return;
    if (e.code === "Escape" && !el("edit-dialog").hidden) {
      closeEditor();
      return;
    }
    const inField = e.target.tagName === "INPUT" || e.target.tagName === "SELECT" || e.target.tagName === "TEXTAREA";
    if (inField) {
      if (e.code !== "Escape") return;
      // Échap dans un champ : annule la boîte de dialogue, sinon vide la recherche, sinon
      // quitte le champ (et la feuille ou les paroles se ferment au prochain Échap).
      if (!el("modal").hidden && modalCancel) {
        e.preventDefault();
        modalCancel();
      } else if (e.target.type === "search" && e.target.value) {
        e.target.value = "";
        e.target.dispatchEvent(new Event("input", { bubbles: true }));
      } else {
        // Le champ est quitté ; la feuille ou les paroles se ferment au prochain Échap.
        e.target.blur();
      }
      return;
    }
    // Tant qu'une boîte de dialogue est ouverte, seule Échap agit : pas de lecture cachée.
    if (!el("modal").hidden && e.code !== "Escape") return;
    // Espace sur un bouton atteint au clavier (Tab) : il l'active, comme partout. Après un
    // clic de souris, Espace reste « lecture / pause ».
    if (e.code === "Space" && e.target !== document.body && keyboardFocus &&
        e.target.closest('button, a, [role="button"], [role="switch"], [role="slider"], [tabindex]')) return;
    // Mode TV : les flèches changent d'album, comme avec une télécommande ;
    // Entrée lance l'album sélectionné quand le focus n'est pas sur un bouton.
    if (document.body.dataset.mode === "tv" && !e.ctrlKey && !e.metaKey && !e.altKey) {
      if (e.code === "ArrowRight") { e.preventDefault(); selectTVAlbum(1); return; }
      if (e.code === "ArrowLeft") { e.preventDefault(); selectTVAlbum(-1); return; }
      if (e.code === "Enter" && (e.target === document.body || e.target.closest("#carousel"))) { e.preventDefault(); playTVAlbum(); return; }
    }
    const media = mediaEl();
    if (e.code === "Space") {
      e.preventDefault();
      togglePlay();
    } else if (e.code === "ArrowRight" && e.shiftKey) {
      step(1);
    } else if (e.code === "ArrowLeft" && e.shiftKey) {
      step(-1);
    } else if (e.code === "ArrowRight") {
      // Durée encore inconnue : on avance quand même (au lieu de revenir au début).
      const end = isFinite(media.duration) && media.duration > 0 ? media.duration : Infinity;
      media.currentTime = Math.min(end, media.currentTime + state.settings.skip_seconds);
    } else if (e.code === "ArrowLeft") {
      media.currentTime = Math.max(0, media.currentTime - state.settings.skip_seconds);
    } else if ((e.code === "ArrowUp" || e.code === "ArrowDown") && !e.ctrlKey && !e.metaKey && !e.altKey) {
      e.preventDefault();
      nudgeVolume(e.code === "ArrowUp" ? 5 : -5);
    } else if ((e.code === "BracketLeft" || e.code === "BracketRight") && !e.ctrlKey && !e.metaKey && !e.altKey) {
      e.preventDefault();
      nudgeSpeed(e.code === "BracketLeft" ? -0.05 : 0.05);
    } else if (e.code === "KeyL" && !e.ctrlKey && !e.metaKey && !e.altKey) {
      toggleLyrics();
    } else if (e.code === "Escape") {
      if (!el("modal").hidden && modalCancel) modalCancel();
      else if (lyricsOpen) toggleLyrics(false);
      else if (!el("sheet").hidden) closeSheet();
    }
  });

  window.addEventListener("beforeunload", () => saveProgress(true));

  window.matchMedia("(prefers-color-scheme: dark)").addEventListener("change", () => {
    if (state.settings.theme === "system") applySettings();
  });
}

function refreshToggles() {
  const shuffle = !!state.shuffle;
  const repeat = state.repeat || "off";
  for (const id of ["btn-shuffle", "comp-shuffle"]) {
    el(id).classList.toggle("is-on", shuffle);
    el(id).setAttribute("aria-pressed", String(shuffle));
  }
  el("btn-repeat").classList.toggle("is-on", repeat !== "off");
  el("btn-repeat").classList.toggle("is-one", repeat === "one");
  el("btn-repeat").setAttribute("aria-pressed", String(repeat !== "off"));
  el("btn-mute").classList.toggle("is-muted", Sound.muted);
  el("btn-mute").setAttribute("aria-pressed", String(Sound.muted));
  el("dock-volume").classList.toggle("on", Sound.muted);
  // Coupé ou non : l'icône elle-même change, pas seulement sa couleur.
  const volIcon = Sound.muted ? "volume_mute" : "volume_high";
  for (const [id, size] of [["dock-volume", 19]]) {
    const node = el(id);
    if (node && node.dataset.icon !== volIcon) {
      node.dataset.icon = volIcon;
      node.innerHTML = icon(volIcon, size);
    }
  }
  const label = Sound.muted ? "Remettre le son" : "Couper le son";
  ["dock-volume", "btn-mute"].forEach((id) => el(id) && (el(id).title = label, el(id).setAttribute("aria-label", label)));
  // Trois états pour Répéter : l'infobulle dit lequel.
  const rep = { off: "Répéter : non", all: "Répéter : toute la file", one: "Répéter : ce morceau" }[repeat];
  el("btn-repeat").title = rep;
  el("btn-repeat").setAttribute("aria-label", rep);
}

/// Bibliothèque arrivée avant la fin du démarrage : appliquée juste après.
let pendingLibrary = null;

async function bindBackendEvents() {
  await listen("library-updated", (event) => {
    if (!state.settings) pendingLibrary = event.payload;
    else applySnapshot(event.payload);
  });
  // Analyse des dossiers : une pastille visible dans toutes les dispositions, seulement
  // si l'analyse dure (une analyse éclair ne doit rien faire clignoter).
  // Les pochettes cherchées en ligne y montrent leur avancée, après l'analyse.
  let scanTimer = null;
  let scanning = false;
  let coversProgress = null;
  const showPill = () => {
    const pill = el("scan-pill");
    if (!pill) return;
    if (scanning) setText(el("scan-pill-text"), "Analyse de ta musique…");
    else if (coversProgress) setText(el("scan-pill-text"), `Recherche des pochettes… ${coversProgress[0] + 1} / ${coversProgress[1]}`);
    const visible = scanning || !!coversProgress;
    if (!visible) {
      clearTimeout(scanTimer);
      scanTimer = null;
      pill.hidden = true;
    } else if (pill.hidden && !scanTimer) {
      scanTimer = setTimeout(() => {
        scanTimer = null;
        if (scanning || coversProgress) pill.hidden = false;
      }, 600);
    }
  };
  await listen("scanning", (event) => {
    scanning = !!event.payload;
    showPill();
    if (!scanning) setText(el("track-count"), countLabel(audioTracks().length));
  });
  await listen("covers-online", (event) => {
    coversProgress = event.payload || null;
    showPill();
  });
  // Une écoute vient d'être comptée : les listes « les plus écoutés » suivent.
  await listen("played", (event) => {
    const [id, plays] = event.payload || [];
    if (!id) return;
    state.stats.plays[id] = plays;
    statsVersion += 1;
    // Seules les listes tirées des écoutes changent ; les autres ne sont pas redessinées.
    const open = state.playlistOpen || "";
    const affected = open === "auto:top" || open === "auto:history" || open === "auto:never";
    const shown = state.view === "playlists" || (!el("sheet").hidden && el("pl-detail").isConnected);
    if (shown) {
      clearTimeout(playedRender);
      playedRender = setTimeout(() => (affected ? renderPlaylists() : renderPlaylistCounts()), 400);
    }
  });
  // Pochettes trouvées en ligne : posées sur place.
  await listen("tracks-updated", (event) => {
    for (const track of event.payload || []) replaceTrack(track);
  });
  // Vignettes fabriquées en tâche de fond : posées sur place, par lots.
  await listen("thumbs-ready", async (event) => {
    const entries = Object.entries(event.payload || {});
    // Décodées avant d'être posées : la vignette remplace l'image sans passer par un fond vide.
    await Promise.all(
      entries.map(([, paths]) => {
        if (!paths || !paths.thumb) return null;
        const img = new Image();
        img.src = convertFileSrc(paths.thumb);
        return img.decode().catch(() => {});
      })
    );
    for (const [id, paths] of entries) rememberCover(id, paths);
    repaintCovers();
  });
  // Le cœur a trouvé (ou installé) une mise à jour en tâche de fond.
  await listen("update-status", (event) => showUpdate(event.payload));
  // Plusieurs demandes de fermeture d'affilée (raccourci pressé deux fois) : une seule question.
  let quitAsked = false;
  await listen("close-requested", async () => {
    if (quitAsked) return;
    quitAsked = true;
    try {
      const quit = await ask("Quitter Écho ?", "La musique s'arrêtera.", [
        { label: "Annuler", value: false },
        { label: "Quitter", value: true, primary: true },
      ]);
      if (quit) {
        saveProgress(true);
        await invoke("quit_app");
      }
    } finally {
      quitAsked = false;
    }
  });
}

/* ============================================================
   Paroles
   ============================================================ */

/// Paroles déjà chargées, par morceau.
const lyricsCache = new Map();
let lyricsOpen = false;
let lyricsFor = null;
let lyricsLines = null;
let lyricsPlainLines = null;
let lyricsActive = -1;
let lyricsTimer = null;
/// Paroles affichées (avec leurs calages), et le mode « Caler » en cours.
let lyricsData = null;
let lyricsCalibrating = false;
/// Défilement à la main : le suivi automatique s'efface quelques secondes.
let lyricsUserScroll = 0;

const LYRICS_SOURCES = { lrc: "Fichier .lrc", file: "Dans le fichier", lrclib: "LRCLIB", lyricsovh: "lyrics.ovh" };

function toggleLyrics(force) {
  const open = force === undefined ? !lyricsOpen : !!force;
  if (open === lyricsOpen) return;
  lyricsOpen = open;
  el("lyrics").hidden = !open;
  ["btn-lyrics", "comp-lyrics"].forEach((id) => el(id) && el(id).classList.toggle("on", open));
  updateVisual();
  if (open) {
    loadLyrics();
    clearInterval(lyricsTimer);
    lyricsTimer = setInterval(syncLyrics, 100);
  } else {
    clearInterval(lyricsTimer);
    lyricsTimer = null;
  }
}

function lyricsMessage(title, text, extra = "") {
  return `<div class="lyr-empty"><div class="lyr-empty-ic">${icon("mic", 26)}</div><div class="lyr-empty-t">${escapeHtml(title)}</div>${
    text ? `<div class="lyr-empty-d">${escapeHtml(text)}</div>` : ""
  }${extra}</div>`;
}

function paintLyricsHead(track) {
  el("lyr-title").textContent = track ? track.title : "Rien en cours";
  el("lyr-artist").textContent = track ? track.artist || "—" : "";
  const cover = el("lyr-cover");
  const bg = el("lyr-bg");
  if (track) {
    fillCover(cover, track, false);
    // Sous un flou de 60 px, la vignette suffit (et se décode tout de suite).
    const pick = () => thumbUrls.get(track.cover) || coverUrls.get(track.cover);
    const paint = (url) => {
      const value = url ? `url("${url}") center / cover no-repeat` : cover.style.background;
      if (bg.style.background !== value) bg.style.background = value;
    };
    if (track.cover && coverUrls.has(track.cover)) paint(pick());
    // Réponse tardive : seulement si ce morceau est toujours celui affiché.
    else if (track.cover) coverSrc(track.cover).then(() => lyricsFor === track.id && paint(pick()));
    else paint(null);
  } else {
    bg.style.background = "";
  }
}

async function loadLyrics(online = false) {
  const track = currentTrack();
  paintLyricsHead(track);
  const body = el("lyr-body");
  el("lyr-src").textContent = "";
  lyricsLines = null;
  lyricsData = null;
  lyricsActive = -1;
  lyricsCalibrating = false;
  paintLyricsBar();
  if (!track) {
    lyricsFor = null;
    body.innerHTML = lyricsMessage("Rien en cours", "Lance un morceau pour voir ses paroles.");
    return;
  }
  lyricsFor = track.id;
  let lyrics = online ? null : lyricsCache.get(track.id);
  if (!lyrics) {
    // Le message d'attente n'apparaît que si la recherche dure : un fichier .lrc répond
    // en quelques millisecondes, le message ne ferait que clignoter.
    const slow = setTimeout(() => {
      if (lyricsFor === track.id) body.innerHTML = `<div class="lyr-loading">Recherche des paroles…</div>`;
    }, 250);
    lyrics = await invoke("get_lyrics", { id: track.id, online }).catch(() => null);
    clearTimeout(slow);
    // Introuvable sans avoir cherché en ligne : on ne le retient pas, la recherche peut venir.
    if (lyrics && (lyrics.source !== "none" || online || state.settings.lyrics_online)) lyricsCache.set(track.id, lyrics);
    if (lyricsFor !== track.id || !lyricsOpen) return;
  }
  renderLyrics(lyrics || { source: "none" });
}

function renderLyrics(lyrics) {
  const body = el("lyr-body");
  const src = LYRICS_SOURCES[lyrics.source];
  lyricsData = lyrics;
  if (!lyricsData.anchors) lyricsData.anchors = [];
  paintLyricsBar();
  if (lyrics.synced && lyrics.synced.length) {
    lyricsLines = lyrics.synced;
    lyricsPlainLines = null;
    el("lyr-src").textContent = src ? `Synchronisées · ${src}` : "Synchronisées";
    el("lyr-src").title = lyrics.matched ? `Trouvées pour : ${lyrics.matched}` : "";
    body.innerHTML = `<div class="lyr-pad"></div>${lyricsLines
      .map((l, i) => `<p class="lyr-line" data-i="${i}">${escapeHtml(l.text) || "♪"}</p>`)
      .join("")}<div class="lyr-pad"></div>`;
    body.scrollTop = 0;
    syncLyrics(true);
    paintRPLyricsPreview();
    return;
  }
  if (lyrics.plain) {
    el("lyr-src").textContent = src ? `Non synchronisées · ${src}` : "";
    el("lyr-src").title = lyrics.matched ? `Trouvées pour : ${lyrics.matched}` : "";
    lyricsPlainLines = lyrics.plain.split(/\r?\n/).filter(Boolean);
    body.innerHTML = `<div class="lyr-plain">${lyricsPlainLines
      .map((l) => `<p>${escapeHtml(l) || "&nbsp;"}</p>`)
      .join("")}</div>`;
    body.scrollTop = 0;
    paintRPLyricsPreview();
    return;
  }
  if (lyrics.instrumental) {
    body.innerHTML = lyricsMessage("Morceau instrumental", "Pas de paroles sur celui-là, profite.");
    return;
  }
  const offer = state.settings.lyrics_online
    ? ""
    : `<button class="primary-btn" data-lyr="online">${icon("search", 15)} Chercher en ligne</button>
       <div class="lyr-empty-d small">Sur LRCLIB, une base libre et gratuite : seuls l'artiste, le titre et la durée sont envoyés.</div>`;
  body.innerHTML = lyricsMessage(
    "Paroles introuvables",
    state.settings.lyrics_online
      ? "Ni le fichier ni LRCLIB n'ont ce morceau. Un fichier .lrc du même nom à côté du morceau marche aussi."
      : "Le fichier n'en contient pas.",
    offer
  );
}

/// La ligne chantée s'illumine et vient au centre.
function syncLyrics(jump = false) {
  if (!lyricsOpen || !lyricsLines) return;
  if (!jump && mediaEl().paused) return;
  const anchors = lyricsData ? lyricsData.anchors : [];
  const t = EchoLogic.lyricTime(anchors, mediaEl().currentTime * 1000) + 180;
  let lo = 0;
  let hi = lyricsLines.length - 1;
  let idx = -1;
  while (lo <= hi) {
    const mid = (lo + hi) >> 1;
    if (lyricsLines[mid].ms <= t) {
      idx = mid;
      lo = mid + 1;
    } else hi = mid - 1;
  }
  if (idx === lyricsActive && !jump) return;
  const body = el("lyr-body");
  const old = body.querySelector(".lyr-line.now");
  if (old) old.classList.remove("now");
  // Seules les lignes entre l'ancienne et la nouvelle position changent d'état.
  const prevIdx = lyricsActive;
  const allLines = body.querySelectorAll(".lyr-line");
  if (prevIdx < 0 || idx < 0) {
    allLines.forEach((p, i) => p.classList.toggle("past", i < idx));
  } else {
    for (let i = Math.min(prevIdx, idx); i < Math.max(prevIdx, idx); i++) {
      if (allLines[i]) allLines[i].classList.toggle("past", i < idx);
    }
  }
  lyricsActive = idx;
  const line = idx >= 0 ? body.querySelector(`.lyr-line[data-i="${idx}"]`) : null;
  if (line) line.classList.add("now");
  paintRPLyricsPreview();
  if (Date.now() - lyricsUserScroll < 3500) return;
  const target = line ? line.offsetTop - body.clientHeight * 0.4 + line.offsetHeight / 2 : 0;
  body.scrollTo({ top: Math.max(0, target), behavior: jump || !state.settings.animations ? "auto" : "smooth" });
}

/// Calages du morceau affiché : appliqués tout de suite, gardés pour la prochaine fois.
function setAnchors(anchors) {
  if (!lyricsData || !lyricsFor) return;
  lyricsData.anchors = anchors;
  const cached = lyricsCache.get(lyricsFor);
  if (cached) cached.anchors = anchors;
  invoke("save_lyrics_sync", { id: lyricsFor, anchors }).catch(() => {});
  paintLyricsBar();
  syncLyrics(true);
}

/// Avance ou recule les paroles du passage en cours (un calage est créé s'il n'y en a pas).
function nudgeLyrics(deltaMs) {
  if (!lyricsData) return;
  const now = mediaEl().currentTime * 1000;
  const anchors = [...(lyricsData.anchors || [])];
  const current = anchors.filter((a) => a.at_ms <= now).sort((x, y) => y.at_ms - x.at_ms)[0];
  if (current) {
    const i = anchors.indexOf(current);
    anchors[i] = { at_ms: current.at_ms, lyric_ms: Math.max(0, current.lyric_ms - deltaMs) };
    setAnchors(anchors);
  } else {
    const lyricNow = EchoLogic.lyricTime(anchors, now);
    setAnchors(EchoLogic.addAnchor(anchors, now, Math.max(0, lyricNow - deltaMs)));
  }
}

/// Barre sous l'en-tête : conseil pour un clip, ou commandes du mode « Caler ».
function paintLyricsBar() {
  const bar = el("lyr-bar");
  const tool = el("lyr-sync");
  const track = currentTrack();
  const synced = !!(lyricsData && lyricsData.synced && lyricsData.synced.length);
  tool.hidden = !synced;
  tool.classList.toggle("on", lyricsCalibrating);
  tool.innerHTML = `${icon("clock", 14)}<span>${lyricsCalibrating ? "Terminé" : "Caler"}</span>`;
  const anchors = (lyricsData && lyricsData.anchors) || [];
  if (synced && lyricsCalibrating) {
    bar.hidden = false;
    bar.innerHTML = `<span class="lyr-bar-t">Clique sur la ligne <b>au moment où elle est chantée</b> : tout se cale à partir de là.</span>
      <span class="lyr-bar-ctl">
        <button class="lyr-chip" data-lyr="nudge" data-ms="-500" title="Les paroles arrivent trop tard">−0,5 s</button>
        <button class="lyr-chip" data-lyr="nudge" data-ms="500" title="Les paroles arrivent trop tôt">+0,5 s</button>
        ${anchors.length ? `<button class="lyr-chip" data-lyr="reset">Effacer les calages</button>` : ""}
      </span>`;
  } else if (synced && track && track.video && !anchors.length) {
    bar.hidden = false;
    bar.innerHTML = `<span class="lyr-bar-t">C'est un clip : s'il a une intro ou des scènes en plus, les paroles seront décalées.</span>
      <span class="lyr-bar-ctl"><button class="lyr-chip" data-lyr="calibrate">Caler les paroles</button></span>`;
  } else {
    bar.hidden = true;
    bar.innerHTML = "";
  }
}

function bindLyrics() {
  el("lyr-close").innerHTML = icon("close", 18);
  el("comp-lyrics").innerHTML = icon("mic", 19);
  ["btn-lyrics", "comp-lyrics"].forEach((id) => el(id).addEventListener("click", () => toggleLyrics()));
  el("lyr-close").addEventListener("click", () => toggleLyrics(false));
  el("lyr-sync").addEventListener("click", () => {
    lyricsCalibrating = !lyricsCalibrating;
    paintLyricsBar();
  });
  el("lyr-bar").addEventListener("click", (e) => {
    const btn = e.target.closest("[data-lyr]");
    if (!btn) return;
    if (btn.dataset.lyr === "calibrate") {
      lyricsCalibrating = true;
      paintLyricsBar();
    } else if (btn.dataset.lyr === "nudge") {
      nudgeLyrics(Number(btn.dataset.ms));
    } else if (btn.dataset.lyr === "reset") {
      setAnchors([]);
    }
  });
  const body = el("lyr-body");
  ["wheel", "touchmove"].forEach((ev) => body.addEventListener(ev, () => (lyricsUserScroll = Date.now()), { passive: true }));
  body.addEventListener("click", async (e) => {
    const line = e.target.closest(".lyr-line");
    if (line && lyricsLines) {
      const l = lyricsLines[Number(line.dataset.i)];
      if (!l) return;
      const now = mediaEl().currentTime * 1000;
      if (lyricsCalibrating) {
        // « Cette ligne est chantée maintenant » : tout se cale à partir d'ici.
        setAnchors(EchoLogic.addAnchor(lyricsData.anchors, now, l.ms));
        toast("Paroles calées. Si le clip coupe le morceau plus loin, recale à la reprise.");
      } else {
        mediaEl().currentTime = EchoLogic.fileTime(lyricsData ? lyricsData.anchors : [], l.ms, now) / 1000;
      }
      lyricsUserScroll = 0;
      syncLyrics(true);
      return;
    }
    if (e.target.closest('[data-lyr="online"]')) {
      saveSettings({ lyrics_online: true });
      loadLyrics(true);
    }
  });
}

/* ============================================================
   Mises à jour
   ============================================================ */

let updateDismissed = "";
let updateBusy = false;
let updateChecking = false;

function showUpdate(status) {
  if (!status) return;
  state.update = status;
  const bar = el("update-bar");
  const v = status.available;
  const key = v ? `${v}:${status.ready ? "ready" : "new"}` : "";
  if (!v || updateDismissed === key) {
    bar.hidden = true;
  } else {
    el("update-text").textContent = status.ready ? `Écho ${v} est installé.` : `Écho ${v} est disponible.`;
    const act = el("update-act");
    act.disabled = updateBusy;
    act.textContent = updateBusy ? "Installation…" : status.ready ? "Redémarrer" : status.can_install ? "Installer" : "Télécharger";
    act.dataset.act = status.ready ? "restart" : status.can_install ? "install" : "page";
    bar.hidden = false;
  }
  if (state.view === "settings" || !el("sheet").hidden) refreshSettingsPanel();
}

async function updateAction(kind) {
  if (kind === "check") {
    updateChecking = true;
    refreshSettingsPanel();
    const status = await invoke("check_update").catch((e) => ({ error: String(e) }));
    updateChecking = false;
    updateDismissed = "";
    showUpdate(status);
    refreshSettingsPanel();
    if (status.error) toast("Vérification impossible pour le moment (connexion ?).");
    else if (!status.available) toast(`Écho ${state.version} est la dernière version.`);
  } else if (kind === "install") {
    updateBusy = true;
    showUpdate(state.update);
    const status = await invoke("install_update").catch((e) => ({ ...state.update, error: String(e) }));
    updateBusy = false;
    showUpdate(status);
    if (status.error) toast(`La mise à jour n'a pas pu s'installer : ${status.error}`);
  } else if (kind === "restart") {
    saveProgress(true);
    await invoke("restart_to_update");
  } else if (kind === "page") {
    invoke("open_releases");
  }
}

function bindUpdates() {
  el("update-close").innerHTML = icon("close", 15);
  el("update-act").addEventListener("click", () => updateAction(el("update-act").dataset.act));
  el("update-close").addEventListener("click", () => {
    const s = state.update;
    if (s && s.available) updateDismissed = `${s.available}:${s.ready ? "ready" : "new"}`;
    el("update-bar").hidden = true;
  });
}

/// Ligne « Mises à jour » des réglages : version, état, et le bon bouton.
function updateRow() {
  const u = state.update;
  let desc;
  let btn;
  if (updateBusy) {
    desc = "Téléchargement et installation…";
    btn = "";
  } else if (u && u.ready) {
    desc = `Écho ${u.available} est installé : il s'applique au redémarrage.`;
    btn = `<button class="primary-btn" data-action="update-restart">Redémarrer</button>`;
  } else if (u && u.available) {
    desc = u.can_install
      ? `Écho ${u.available} est disponible.`
      : `Écho ${u.available} est disponible. Installé par paquet : récupère-le sur la page des versions.`;
    btn = u.can_install
      ? `<button class="primary-btn" data-action="update-install">${icon("download", 15)} Installer</button>`
      : `<button class="ghost-btn" data-action="update-page">${icon("download", 15)} Télécharger</button>`;
  } else {
    desc = updateChecking
      ? "Vérification…"
      : u && u.error
        ? "Dernière vérification impossible (pas de connexion ?)."
        : u
          ? "Tu as la dernière version."
          : "Vérifiées toutes les 6 heures.";
    btn = `<button class="ghost-btn" data-action="update-check"${updateChecking ? " disabled" : ""}>${icon("refresh", 15)} Vérifier maintenant</button>`;
  }
  return rowButton(`Écho ${escapeHtml(state.version || "")}`, desc, btn);
}

/* ============================================================
   Démarrage
   ============================================================ */

async function start() {
  applyIcons(document);
  bindOnce();

  el("comp-settings").innerHTML = icon("settings", 18);
  el("comp-theme").innerHTML = icon("moon", 18);
  el("comp-queue").innerHTML = icon("queue", 19);
  bindLyrics();
  bindUpdates();
  el("comp-prev").innerHTML = icon("prev", 22);
  el("comp-next").innerHTML = icon("next", 22);
  el("comp-play").innerHTML = icon("play", 20);
  el("comp-shuffle").innerHTML = icon("shuffle", 19);
  el("dock-listen").innerHTML = icon("home", 19);
  el("dock-search").innerHTML = icon("search", 19);
  el("dock-library").innerHTML = icon("library", 19);
  el("dock-settings").innerHTML = icon("settings", 19);
  el("dock-playlists").innerHTML = icon("playlist", 19);
  el("btn-love").innerHTML = icon("heart", 18);
  el("rp-love").innerHTML = icon("heart", 18);
  el("dock-volume").innerHTML = icon("volume_high", 19);
  el("comp-sound").innerHTML = icon("gauge", 19);
  const tvEq = el("tv-eq");
  if (tvEq) tvEq.innerHTML = ICONS.waveform;
  tickTVClock();
  setInterval(tickTVClock, 15000);
  el("sheet-close").innerHTML = icon("close", 18);
  el("edit-close").innerHTML = icon("close", 18);
  el("cover-close").innerHTML = icon("close", 18);
  el("dup-close").innerHTML = icon("close", 18);

  // Les écouteurs d'abord : un scan qui finit pendant le démarrage ne doit pas être perdu.
  await Promise.all([bindMediaKeys(), bindBackendEvents(), bindVisual()]).catch(() => {});

  [state.playlists, state.stats] = await Promise.all([
    invoke("get_playlists").catch(() => []),
    invoke("get_stats").catch(() => state.stats),
  ]);
  const boot = await invoke("bootstrap");
  await applyBootstrap(boot);
  if (pendingLibrary) {
    applySnapshot(pendingLibrary);
    pendingLibrary = null;
  }

  const panel = buildSettingsPanel();
  el("settings-host-normal").appendChild(panel);

  refreshToggles();
  switchView("home");

}

// La fenêtre apparaît une fois l'interface prête, même si le démarrage a échoué
// (sinon l'utilisateur verrait une fenêtre vide, sans rien pour comprendre).
start()
  .catch((err) => {
    console.error("démarrage d'Écho", err);
    toast("Écho n'a pas pu démarrer correctement.");
  })
  .finally(() => {
    document.body.classList.add("ready");
    // La fenêtre est montrée par le cœur une fois la page dessinée : pas de flash blanc
    // puis sombre, ni d'écran vide le temps du chargement.
    // (Pas de requestAnimationFrame : il peut être suspendu tant que la fenêtre est cachée.)
    setTimeout(() => invoke("ui_ready").catch(() => {}), 30);
  });
