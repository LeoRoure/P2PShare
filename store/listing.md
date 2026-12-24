# Microsoft Store submission

## Account (owner only)

1. Sign up as an individual developer at https://storedeveloper.microsoft.com (identity check).
2. In Partner Center, create a new app (MSIX) and reserve the name **P2P Share**.
3. Open *Product management > Product identity* and copy `Package/Identity/Name`, `Package/Identity/Publisher` and `PublisherDisplayName` into `store/identity.json`.
4. Run `powershell -File store\pack.ps1` and upload `dist\P2PShare-Store-x.y.z.msix`.

## Properties

- Category: Utilities & tools
- Price: free
- Privacy policy: https://github.com/LeoRoure/P2PShare/blob/main/PRIVACY.md
- Support: https://github.com/LeoRoure/P2PShare/issues

## Description (French)

P2P Share envoie des fichiers et des dossiers d'un PC à un autre, sur Internet ou en réseau local. L'expéditeur crée un code temporaire, le destinataire le saisit, voit la liste des fichiers et accepte. La connexion est directe quand c'est possible, chiffrée de bout en bout, et chaque fichier est vérifié à l'arrivée. Pause et reprise, historique local, sans compte ni publicité.

## Restricted capability: runFullTrust

P2P Share is a packaged Win32 desktop application (Rust, WebView2). It needs full trust to run as a desktop process and to read the files the user chooses to send and write received files to the user's download folder.

## Notes for certification

To test a transfer, open the app on two computers. On the first, add a file and click "Créer un code". On the second, type the code, click "Rejoindre", then "Accepter et recevoir". The interface follows the system language (French, English, Spanish, German).
