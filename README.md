# P2P Share

Envoi de fichiers et de dossiers d'un PC à un autre, sur Internet ou en réseau local, avec un code temporaire. Windows 10 et 11.

## Installation

Téléchargez `P2PShare-Setup-x.y.z.exe` depuis la [dernière version](https://github.com/LeoRoure/P2PShare/releases/latest) et lancez-le. L'installateur n'est pas signé par un certificat Windows : SmartScreen affiche un avertissement (« Informations complémentaires », puis « Exécuter quand même »). La somme SHA-256 du fichier est publiée dans `SHA256SUMS.txt`.

Le bouton **Mettre à jour**, en haut à droite, passe en bleu quand une nouvelle version existe.

## Utilisation

1. Expéditeur : ajoutez des fichiers ou un dossier, **Créer un code**, puis transmettez le code.
2. Destinataire : saisissez le code, **Rejoindre**, vérifiez la liste, **Accepter et recevoir**.

Les fichiers arrivent dans votre dossier Téléchargements. Rien n'est écrasé.

## Fonctionnement

- Connexion directe quand c'est possible, sinon par un relais (bibliothèque [iroh](https://iroh.computer)).
- Chiffrement de bout en bout : le relais ne lit pas les fichiers.
- Chaque fichier est vérifié par BLAKE3.
- Pause, reprise et reconnexion automatique. Après un redémarrage, renvoyez les mêmes fichiers : la réception reprend où elle en était.
- Un code non utilisé expire au bout de 30 minutes. Le premier destinataire qui accepte réserve le partage.

## Sécurité

- Le destinataire doit prouver qu'il connaît le code avant de recevoir la moindre information.
- Les chemins reçus sont contrôlés : rien ne s'écrit hors du dossier de réception.
- Les fichiers reçus sont marqués comme venant d'Internet : Windows avertit avant de les lancer (disques NTFS).
- Une mise à jour n'est installée que si sa signature correspond à la clé inscrite dans l'application.

## À savoir

- Le code vaut autorisation : toute personne qui le connaît peut demander les fichiers. Transmettez-le par un canal sûr.
- N'ouvrez que les fichiers envoyés par une personne de confiance.
- La mise en relation et le relais utilisent les serveurs publics d'iroh (n0). Ils voient les adresses IP, et leur débit est très limité (environ 60 Ko/s mesuré lors d'un essai par relais).
- Pour établir une liaison directe, l'application peut ouvrir un port sur la box (UPnP).
- L'expéditeur doit garder l'application ouverte.

## Développement

```powershell
cargo test
cargo test -- --include-ignored   # ajoute les essais par Internet
cargo tauri build                 # installateur (cargo install tauri-cli)
```

Publication d'une version (augmenter d'abord `version` dans `Cargo.toml`) :

```powershell
powershell -File scripts\release.ps1 -Notes "Ce qui change"
```
