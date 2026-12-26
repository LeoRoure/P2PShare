"use strict";

const { invoke } = window.__TAURI__.core;
const { listen } = window.__TAURI__.event;
const $ = (id) => document.getElementById(id);

// Tracés Lucide (licence ISC).
const ICONS = {
  folder: "M20 20a2 2 0 0 0 2-2V8a2 2 0 0 0-2-2h-7.9a2 2 0 0 1-1.69-.9L9.6 3.9A2 2 0 0 0 7.93 3H4a2 2 0 0 0-2 2v13a2 2 0 0 0 2 2z",
  file: "M15 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V7z M14 2v4a2 2 0 0 0 2 2h4",
  x: "M18 6 6 18 M6 6l12 12",
  up: "M5 12l7-7 7 7 M12 19V5",
  down: "M12 5v14 M19 12l-7 7-7-7",
  right: "M5 12h14 M12 5l7 7-7 7",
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

function bytes(n) {
  const units = lang === "fr" ? ["o", "Ko", "Mo", "Go", "To"] : ["B", "KB", "MB", "GB", "TB"];
  const number = new Intl.NumberFormat(locale, { maximumFractionDigits: 1 });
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
  catch (e) { toast(t(String(e))); throw e; }
}

function title(label) {
  const many = label.match(/^(.*) et (\d+) autre\(s\)$/);
  return many ? t("{first} et {count} autre(s)", { first: many[1], count: many[2] }) : label;
}

/* Onglets */
function show(view) {
  for (const tab of document.querySelectorAll(".tab")) {
    if (tab.dataset.view === view) tab.setAttribute("aria-current", "page");
    else tab.removeAttribute("aria-current");
  }
  for (const id of ["home", "history", "settings"]) $(id).hidden = view !== id;
}
// Recliquer sur l'onglet ouvert ramène à l'accueil.
for (const tab of document.querySelectorAll(".tab")) {
  tab.onclick = () => show(tab.getAttribute("aria-current") && !tab.matches(".brand") ? "home" : tab.dataset.view);
}
document.addEventListener("keydown", (e) => {
  if (e.key !== "Escape") return;
  if ($("home").hidden) show("home");
  else home();
});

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
      el("span", { className: item.size === null ? "size word" : "size", textContent: item.size === null ? t("Dossier") : bytes(item.size) }),
      iconButton("x", t("Retirer {name}", { name: item.name }), () => { picked.delete(item.path); renderPicked(); }))));
  const items = [...picked.values()];
  const size = items.reduce((sum, item) => sum + (item.size ?? 0), 0);
  $("queue-total").textContent = [items.length === 1 ? t("1 élément") : t("{count} éléments", { count: items.length }),
    size ? bytes(size) : ""].filter(Boolean).join("  ");
  stage();
  updateSend();
}
let mode = "files";
const message = () => (mode === "text" ? $("message").value : null);
const payload = () => ({ paths: mode === "text" ? [] : [...picked.keys()], text: message() });
function updateSend() {
  const ready = mode === "text" ? $("message").value.trim() !== "" : picked.size > 0;
  $("share").disabled = !ready;
  for (const b of $("send-devices").querySelectorAll("button")) b.disabled = !ready;
}
function setMode(next) {
  mode = next;
  stage();
  updateSend();
}
function stage() {
  $("home").dataset.state = mode === "text" ? "text" : picked.size ? "files" : "idle";
  if (mode === "text") $("queue-total").textContent = t("Texte ou lien");
}
function home() {
  picked.clear();
  $("message").value = "";
  mode = "files";
  renderPicked();
}
function sent() {
  home();
  refresh();
  $("live").scrollTop = 0;
}
$("write-text").onclick = () => { setMode("text"); $("message").focus(); };
$("discard").onclick = home;
$("add-files").onclick = () => pick(false);
$("add-folder").onclick = () => pick(true);
$("message").addEventListener("input", updateSend);
async function pick(folder) {
  setMode("files");
  addPicked(await call("pick", { folder }));
}
$("pick-files").onclick = () => pick(false);
$("pick-folder").onclick = () => pick(true);
$("share").onclick = async () => {
  await call("share", { ...payload(), multi: $("multi").checked });
  sent();
};
listen("tauri://drag-enter", () => document.body.classList.add("dragging"));
listen("tauri://drag-leave", () => document.body.classList.remove("dragging"));
listen("tauri://drag-drop", async (e) => {
  document.body.classList.remove("dragging");
  addPicked(await call("describe", { paths: e.payload.paths }));
  show("home");
  setMode("files");
});

// Dix cases, une par caractère du code.
function fillCells(box, code) {
  if (!box.children.length) {
    for (let i = 0; i < 10; i++) box.append(el("span"));
  }
  [...box.children].forEach((cell, i) => {
    cell.textContent = code[i] ?? "";
    cell.classList.toggle("at", i === Math.min(code.length, 9));
  });
  return box;
}

/* Recevoir */
const codeInput = $("code");
fillCells($("code-cells"), "");
const cleanCode = (v) =>
  v.toUpperCase().replace(/O/g, "0").replace(/[IL]/g, "1").replace(/[^0-9A-HJKMNP-TV-Z]/g, "").slice(0, 10);
function setCode(value) {
  const c = cleanCode(value);
  codeInput.value = c.length > 5 ? `${c.slice(0, 5)}-${c.slice(5)}` : c;
  fillCells($("code-cells"), c);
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
    $("join-error").textContent = t(String(error));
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

const nameOf = (x) => x.kind === "text" ? t("Texte") : x.kind === "pair" ? t("Appairage d'un appareil")
  : x.label ? title(x.label) : null;
const qrOpen = new Set();
async function drawQr(box, id) {
  const { size, cells } = await call("qr", { id });
  const svg = document.createElementNS("http://www.w3.org/2000/svg", "svg");
  const path = document.createElementNS("http://www.w3.org/2000/svg", "path");
  path.setAttribute("d", cells.map((dark, i) => (dark ? `M${i % size} ${Math.floor(i / size)}h1v1h-1z` : "")).join(""));
  svg.setAttribute("viewBox", `0 0 ${size} ${size}`);
  svg.setAttribute("class", "qr");
  svg.append(path);
  box.replaceChildren(svg);
}
function ticket(x) {
  const copy = (value, done) => async () => {
    await navigator.clipboard.writeText(value);
    toast(t(done));
  };
  const hint = x.phase === "preparing" ? t("Préparation du partage")
    : !x.online ? t("Joignable sur le réseau local, connexion à Internet en cours")
    : x.kind === "pair" ? t("Saisissez ce code sur l'autre PC. Valable 5 minutes")
    : x.multi ? t("Donnez ce code à vos destinataires. Valable 30 minutes, gardez l'application ouverte")
    : t("Donnez ce code au destinataire. Valable 30 minutes, gardez l'application ouverte");
  const box = el("div", { hidden: !qrOpen.has(x.id) });
  if (qrOpen.has(x.id)) drawQr(box, x.id);
  const toggle = button(t("QR code"), "secondary", () => {
    box.hidden = !box.hidden;
    if (box.hidden) qrOpen.delete(x.id);
    else { qrOpen.add(x.id); drawQr(box, x.id); }
  });
  return el("div", { className: "ticket" },
    el("span", { className: "code", textContent: x.code }),
    el("div", { className: "buttons" },
      button(t("Copier le code"), "secondary", copy(x.code, "Code copié")),
      button(t("Copier le lien"), "secondary", copy(`p2pshare://${x.code}`, "Lien copié")),
      toggle),
    el("p", { textContent: hint }),
    box);
}
function buildCard(x) {
  const card = el("article", { className: "card" });
  const name = nameOf(x) ?? (x.incoming ? t("Code {code}", { code: x.code }) : t("Nouveau partage"));
  const files = !x.count ? "" : x.count === 1 ? t("1 fichier, {size}", { size: bytes(x.total) })
    : t("{count} fichiers, {size}", { count: x.count, size: bytes(x.total) });
  const people = !x.multi || !x.recipients ? "" : x.recipients === 1 ? t("1 destinataire")
    : t("{count} destinataires", { count: x.recipients });
  const asking = x.incoming && x.phase === "consent";
  const actions = el("div", { className: "actions" });
  card.append(el("div", { className: "card-head" },
    el("span", { className: "title", textContent: name, title: name }),
    el("span", { className: "meta", textContent: [files, people].filter(Boolean).join(", ") }),
    actions));

  if (!x.incoming && !x.peer && (x.phase === "waiting" || x.phase === "preparing")) card.append(ticket(x));
  if (x.device && x.reached !== null && !x.peer) {
    card.append(el("p", {
      className: x.reached ? "invite" : "invite failed",
      textContent: x.reached ? t("Invitation envoyée à {name}", { name: x.device })
        : t("{name} est injoignable : ouvrez l'application sur cet appareil, ou donnez-lui le code", { name: x.device }),
    }));
  }

  if (x.peer) {
    const [from, to] = x.incoming ? [x.peer, t("Ce PC")] : [t("Ce PC"), x.peer];
    const track = el("div", { className: "track" }, el("div", { className: "fill" }));
    track.setAttribute("role", "progressbar");
    track.setAttribute("aria-label", name);
    card.append(el("div", { className: "route" },
      el("span", { textContent: from, title: from }), icon("right"), el("span", { textContent: to, title: to }),
      x.relayed === null ? null : el("span", { className: "via", textContent: x.relayed ? t("via relais") : t("direct") })),
      asking ? "" : track);
  }

  card.append(el("div", { className: "status" }));

  const moving = ["running", "paused", "peer_paused", "reconnecting"].includes(x.phase) && x.count > 1;
  if (asking && x.count || moving) {
    const list = el("ul", { className: moving ? "files moving" : "files" }, ...x.preview.map(([path, size]) =>
      el("li", { className: "file" }, icon("file"),
        el("span", { className: "name", textContent: path, title: path }),
        el("span", { className: "size", textContent: bytes(size) }),
        moving ? el("i", { className: "track" }, el("i", { className: "fill" })) : null)));
    if (x.count > x.preview.length) {
      list.append(el("li", { className: "file", textContent: t("et {count} autres fichiers", { count: x.count - x.preview.length }) }));
    }
    card.append(list);
  }

  if (asking) {
    actions.append(
      button(t("Refuser"), "secondary", act("decide", { id: x.id, accept: false })),
      button(x.kind === "files" ? t("Accepter et recevoir") : t("Accepter"), "primary", act("decide", { id: x.id, accept: true })));
  } else {
    if (x.phase === "paused") {
      actions.append(button(t("Reprendre"), "primary", act("control", { id: x.id, action: "resume" })));
    } else if (x.phase === "running" || x.phase === "reconnecting") {
      actions.append(button(t("Mettre en pause"), "secondary", act("control", { id: x.id, action: "pause" })));
    }
    actions.append(button(t("Annuler"), "quiet", act("control", { id: x.id, action: "cancel" })));
  }
  return card;
}

function updateCard(card, x) {
  const ratio = x.total ? Math.min(1, x.done / x.total) : 0;
  const fill = card.querySelector(":scope > .track .fill");
  if (fill) {
    fill.style.transform = `scaleX(${ratio})`;
    fill.parentElement.setAttribute("aria-valuenow", Math.round(ratio * 100));
  }
  const list = card.querySelector(".moving");
  if (list) {
    // Les fichiers partent dans l'ordre de la liste : le total dit où en est chacun.
    let left = x.done, current = 0;
    x.preview.forEach(([, size], i) => {
      const part = size ? Math.min(1, left / size) : 1;
      if (left > 0) current = i;
      left = Math.max(0, left - size);
      list.children[i].querySelector(".fill").style.transform = `scaleX(${part})`;
    });
    if (list.dataset.current !== String(current)) {
      list.dataset.current = current;
      list.scrollTop = list.children[current].offsetTop - list.offsetTop - 28;
    }
  }
  const parts = [];
  if (x.done > 0 || x.phase === "running") {
    parts.push(el("strong", { textContent: `${Math.floor(ratio * 100)} %` }),
      el("span", { className: "num", textContent: t("{done} sur {total}", { done: bytes(x.done), total: bytes(x.total) }) }));
  }
  if (x.phase === "running") {
    if (x.speed > 0) parts.push(el("span", { className: "num", textContent: `${bytes(x.speed)}/s` }));
    if (x.eta !== null) parts.push(el("span", { className: "num", textContent: t("Encore {time}", { time: duration(x.eta) }) }));
  } else if (x.incoming && x.phase === "consent") {
    const question = x.kind === "text" ? "{peer} veut vous envoyer un texte"
      : x.kind === "pair" ? "{peer} veut devenir un appareil de confiance. N'acceptez que si c'est votre PC ou celui d'un proche"
      : "{peer} veut vous envoyer ces fichiers";
    parts.push(el("span", { textContent: t(question, { peer: x.peer }) }));
  } else {
    parts.push(el("span", { textContent: t(STATUS[x.phase] ?? "") }));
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
    const shape = [t.phase, t.peer, t.label, t.count, t.online, t.relayed, t.kind, t.recipients, t.reached].join("|");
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

function renderHistory(history) {
  const rows = history.map((e) => {
    // Un échec avant la liste des fichiers n'a qu'un code et un message.
    const date = new Intl.DateTimeFormat(locale, { dateStyle: "short", timeStyle: "short" }).format(e.created * 1000);
    const detail = e.error ? t(e.error)
      : t(e.incoming ? "Reçu de {peer} le {date}" : "Envoyé à {peer} le {date}", { peer: e.peer || t("personne"), date });
    const tools = el("div", { className: "tools" });
    if (e.code) {
      tools.append(button(t("Reprendre"), "secondary", async () => {
        await call("join", { code: e.code });
        show("home");
        refresh();
      }));
    } else if (e.incoming && e.phase === "done") {
      tools.append(iconButton("folder", t("Ouvrir le dossier"), () => call("open_folder", { id: e.id })));
    }
    tools.append(iconButton("x", t("Retirer de l'historique"), act("remove", { id: e.id })));
    return el("li", {},
      icon(e.incoming ? "down" : "up"),
      el("div", {},
        el("div", { className: "name", textContent: nameOf(e) ?? title(e.label), title: nameOf(e) ?? title(e.label) }),
        el("small", { textContent: detail, title: detail })),
      el("span", { className: `state ${e.phase}` }, el("span", { textContent: t(ENDINGS[e.phase]) }),
        e.total ? el("span", { className: "size", textContent: bytes(e.total) }) : null),
      tools);
  });
  $("history-list").replaceChildren(...(rows.length ? rows
    : [el("li", { className: "empty", textContent: t("Vos transferts terminés apparaîtront ici") })]));
  renderRecent(history.slice(0, 8));
}
function renderRecent(entries) {
  $("recent").replaceChildren(...(entries.length ? entries.map((e) => {
    const done = e.phase === "done";
    const name = nameOf(e) ?? title(e.label);
    const row = button("", "row", () => done && e.incoming && e.kind === "files" ? call("open_folder", { id: e.id }) : show("history"));
    row.title = e.peer ? `${name}, ${e.peer}` : name;
    row.append(icon(e.incoming ? "down" : "up"), el("span", { className: "name", textContent: name }),
      el("span", { className: e.phase === "failed" ? "size word bad" : done && e.total ? "size" : "size word", textContent: done && e.total ? bytes(e.total) : t(ENDINGS[e.phase]) }));
    return el("li", {}, row);
  }) : [el("li", { className: "empty", textContent: t("Aucun transfert") })]));
}

/* Textes reçus et appareils de confiance */
let texts = [];
let devices = [];
let shown = "";
function renderTexts() {
  $("texts").replaceChildren(...texts.map((m) => {
    const actions = el("div", { className: "actions" });
    if (/^https?:\/\/[!#-~]+$/.test(m.text.trim())) {
      actions.append(button(t("Ouvrir le lien"), "secondary", () => call("open_link", { id: m.id })));
    }
    actions.append(
      button(t("Fermer"), "quiet", act("dismiss_text", { id: m.id })),
      button(t("Copier"), "primary", async () => {
        await navigator.clipboard.writeText(m.text);
        toast(t("Copié"));
      }));
    return el("article", {},
      el("div", { className: "card-head" },
        el("span", { className: "title", textContent: t("Texte reçu de {peer}", { peer: m.peer }) }), actions),
      el("div", { className: "received", textContent: m.text }));
  }));
}
// L'état vient des annonces du réseau local ; hors de ce réseau, un appareil reste joignable par Internet.
const where = (d) => el("span", { className: d.address ? "size" : "size word", textContent: d.address ?? t(d.nearby ? "Réseau local" : "Hors réseau local") });
const dot = (on) => el("i", { className: on ? "dot on" : "dot" });
function renderDevices() {
  $("devices").replaceChildren(...devices.map((d) =>
    el("li", {}, dot(d.nearby), el("span", { textContent: d.name }), where(d),
      button(t("Oublier"), "quiet", act("forget", { device: d.id })))));
  const sorted = [...devices].sort((a, b) => b.nearby - a.nearby);
  $("send-devices").replaceChildren(...(sorted.length ? sorted.map((d) => {
    const row = button("", "row", async () => {
      await call("send_to", { device: d.id, ...payload() });
      sent();
    });
    row.append(dot(d.nearby), el("span", { className: "name", textContent: d.name }),
      el("span", { className: "go", textContent: t("Envoyer") }), where(d));
    return el("li", {}, row);
  }) : [el("li", { className: "empty", textContent: t("Ajoutez votre autre PC pour lui envoyer sans code") })]));
  updateSend();
}
const LIMITS = [0, 1, 5, 10, 25, 50];
function renderLimits() {
  const current = $("limit").value;
  $("limit").replaceChildren(...LIMITS.map((mb) => {
    const value = mb * 1024 * 1024;
    return el("option", { value, textContent: mb ? `${bytes(value)}/s` : t("Sans limite") });
  }));
  $("limit").value = current || "0";
}
$("limit").onchange = () => call("set_limit", { limit: Number($("limit").value) });
$("pair").onclick = $("pair-here").onclick = async () => {
  await call("pair");
  show("home");
  refresh();
};

/* Mise à jour : vérifiée au lancement, puis toutes les six heures. */
let update = { current: "", available: null };
function renderUpdate() {
  const version = update.available;
  $("update").hidden = !version;
  $("update").textContent = version ? t("v{version} dispo", { version }) : "";
  $("update").title = version ? t("Installer la version {version} et redémarrer", { version }) : "";
  $("check-update").hidden = Boolean(update.store);
  $("check-update").textContent = version ? t("Installer la version {version} et redémarrer", { version }) : t("Rechercher une mise à jour");
  $("version").textContent = update.current;
  $("build").textContent = update.current ? `MIT · v${update.current}` : "MIT";
}
async function checkUpdate() {
  update = await invoke("check_update");
  renderUpdate();
}
$("update").onclick = $("check-update").onclick = async () => {
  $("update").disabled = $("check-update").disabled = true;
  try {
    if (update.available) {
      toast(t("Téléchargement de la mise à jour"));
      await invoke("install_update");
    } else {
      await checkUpdate();
      toast(update.available ? t("Version {version} disponible", { version: update.available }) : t("Vous avez la dernière version"));
    }
  } catch (error) {
    // Les messages de l'application sont en français, ceux du réseau ne le sont pas.
    toast(update.available && String(error).startsWith("Terminez") ? t(String(error)) : t("Mise à jour impossible pour le moment"));
  } finally {
    $("update").disabled = $("check-update").disabled = false;
  }
};
// La version s'affiche même sans réseau.
window.__TAURI__.app.getVersion().then((version) => { update.current ||= version; renderUpdate(); });
// Sans réseau, la recherche attend le prochain passage ou un clic.
const silentCheck = () => checkUpdate().catch(() => {});
silentCheck();
setInterval(silentCheck, 6 * 3600 * 1000);

/* Paramètres */
function applyTheme() {
  document.documentElement.dataset.mode = prefs.mode;
  document.documentElement.dataset.accent = prefs.accent;
  // La barre de titre de Windows suit le choix.
  window.__TAURI__.window.getCurrentWindow().setTheme(prefs.mode === "system" ? null : prefs.mode);
}
function applyLanguage() {
  setLanguage(prefs.language);
  translatePage();
  $("language").options[0].textContent = t("Automatique");
  $("toast").classList.remove("show");
  for (const entry of cards.values()) entry.node.remove();
  cards.clear();
  renderPicked();
  renderHistory(history);
  renderUpdate();
  renderLimits();
  renderTexts();
  renderDevices();
}
function save(key, value) {
  prefs[key] = value;
  localStorage.setItem(key, value);
}
$("language").append(
  el("option", { value: "auto" }),
  ...Object.entries(LANGUAGES).map(([value, textContent]) => el("option", { value, textContent })));
$("language").value = prefs.language;
$("language").onchange = () => { save("language", $("language").value); applyLanguage(); refresh(); };
for (const input of document.querySelectorAll('input[name="mode"], input[name="accent"]')) {
  input.checked = prefs[input.name] === input.value;
  input.onchange = () => { save(input.name, input.value); applyTheme(); };
}

/* Barre d'état */
function renderStatus(transfers) {
  const online = navigator.onLine;
  $("net-dot").classList.toggle("on", online);
  const running = transfers.filter((x) => x.phase === "running");
  $("status").classList.toggle("busy", running.length > 0);
  if (!running.length) {
    $("status").textContent = `${t("PRÊT")} · ${t(online ? "RÉSEAU LOCAL" : "HORS LIGNE")}`;
    return;
  }
  const speed = (incoming) => running.filter((x) => x.incoming === incoming).reduce((sum, x) => sum + x.speed, 0);
  $("status").textContent = [[true, "RÉCEPTION"], [false, "ENVOI"]]
    .filter(([incoming]) => running.some((x) => x.incoming === incoming))
    .map(([incoming, label]) => `${t(label)} ${bytes(speed(incoming))}/s`).join(" · ");
}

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
    // Redessinés seulement s'ils changent : une sélection de texte reste en place.
    const key = JSON.stringify([state.texts, state.devices]);
    if (key !== shown) {
      shown = key;
      texts = state.texts;
      devices = state.devices;
      renderTexts();
      renderDevices();
    }
    if (document.activeElement !== $("limit")) $("limit").value = state.limit;
    if (state.link) {
      show("home");
      setCode(state.link);
      $("join-button").focus();
    }
    $("dir-path").textContent = $("dir-setting").textContent = state.download_dir;
    renderStatus(state.transfers);
    if (state.history) {
      history = state.history;
      revision = state.revision;
      renderHistory(history);
    }
    // Une carte qui disparaît annonce son issue.
    for (const id of renderActive(state.transfers)) {
      const e = history.find((h) => h.id === id);
      if (e) toast(e.error ? t(e.error) : `${t(ENDINGS[e.phase])} : ${nameOf(e) ?? title(e.label)}`);
    }
  } finally {
    busy = false;
    const delay = again ? 0 : document.hidden ? 2000 : active ? 400 : 1500;
    again = false;
    timer = setTimeout(refresh, delay);
  }
}
// Coller du texte sur l'accueil ouvre directement l'envoi de texte.
document.addEventListener("paste", (e) => {
  const text = e.clipboardData.getData("text");
  if (e.defaultPrevented || $("home").hidden || $("home").dataset.state !== "idle" || !text) return;
  e.preventDefault();
  $("message").value = text.slice(0, $("message").maxLength);
  setMode("text");
});
applyTheme();
applyLanguage();
document.addEventListener("visibilitychange", () => { if (!document.hidden) refresh(); });
refresh();
