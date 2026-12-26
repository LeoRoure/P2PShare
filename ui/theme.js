"use strict";
// Appliqué avant l'affichage, pour ne pas voir passer le thème par défaut.
// La version 2 repart de l'accent neutre ; les autres couleurs restent au choix.
if (localStorage.getItem("design") !== "2") {
  localStorage.removeItem("accent");
  localStorage.setItem("design", "2");
}
const prefs = {
  language: localStorage.getItem("language") ?? "auto",
  mode: localStorage.getItem("mode") ?? "dark",
  accent: localStorage.getItem("accent") ?? "neutral",
};
document.documentElement.dataset.mode = prefs.mode;
document.documentElement.dataset.accent = prefs.accent;
