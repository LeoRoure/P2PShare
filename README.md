# P2P Share

Envoi de fichiers et de dossiers d'un PC à un autre, sur Internet ou en réseau local, avec un code temporaire.

## Utilisation

1. Lancez `dist/P2PShare.exe` sur les deux PC (Windows 10 ou 11, WebView2 requis). Autorisez-le dans le pare-feu si Windows le demande.
2. Expéditeur : ajoutez des fichiers ou un dossier, **Créer un code**, puis transmettez le code.
3. Destinataire : saisissez le code, **Rejoindre**, vérifiez la liste, **Accepter et recevoir**.

Les fichiers arrivent dans votre dossier Téléchargements. Rien n'est écrasé.

## Fonctionnement

- Connexion directe quand c'est possible, sinon par un relais (bibliothèque [iroh](https://iroh.computer)).
- Chiffrement de bout en bout : le relais ne lit pas les fichiers.
- Chaque fichier est vérifié par BLAKE3.
- Pause, reprise et reconnexion automatique. Après un redémarrage, renvoyez les mêmes fichiers : la réception reprend où elle en était.
- Un code non utilisé expire au bout de 30 minutes. Le premier destinataire qui accepte réserve le partage.

## À savoir

- Le code vaut autorisation : toute personne qui le connaît peut demander les fichiers. Transmettez-le par un canal sûr.
- La mise en relation et le relais utilisent les serveurs publics d'iroh (n0). Ils voient les adresses IP, et leur débit est très limité (environ 60 Ko/s mesuré lors d'un essai par relais). Pour un usage intensif, hébergez votre propre relais.
- L'expéditeur doit garder l'application ouverte.

## Compilation

```powershell
cargo test
cargo build --release
```

`cargo test -- --include-ignored` ajoute les essais qui passent par Internet.
