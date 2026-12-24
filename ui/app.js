"use strict";

const { invoke } = window.__TAURI__.core;
const { listen } = window.__TAURI__.event;
const $ = (id) => document.getElementById(id);

const ICONS = {
  folder: "M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z",
  file: "M14 3H7a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h10a2 2 0 0 0 2-2V8z M14 3v5h5",
  x: "M6 6l12 12 M18 6 6 18",
  up: "M12 19V5 M6 11l6-6 6 6",
  down: "M12 5v14 M6 13l6 6 6-6",
};

function icon(name) {
  const svg = document.createElementNS("http://www.w3.org/2000/svg", "svg");
  const path = document.createElementNS("http://www.w3.org/2000/svg", "path");
  path.setAttribute("d", ICONS[name]);
  svg.setAttribute("viewBox", "0 0 24 24");
  svg.setAttribute("aria-hidden", "true");
  svg.append(path);
  return svg;
}

// Tout texte passe par textContent : noms de fichiers et d'appareils viennent d'autrui.
function el(tag, props = {}, ...children) {
  const node = Object.assign(document.createElement(tag), props);
  node.append(...children.filter((c) => c !== null && c !== undefined));
  return node;
}
const button = (label, className, onclick) =>
  el("button", { type: "button", className, textContent: label, onclick });
function iconButton(name, label, onclick) {
  const b = button("", "quiet icon", onclick);
  b.append(icon(name));
  b.title = label;
  b.setAttribute("aria-label", label);
  return b;
}

const number = new Intl.NumberFormat("fr-FR", { maximumFractionDigits: 1 });
function bytes(n) {
  const units = ["o", "Ko", "Mo", "Go", "To"];
  let i = 0;
  while (n >= 1024 && i < units.length - 1) { n /= 1024; i++; }
  return `${number.format(n)} ${units[i]}`;
}
function duration(s) {
  if (s < 60) return `${s} s`;
  if (s < 3600) return `${Math.floor(s / 60)} min ${s % 60} s`;
  return `${Math.floor(s / 3600)} h ${Math.floor((s % 3600) / 60)} min`;
}

let toastTimer;
function toast(text) {
  $("toast").textContent = text;
  $("toast").classList.add("show");
  clearTimeout(toastTimer);
  toastTimer = setTimeout(() => $("toast").classList.remove("show"), 3000);
}
async function call(command, args) {
  try { return await invoke(command, args); }
  catch (e) { toast(String(e)); throw e; }
}

/* Onglets */
function show(view) {
  for (const tab of document.querySelectorAll(".tab")) {
    if (tab.dataset.view === view) tab.setAttribute("aria-current", "page");
    else tab.removeAttribute("aria-current");
  }
  $("home").hidden = view !== "home";
  $("history").hidden = view !== "history";
}
for (const tab of document.querySelectorAll(".tab")) tab.onclick = () => show(tab.dataset.view);

/* Envoyer */
const picked = new Map();
function addPicked(items) {
  for (const item of items) picked.set(item.path, item);
  renderPicked();
}
function renderPicked() {
  $("picked").replaceChildren(...[...picked.values()].map((item) =>
    el("li", { className: "file", title: item.path },
      icon(item.is_dir ? "folder" : "file"),
      el("span", { className: "name", textContent: item.name }),
      el("span", { className: "size", textContent: item.size === null ? "Dossier" : bytes(item.size) }),
      iconButton("x", `Retirer ${item.name}`, () => { picked.delete(item.path); renderPicked(); }))));
  $("share").disabled = picked.size === 0;
}
$("pick-files").onclick = async () => addPicked(await call("pick", { folder: false }));
$("pick-folder").onclick = async () => addPicked(await call("pick", { folder: true }));
$("share").onclick = async () => {
  await call("share", { paths: [...picked.keys()] });
  picked.clear();
  renderPicked();
  refresh();
};
listen("tauri://drag-enter", () => document.body.classList.add("dragging"));
listen("tauri://drag-leave", () => document.body.classList.remove("dragging"));
listen("tauri://drag-drop", async (e) => {
  document.body.classList.remove("dragging");
  addPicked(await call("describe", { paths: e.payload.paths }));
  show("home");
});

/* Recevoir */
const codeInput = $("code");
const cleanCode = (v) =>
  v.toUpperCase().replace(/O/g, "0").replace(/[IL]/g, "1").replace(/[^0-9A-HJKMNP-TV-Z]/g, "").slice(0, 10);
function setCode(value) {
  const c = cleanCode(value);
  codeInput.value = c.length > 5 ? `${c.slice(0, 5)}-${c.slice(5)}` : c;
  $("join-button").disabled = c.length !== 10;
  $("join-error").textContent = "";
}
codeInput.addEventListener("input", () => setCode(codeInput.value));
// La limite de saisie ne doit pas tronquer un code collé avec des espaces.
codeInput.addEventListener("paste", (e) => {
  e.preventDefault();
  setCode(e.clipboardData.getData("text"));
});
$("join").onsubmit = async (e) => {
  e.preventDefault();
  try {
    await invoke("join", { code: codeInput.value });
    setCode("");
    refresh();
  } catch (error) {
    $("join-error").textContent = String(error);
  }
};

$("open-dir").onclick = () => call("open_folder", { id: null });
$("change-dir").onclick = async () => { await call("choose_download_dir"); refresh(); };
$("clear-history").onclick = async () => { await call("clear_history"); refresh(); };

/* Transferts en cours */
const cards = new Map();
const act = (command, args) => async () => { await call(command, args); refresh(); };

const STATUS = {
  preparing: "Préparation des fichiers",
  waiting: "En attente du destinataire",
  connecting: "Recherche de l'expéditeur",
  consent: "Le destinataire regarde la liste",
  running: "",
  paused: "En pause",
  peer_paused: "Mis en pause par l'autre appareil",
  reconnecting: "Connexion perdue, nouvelle tentative",
};

function buildCard(t) {
  const card = el("article", { className: "card" });
  const title = t.label || (t.incoming ? `Code ${t.code}` : "Nouveau partage");
  const summary = t.count ? `${t.count} fichier${t.count > 1 ? "s" : ""}, ${bytes(t.total)}` : "";
  card.append(el("div", { className: "card-head" },
    el("span", { className: "title", textContent: title, title }),
    el("span", { className: "meta", textContent: summary })));

  if (!t.incoming && !t.peer && (t.phase === "waiting" || t.phase === "preparing")) {
    const copy = button("Copier le code", "", async () => {
      await navigator.clipboard.writeText(t.code);
      toast("Code copié");
    });
    const hint = t.phase === "preparing" ? "Préparation du partage"
      : t.online ? "Donnez ce code au destinataire. Valable 30 minutes, gardez l'application ouverte"
      : "Joignable sur le réseau local, connexion à Internet en cours";
    card.append(el("div", { className: "ticket" },
      el("span", { className: "code", textContent: t.code }),
      copy,
      el("p", { textContent: hint })));
  }

  if (t.peer) {
    const [from, to] = t.incoming ? [t.peer, "Ce PC"] : ["Ce PC", t.peer];
    const track = el("div", { className: "track" }, el("div", { className: "fill" }));
    track.setAttribute("role", "progressbar");
    if (t.relayed !== null) {
      track.append(el("span", { className: "via", textContent: t.relayed ? "via relais" : "direct" }));
    }
    card.append(el("div", { className: "route" },
      el("span", { className: "node", textContent: from, title: from }),
      track,
      el("span", { className: "node", textContent: to, title: to })));
  }

  const asking = t.incoming && t.phase === "consent";
  if (asking) {
    const list = el("ul", { className: "files" }, ...t.preview.map(([path, size]) =>
      el("li", { className: "file" }, icon("file"),
        el("span", { className: "name", textContent: path, title: path }),
        el("span", { className: "size", textContent: bytes(size) }))));
    if (t.count > t.preview.length) {
      list.append(el("li", { className: "file", textContent: `et ${t.count - t.preview.length} autres fichiers` }));
    }
    card.append(list);
  }

  card.append(el("div", { className: "status" }));

  const actions = el("div", { className: "actions" });
  if (asking) {
    actions.append(
      button("Refuser", "secondary", act("decide", { id: t.id, accept: false })),
      button("Accepter et recevoir", "primary", act("decide", { id: t.id, accept: true })));
  } else {
    if (t.phase === "paused") {
      actions.append(button("Reprendre", "primary", act("control", { id: t.id, action: "resume" })));
    } else if (t.phase === "running" || t.phase === "reconnecting") {
      actions.append(button("Mettre en pause", "secondary", act("control", { id: t.id, action: "pause" })));
    }
    actions.append(button("Annuler", "quiet", act("control", { id: t.id, action: "cancel" })));
  }
  card.append(actions);
  return card;
}

function updateCard(card, t) {
  const ratio = t.total ? Math.min(1, t.done / t.total) : 0;
  const fill = card.querySelector(".fill");
  if (fill) {
    fill.style.transform = `scaleX(${ratio})`;
    fill.parentElement.setAttribute("aria-valuenow", Math.round(ratio * 100));
  }
  const parts = [];
  if (t.done > 0 || t.phase === "running") {
    parts.push(el("strong", { textContent: `${Math.floor(ratio * 100)} %` }),
      el("span", { textContent: `${bytes(t.done)} sur ${bytes(t.total)}` }));
  }
  if (t.phase === "running") {
    if (t.speed > 0) parts.push(el("span", { textContent: `${bytes(t.speed)}/s` }));
    if (t.eta !== null) parts.push(el("span", { textContent: `Encore ${duration(t.eta)}` }));
  } else if (t.incoming && t.phase === "consent") {
    parts.push(el("span", { textContent: `${t.peer} veut vous envoyer ces fichiers` }));
  } else {
    parts.push(el("span", { textContent: STATUS[t.phase] ?? "" }));
  }
  card.querySelector(".status").replaceChildren(...parts);
}

function renderActive(transfers) {
  const ended = [];
  const asks = (t) => Number(t.incoming && t.phase === "consent");
  // La demande à laquelle il faut répondre passe devant.
  const ordered = [...transfers].sort((a, b) => asks(b) - asks(a) || b.id - a.id);
  const seen = new Set();
  ordered.forEach((t, index) => {
    seen.add(t.id);
    // La carte n'est reconstruite que si sa structure change : les boutons restent cliquables.
    const shape = [t.phase, t.peer, t.label, t.count, t.online, t.relayed].join("|");
    let entry = cards.get(t.id);
    if (!entry || entry.shape !== shape) {
      const node = buildCard(t);
      entry?.node.replaceWith(node);
      entry = { node, shape };
      cards.set(t.id, entry);
    }
    updateCard(entry.node, t);
    if ($("active").children[index] !== entry.node) {
      $("active").insertBefore(entry.node, $("active").children[index] ?? null);
    }
  });
  for (const [id, entry] of cards) {
    if (!seen.has(id)) { entry.node.remove(); cards.delete(id); ended.push(id); }
  }
  return ended;
}

/* Historique */
const ENDINGS = {
  done: "Terminé", cancelled: "Annulé", rejected: "Refusé",
  expired: "Code expiré", interrupted: "Interrompu", failed: "Échec",
};
const date = new Intl.DateTimeFormat("fr-FR", { dateStyle: "short", timeStyle: "short" });

function renderHistory(history) {
  const rows = history.map((e) => {
    // Un échec avant la liste des fichiers n'a qu'un code et un message.
    const detail = e.error ? e.error
      : `${e.incoming ? "Reçu de" : "Envoyé à"} ${e.peer || "personne"} le ${date.format(e.created * 1000)}`;
    const tools = el("div", { className: "tools" });
    if (e.code) {
      tools.append(button("Reprendre", "secondary", async () => {
        await call("join", { code: e.code });
        show("home");
        refresh();
      }));
    } else if (e.incoming && e.phase === "done") {
      tools.append(iconButton("folder", "Ouvrir le dossier", () => call("open_folder", { id: e.id })));
    }
    tools.append(iconButton("x", "Retirer de l'historique", act("remove", { id: e.id })));
    return el("li", {},
      icon(e.incoming ? "down" : "up"),
      el("div", {},
        el("div", { className: "name", textContent: e.label, title: e.label }),
        el("small", { textContent: detail, title: detail })),
      el("span", { className: `state ${e.phase}`, textContent: ENDINGS[e.phase] + (e.total ? `, ${bytes(e.total)}` : "") }),
      tools);
  });
  $("history-list").replaceChildren(...(rows.length ? rows
    : [el("li", { className: "empty", textContent: "Vos transferts terminés apparaîtront ici" })]));
}

/* Mise à jour : vérifiée au lancement, puis toutes les six heures. */
const updateButton = $("update");
let update = { current: "", available: null };
function renderUpdate() {
  updateButton.hidden = Boolean(update.store);
  updateButton.classList.toggle("ready", update.available !== null);
  updateButton.title = update.available
    ? `Installer la version ${update.available} et redémarrer`
    : `Version ${update.current}, à jour`;
}
async function checkUpdate() {
  update = await invoke("check_update");
  renderUpdate();
}
updateButton.onclick = async () => {
  updateButton.disabled = true;
  try {
    if (update.available) {
      toast("Téléchargement de la mise à jour");
      await invoke("install_update");
    } else {
      await checkUpdate();
      toast(update.available ? `Version ${update.available} disponible` : "Vous avez la dernière version");
    }
  } catch (error) {
    // Les messages de l'application sont en français, ceux du réseau ne le sont pas.
    toast(update.available && String(error).startsWith("Terminez") ? String(error) : "Mise à jour impossible pour le moment");
  } finally {
    updateButton.disabled = false;
  }
};
// Sans réseau, le bouton reste foncé ; un clic réessaie.
const silentCheck = () => checkUpdate().catch(() => {});
silentCheck();
setInterval(silentCheck, 6 * 3600 * 1000);

/* Boucle : rapide pendant un transfert, presque à l'arrêt au repos. */
let revision = 0;
let history = [];
let timer;
let busy = false;
let again = false;
async function refresh() {
  if (busy) { again = true; return; }
  busy = true;
  clearTimeout(timer);
  let active = 0;
  try {
    const state = await invoke("snapshot", { seen: revision });
    active = state.transfers.length;
    $("dir-path").textContent = state.download_dir;
    if (state.history) {
      history = state.history;
      revision = state.revision;
      renderHistory(history);
    }
    // Une carte qui disparaît annonce son issue.
    for (const id of renderActive(state.transfers)) {
      const e = history.find((h) => h.id === id);
      if (e) toast(e.error || `${ENDINGS[e.phase]} : ${e.label}`);
    }
  } finally {
    busy = false;
    const delay = again ? 0 : document.hidden ? 2000 : active ? 400 : 1500;
    again = false;
    timer = setTimeout(refresh, delay);
  }
}
document.addEventListener("visibilitychange", () => { if (!document.hidden) refresh(); });
refresh();
