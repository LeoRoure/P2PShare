"use strict";
// La clé est le texte français ; chaque ligne donne l'anglais, l'espagnol et l'allemand.
const LANGUAGES = { fr: "Français", en: "English", es: "Español", de: "Deutsch" };
const TRANSLATIONS = {
  "Transferts": ["Transfers", "Transferencias", "Übertragungen"],
  "Historique": ["History", "Historial", "Verlauf"],
  "Paramètres": ["Settings", "Ajustes", "Einstellungen"],
  "Ouvrir le dossier de réception": ["Open the download folder", "Abrir la carpeta de recepción", "Empfangsordner öffnen"],
  "Changer": ["Change", "Cambiar", "Ändern"],
  "Mettre à jour": ["Update", "Actualizar", "Aktualisieren"],
  "Rechercher une mise à jour": ["Check for updates", "Buscar actualizaciones", "Nach Updates suchen"],
  "Envoyer": ["Send", "Enviar", "Senden"],
  "Glissez des fichiers ou un dossier ici": ["Drop files or a folder here", "Arrastra archivos o una carpeta aquí", "Dateien oder Ordner hierher ziehen"],
  "Choisir des fichiers": ["Choose files", "Elegir archivos", "Dateien wählen"],
  "Choisir un dossier": ["Choose a folder", "Elegir carpeta", "Ordner wählen"],
  "Créer un code": ["Create a code", "Crear un código", "Code erstellen"],
  "Recevoir": ["Receive", "Recibir", "Empfangen"],
  "Code donné par l'expéditeur": ["Code from the sender", "Código del remitente", "Code vom Absender"],
  "Rejoindre": ["Join", "Unirse", "Verbinden"],
  "Vous verrez la liste des fichiers avant de les accepter": ["You will see the file list before accepting", "Verás la lista de archivos antes de aceptarlos", "Du siehst die Dateiliste, bevor du annimmst"],
  "Tout effacer": ["Clear all", "Borrar todo", "Alles löschen"],
  "Langue": ["Language", "Idioma", "Sprache"],
  "Automatique": ["Automatic", "Automático", "Automatisch"],
  "Apparence": ["Appearance", "Apariencia", "Darstellung"],
  "Système": ["System", "Sistema", "System"],
  "Clair": ["Light", "Claro", "Hell"],
  "Sombre": ["Dark", "Oscuro", "Dunkel"],
  "Couleur": ["Colour", "Color", "Farbe"],
  "Cobalt": ["Cobalt", "Cobalto", "Kobalt"],
  "Émeraude": ["Emerald", "Esmeralda", "Smaragd"],
  "Lagon": ["Teal", "Turquesa", "Petrol"],
  "Prune": ["Plum", "Ciruela", "Pflaume"],
  "Framboise": ["Raspberry", "Frambuesa", "Himbeere"],
  "Version": ["Version", "Versión", "Version"],
  "Dossier": ["Folder", "Carpeta", "Ordner"],
  "Retirer {name}": ["Remove {name}", "Quitar {name}", "{name} entfernen"],
  "Préparation des fichiers": ["Preparing files", "Preparando archivos", "Dateien werden vorbereitet"],
  "En attente du destinataire": ["Waiting for the recipient", "Esperando al destinatario", "Warten auf den Empfänger"],
  "Recherche de l'expéditeur": ["Looking for the sender", "Buscando al remitente", "Absender wird gesucht"],
  "Le destinataire regarde la liste": ["The recipient is reviewing the list", "El destinatario está revisando la lista", "Der Empfänger prüft die Liste"],
  "En pause": ["Paused", "En pausa", "Pausiert"],
  "Mis en pause par l'autre appareil": ["Paused by the other device", "Pausado por el otro dispositivo", "Vom anderen Gerät pausiert"],
  "Connexion perdue, nouvelle tentative": ["Connection lost, retrying", "Conexión perdida, reintentando", "Verbindung verloren, neuer Versuch"],
  "Code {code}": ["Code {code}", "Código {code}", "Code {code}"],
  "Nouveau partage": ["New share", "Nuevo envío", "Neue Freigabe"],
  "1 fichier, {size}": ["1 file, {size}", "1 archivo, {size}", "1 Datei, {size}"],
  "{count} fichiers, {size}": ["{count} files, {size}", "{count} archivos, {size}", "{count} Dateien, {size}"],
  "Copier le code": ["Copy code", "Copiar código", "Code kopieren"],
  "Code copié": ["Code copied", "Código copiado", "Code kopiert"],
  "Préparation du partage": ["Preparing the share", "Preparando el envío", "Freigabe wird vorbereitet"],
  "Donnez ce code au destinataire. Valable 30 minutes, gardez l'application ouverte": ["Give this code to the recipient. Valid for 30 minutes, keep the app open", "Da este código al destinatario. Válido 30 minutos, mantén la aplicación abierta", "Gib diesen Code dem Empfänger. 30 Minuten gültig, lass die App geöffnet"],
  "Joignable sur le réseau local, connexion à Internet en cours": ["Reachable on the local network, connecting to the internet", "Accesible en la red local, conectando a Internet", "Im lokalen Netz erreichbar, Internetverbindung wird aufgebaut"],
  "Ce PC": ["This PC", "Este PC", "Dieser PC"],
  "direct": ["direct", "directa", "direkt"],
  "via relais": ["via relay", "por relé", "über Relay"],
  "et {count} autres fichiers": ["and {count} more files", "y {count} archivos más", "und {count} weitere Dateien"],
  "Refuser": ["Decline", "Rechazar", "Ablehnen"],
  "Accepter et recevoir": ["Accept and receive", "Aceptar y recibir", "Annehmen und empfangen"],
  "Reprendre": ["Resume", "Reanudar", "Fortsetzen"],
  "Mettre en pause": ["Pause", "Pausar", "Pausieren"],
  "Annuler": ["Cancel", "Cancelar", "Abbrechen"],
  "{done} sur {total}": ["{done} of {total}", "{done} de {total}", "{done} von {total}"],
  "Encore {time}": ["{time} left", "Quedan {time}", "Noch {time}"],
  "{peer} veut vous envoyer ces fichiers": ["{peer} wants to send you these files", "{peer} quiere enviarte estos archivos", "{peer} möchte dir diese Dateien senden"],
  "Terminé": ["Done", "Completado", "Fertig"],
  "Annulé": ["Cancelled", "Cancelado", "Abgebrochen"],
  "Refusé": ["Declined", "Rechazado", "Abgelehnt"],
  "Code expiré": ["Code expired", "Código caducado", "Code abgelaufen"],
  "Interrompu": ["Interrupted", "Interrumpido", "Unterbrochen"],
  "Échec": ["Failed", "Error", "Fehlgeschlagen"],
  "Reçu de {peer} le {date}": ["Received from {peer} on {date}", "Recibido de {peer} el {date}", "Empfangen von {peer} am {date}"],
  "Envoyé à {peer} le {date}": ["Sent to {peer} on {date}", "Enviado a {peer} el {date}", "Gesendet an {peer} am {date}"],
  "personne": ["no one", "nadie", "niemanden"],
  "Ouvrir le dossier": ["Open folder", "Abrir carpeta", "Ordner öffnen"],
  "Retirer de l'historique": ["Remove from history", "Quitar del historial", "Aus dem Verlauf entfernen"],
  "Vos transferts terminés apparaîtront ici": ["Your finished transfers will appear here", "Tus transferencias terminadas aparecerán aquí", "Abgeschlossene Übertragungen erscheinen hier"],
  "Installer la version {version} et redémarrer": ["Install version {version} and restart", "Instalar la versión {version} y reiniciar", "Version {version} installieren und neu starten"],
  "Version {version}, à jour": ["Version {version}, up to date", "Versión {version}, actualizada", "Version {version}, aktuell"],
  "Téléchargement de la mise à jour": ["Downloading the update", "Descargando la actualización", "Update wird heruntergeladen"],
  "Version {version} disponible": ["Version {version} available", "Versión {version} disponible", "Version {version} verfügbar"],
  "Vous avez la dernière version": ["You have the latest version", "Tienes la última versión", "Du hast die neueste Version"],
  "Mise à jour impossible pour le moment": ["Update not possible right now", "No se puede actualizar ahora", "Update derzeit nicht möglich"],
  "{first} et {count} autre(s)": ["{first} and {count} more", "{first} y {count} más", "{first} und {count} weitere"],
  // Messages venus de l'application (Rust).
  "aucun fichier à envoyer": ["no file to send", "ningún archivo para enviar", "keine Datei zum Senden"],
  "impossible d'envoyer un disque entier": ["a whole drive cannot be sent", "no se puede enviar un disco entero", "ein ganzes Laufwerk kann nicht gesendet werden"],
  "trop de fichiers": ["too many files", "demasiados archivos", "zu viele Dateien"],
  "liste de fichiers invalide": ["invalid file list", "lista de archivos no válida", "ungültige Dateiliste"],
  "deux fichiers portent le même nom": ["two files have the same name", "dos archivos tienen el mismo nombre", "zwei Dateien haben denselben Namen"],
  "chemin de fichier refusé": ["file path refused", "ruta de archivo rechazada", "Dateipfad abgelehnt"],
  "Un code compte 10 caractères": ["A code has 10 characters", "Un código tiene 10 caracteres", "Ein Code hat 10 Zeichen"],
  "Ce code est déjà ouvert": ["This code is already open", "Este código ya está abierto", "Dieser Code ist bereits geöffnet"],
  "code illisible": ["unreadable code", "código ilegible", "Code nicht lesbar"],
  "annulé par l'expéditeur": ["cancelled by the sender", "cancelado por el remitente", "vom Absender abgebrochen"],
  "quelqu'un d'autre utilise déjà ce code": ["someone else is already using this code", "otra persona ya está usando este código", "jemand anderes nutzt diesen Code bereits"],
  "expéditeur injoignable": ["sender unreachable", "no se puede contactar al remitente", "Absender nicht erreichbar"],
  "aucun partage trouvé avec ce code : vérifiez-le, ou demandez-en un nouveau": ["no share found with this code: check it, or ask for a new one", "no hay ningún envío con este código: revísalo o pide uno nuevo", "keine Freigabe mit diesem Code: prüfe ihn oder frage nach einem neuen"],
  "ces fichiers sont déjà en cours de réception": ["these files are already being received", "estos archivos ya se están recibiendo", "diese Dateien werden bereits empfangen"],
  "réception incomplète": ["incomplete download", "recepción incompleta", "Empfang unvollständig"],
  "un fichier est arrivé corrompu : relancez la réception": ["a file arrived damaged: receive it again", "un archivo llegó dañado: vuelve a recibirlo", "eine Datei kam beschädigt an: bitte erneut empfangen"],
  "un fichier a changé pendant l'envoi": ["a file changed while being sent", "un archivo cambió durante el envío", "eine Datei wurde während des Sendens geändert"],
  "message trop grand": ["message too large", "mensaje demasiado grande", "Nachricht zu groß"],
  "demande invalide": ["invalid request", "solicitud no válida", "ungültige Anfrage"],
  "Terminez ou annulez les transferts en cours avant de mettre à jour": ["Finish or cancel current transfers before updating", "Termina o cancela las transferencias antes de actualizar", "Beende oder brich laufende Übertragungen vor dem Update ab"],
  "Aucune mise à jour à installer": ["No update to install", "No hay actualización que instalar", "Kein Update zu installieren"],
};

let lang = "fr";
let locale = "fr-FR";
function setLanguage(choice) {
  const system = navigator.language.slice(0, 2).toLowerCase();
  lang = choice !== "auto" && choice in LANGUAGES ? choice : system in LANGUAGES ? system : "en";
  locale = { fr: "fr-FR", en: "en-GB", es: "es-ES", de: "de-DE" }[lang];
  document.documentElement.lang = lang;
}

function t(key, values = {}) {
  const column = { en: 0, es: 1, de: 2 }[lang];
  const text = column === undefined ? key : TRANSLATIONS[key]?.[column] ?? key;
  return text.replace(/\{(\w+)\}/g, (all, name) => values[name] ?? all);
}

/** Traduit la page : le texte français d'origine sert de clé. */
function translatePage() {
  for (const node of document.querySelectorAll("[data-i18n]")) {
    node.dataset.i18n ||= node.textContent.trim();
    node.textContent = t(node.dataset.i18n);
  }
  for (const node of document.querySelectorAll("[data-i18n-title]")) {
    node.dataset.i18nTitle ||= node.title;
    node.title = t(node.dataset.i18nTitle);
    if (node.hasAttribute("aria-label")) node.setAttribute("aria-label", node.title);
  }
}
