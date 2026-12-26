"use strict";
// La clé est le texte français ; chaque ligne donne l'anglais, l'espagnol et l'allemand.
const LANGUAGES = { fr: "Français", en: "English", es: "Español", de: "Deutsch" };
const TRANSLATIONS = {
  "Texte / Lien": ["Text / Link", "Texto / Enlace", "Text / Link"],
  "Ctrl+V colle un texte ou un lien": ["Ctrl+V pastes a text or a link", "Ctrl+V pega un texto o un enlace", "Strg+V fügt Text oder Link ein"],
  "Ajouter des fichiers": ["Add files", "Añadir archivos", "Dateien hinzufügen"],
  "Ajouter un dossier": ["Add a folder", "Añadir una carpeta", "Ordner hinzufügen"],
  "1 élément": ["1 item", "1 elemento", "1 Element"],
  "{count} éléments": ["{count} items", "{count} elementos", "{count} Elemente"],
  "Recevoir via code": ["Receive with a code", "Recibir con código", "Mit Code empfangen"],
  "À proximité": ["Nearby", "Cerca", "In der Nähe"],
  "Récents": ["Recent", "Recientes", "Zuletzt"],
  "Aucun transfert": ["No transfers yet", "Ninguna transferencia", "Keine Übertragungen"],
  "Ajoutez votre autre PC pour lui envoyer sans code": ["Add your other PC to send to it without a code", "Añade tu otro PC para enviarle sin código", "Füge deinen anderen PC hinzu, um ohne Code zu senden"],
  "Réseau local": ["Local network", "Red local", "Lokales Netz"],
  "Hors réseau local": ["Not on this network", "Fuera de la red local", "Nicht im lokalen Netz"],
  "Neutre": ["Neutral", "Neutro", "Neutral"],
  "v{version} dispo": ["v{version} available", "v{version} disponible", "v{version} verfügbar"],
  "PRÊT": ["READY", "LISTO", "BEREIT"],
  "RÉSEAU LOCAL": ["LOCAL NETWORK", "RED LOCAL", "LOKALES NETZ"],
  "HORS LIGNE": ["OFFLINE", "SIN CONEXIÓN", "OFFLINE"],
  "RÉCEPTION": ["RECEIVING", "RECIBIENDO", "EMPFANG"],
  "ENVOI": ["SENDING", "ENVIANDO", "SENDEN"],
  "Retour": ["Back", "Volver", "Zurück"],
  "Dossier de réception": ["Download folder", "Carpeta de recepción", "Empfangsordner"],
  "Transferts": ["Transfers", "Transferencias", "Übertragungen"],
  "Historique": ["History", "Historial", "Verlauf"],
  "Paramètres": ["Settings", "Ajustes", "Einstellungen"],
  "Ouvrir le dossier de réception": ["Open the download folder", "Abrir la carpeta de recepción", "Empfangsordner öffnen"],
  "Changer": ["Change", "Cambiar", "Ändern"],
  "Rechercher une mise à jour": ["Check for updates", "Buscar actualizaciones", "Nach Updates suchen"],
  "Envoyer": ["Send", "Enviar", "Senden"],
  "Glissez des fichiers ou un dossier ici": ["Drop files or a folder here", "Arrastra archivos o una carpeta aquí", "Dateien oder Ordner hierher ziehen"],
  "Créer un code": ["Create a code", "Crear un código", "Code erstellen"],
  "Recevoir": ["Receive", "Recibir", "Empfangen"],
  "Rejoindre": ["Join", "Unirse", "Verbinden"],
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
  "Téléchargement de la mise à jour": ["Downloading the update", "Descargando la actualización", "Update wird heruntergeladen"],
  "Version {version} disponible": ["Version {version} available", "Versión {version} disponible", "Version {version} verfügbar"],
  "Vous avez la dernière version": ["You have the latest version", "Tienes la última versión", "Du hast die neueste Version"],
  "Mise à jour impossible pour le moment": ["Update not possible right now", "No se puede actualizar ahora", "Update derzeit nicht möglich"],
  "{first} et {count} autre(s)": ["{first} and {count} more", "{first} y {count} más", "{first} und {count} weitere"],
  "Fichiers": ["Files", "Archivos", "Dateien"],
  "Texte ou lien": ["Text or link", "Texto o enlace", "Text oder Link"],
  "Collez un mot de passe, une adresse, un lien": ["Paste a password, an address, a link", "Pega una contraseña, una dirección, un enlace", "Passwort, Adresse oder Link einfügen"],
  "Plusieurs destinataires avec le même code": ["Several recipients with the same code", "Varios destinatarios con el mismo código", "Mehrere Empfänger mit demselben Code"],
  "Limite d'envoi": ["Upload limit", "Límite de envío", "Upload-Limit"],
  "Sans limite": ["No limit", "Sin límite", "Kein Limit"],
  "Appareils de confiance": ["Trusted devices", "Dispositivos de confianza", "Vertraute Geräte"],
  "Ajouter un appareil": ["Add a device", "Añadir un dispositivo", "Gerät hinzufügen"],
  "Oublier": ["Forget", "Olvidar", "Entfernen"],
  "Sur l'autre PC, saisissez le code affiché puis acceptez. Vos deux PC pourront ensuite s'envoyer sans code, tant que l'application est ouverte.": ["On the other PC, enter the code shown and accept. Both PCs can then send to each other without a code, while the app is open.", "En el otro PC, escribe el código mostrado y acepta. Después los dos PC podrán enviarse sin código, mientras la aplicación esté abierta.", "Gib auf dem anderen PC den angezeigten Code ein und bestätige. Danach können beide PCs ohne Code senden, solange die App geöffnet ist."],
  "Texte": ["Text", "Texto", "Text"],
  "Appairage d'un appareil": ["Pairing a device", "Emparejar un dispositivo", "Gerät koppeln"],
  "1 destinataire": ["1 recipient", "1 destinatario", "1 Empfänger"],
  "{count} destinataires": ["{count} recipients", "{count} destinatarios", "{count} Empfänger"],
  "Donnez ce code à vos destinataires. Valable 30 minutes, gardez l'application ouverte": ["Give this code to your recipients. Valid for 30 minutes, keep the app open", "Da este código a los destinatarios. Válido 30 minutos, mantén la aplicación abierta", "Gib diesen Code den Empfängern. 30 Minuten gültig, lass die App geöffnet"],
  "Saisissez ce code sur l'autre PC. Valable 5 minutes": ["Enter this code on the other PC. Valid for 5 minutes", "Escribe este código en el otro PC. Válido 5 minutos", "Gib diesen Code auf dem anderen PC ein. 5 Minuten gültig"],
  "Copier le lien": ["Copy link", "Copiar enlace", "Link kopieren"],
  "Lien copié": ["Link copied", "Enlace copiado", "Link kopiert"],
  "QR code": ["QR code", "Código QR", "QR-Code"],
  "Invitation envoyée à {name}": ["Invitation sent to {name}", "Invitación enviada a {name}", "Einladung an {name} gesendet"],
  "{name} est injoignable : ouvrez l'application sur cet appareil, ou donnez-lui le code": ["{name} is unreachable: open the app on that device, or give it the code", "No se puede contactar con {name}: abre la aplicación en ese dispositivo o dale el código", "{name} ist nicht erreichbar: öffne die App auf dem Gerät oder gib den Code weiter"],
  "{peer} veut vous envoyer un texte": ["{peer} wants to send you a text", "{peer} quiere enviarte un texto", "{peer} möchte dir einen Text senden"],
  "{peer} veut devenir un appareil de confiance. N'acceptez que si c'est votre PC ou celui d'un proche": ["{peer} wants to become a trusted device. Accept only if it is your PC or someone you know", "{peer} quiere ser un dispositivo de confianza. Acepta solo si es tu PC o de alguien cercano", "{peer} möchte ein vertrautes Gerät werden. Nur annehmen, wenn es dein PC oder der einer vertrauten Person ist"],
  "Accepter": ["Accept", "Aceptar", "Annehmen"],
  "Texte reçu de {peer}": ["Text received from {peer}", "Texto recibido de {peer}", "Text von {peer} empfangen"],
  "Copier": ["Copy", "Copiar", "Kopieren"],
  "Copié": ["Copied", "Copiado", "Kopiert"],
  "Ouvrir le lien": ["Open link", "Abrir enlace", "Link öffnen"],
  "Fermer": ["Close", "Cerrar", "Schließen"],
  "aucun texte à envoyer": ["no text to send", "no hay texto que enviar", "kein Text zum Senden"],
  "texte trop long": ["text too long", "texto demasiado largo", "Text zu lang"],
  "appareil inconnu": ["unknown device", "dispositivo desconocido", "unbekanntes Gerät"],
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
  for (const node of document.querySelectorAll("[data-i18n-placeholder]")) {
    node.dataset.i18nPlaceholder ||= node.placeholder;
    node.placeholder = t(node.dataset.i18nPlaceholder);
  }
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
