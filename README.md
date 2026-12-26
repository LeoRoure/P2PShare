# <img src="icons/icon.png" alt="" width="40" align="top"> P2P Share

Send files and folders from one PC to another, over the internet or a local network, with a temporary code. - Send files, folders, or a piece of text or a link
- One code for one recipient, or for several
- Share links (`p2pshare://CODE`) and QR codes
- Trusted devices: pair two PCs once, then send without typing a code. The ones on your local network show up live
- Optional upload limit

Windows 10 and 11. Available in French, English, Spanish and German, with dark and light themes and a choice of accent colours (**Settings**).

## Install

Download `P2PShare-Setup-x.y.z.exe` from the [latest release](https://github.com/LeoRoure/P2PShare/releases/latest) and run it. The installer is not signed with a Windows certificate yet, so SmartScreen shows a warning ("More info", then "Run anyway"). The SHA-256 checksum is published in `SHA256SUMS.txt`.

When a new version is out, a link appears at the top right. You can also check from **Settings**.

## Use

1. Sender: add files or a folder, click **Create a code**, and pass the code on.
2. Recipient: type the code, click **Join**, check the list, then **Accept and receive**.

Files land in your Downloads folder; click the path at the top to open it, or change it in **Settings**. Nothing is overwritten.

## How it works

- Direct connection when possible, otherwise through a relay ([iroh](https://iroh.computer)).
- End-to-end encrypted: the relay cannot read the files.
- Every file is verified with BLAKE3.
- Pause, resume and automatic reconnection. After a restart, send the same files again and the transfer picks up where it stopped.
- An unused code expires after 30 minutes. The first recipient who accepts takes the share.
- Only one window of the app can be open.

## Security

- The recipient must prove they know the code before receiving any information.
- Received paths are checked: nothing is written outside the download folder.
- Received files are marked as coming from the internet, so Windows warns before running them (NTFS drives).
- An update is installed only if its signature matches the key built into the app.

## Good to know

- The code is the authorization: anyone who has it can ask for the files. Share it over a safe channel.
- Only open files sent by someone you trust.
- Peer discovery and relaying use the public iroh (n0) servers. They see IP addresses, and relay throughput is very limited (about 60 KB/s in one test).
- To get a direct connection, the app may open a port on your router (UPnP).
- The sender must keep the app open.

[Privacy policy](PRIVACY.md)

## Development

```powershell
cargo test
cargo test -- --include-ignored   # adds the tests that go over the internet
cargo tauri build                 # installer (cargo install tauri-cli)
```

Microsoft Store package (identity values come from Partner Center, see `store/listing.md`):

```powershell
powershell -File store\pack.ps1
```

Publishing a version (first bump `version` in `Cargo.toml`):

```powershell
powershell -File scripts\release.ps1 -Notes "What changed"
```

## Credits

Interface set in [Geist and Geist Mono](https://github.com/vercel/geist-font) (SIL Open Font License, see `ui/fonts/OFL.txt`), with icons from [Lucide](https://lucide.dev) (ISC).
