"use strict";
// Appliqué avant l'affichage, pour ne pas voir passer le thème par défaut.
const prefs = {
  language: localStorage.getItem("language") ?? "auto",
  mode: localStorage.getItem("mode") ?? "system",
  accent: localStorage.getItem("accent") ?? "cobalt",
};
document.documentElement.dataset.mode = prefs.mode;
document.documentElement.dataset.accent = prefs.accent;
