# Click & Play

**Just Minecraft. Nothing extra.**

Click & Play is a small, native, Vanilla Minecraft Java Edition launcher by **Masato**. It is an independent project, not connected to Nexolite Launcher or Mojang/Microsoft.

**0.1.0 Pre-Alpha** · Rust · MIT · English / Українська

Open. Download. Play. Minimal by design. Fast by nature.

> Pre-alpha: initial implementation. Compiling a platform build does not prove that Minecraft can run on that OS. See [development status](docs/DEVELOPMENT_STATUS.md) and [compatibility](docs/COMPATIBILITY.md).

## Getting started

1. Obtain a platform artifact from [Actions](https://github.com/nikimiki7221-jpg/Click-Play/actions) (only successful runs).
2. Extract it and run `click-play.exe` (Windows) or `./click-play` (Linux/macOS). On macOS this is an unsigned development binary, not a signed application bundle.
3. Choose a version, sign in with a Microsoft account that owns Minecraft Java Edition, and choose **PLAY**.

### Microsoft authentication

The code implements the Microsoft device authorization flow, Xbox Live/XSTS exchange, Minecraft entitlement and profile verification, and session refresh. A **Minecraft-services-approved public application client ID** is required. The repository intentionally has no borrowed app ID, private key, client secret, or credentials. A maintainer needs to register a public-client app accepting personal Microsoft accounts, enable public client flows, and obtain access to the Minecraft services before distributing a ready-to-sign-in build. Minecraft services may reject an app without approval. Use the normal sign-in and family/account permissions; no authentication checks are bypassed.

For development, enter the approved public application ID in Accounts, or supply `CLICK_PLAY_MICROSOFT_CLIENT_ID` at build time. The launcher asks for a device code, which is entered on Microsoft's website. Login credentials are stored in the OS credential vault: Windows Credential Manager, macOS Keychain, or Linux Secret Service (a running, unlocked service is required). No password or refresh/access token is stored in settings.json. Internet is required for first login. Offline reuse is limited to already verified owners with a still-valid cached token and cached game files, and does not override account or family restrictions.

### Quick actions

- **F2 / pencil:** choose the Minecraft version.
- **Ctrl+O / folder:** open the selected game's actual directory in the system file manager.
- **Ctrl+,** Settings; **Ctrl+L** Accounts; **Esc** Home; **Enter** Play on Home.
- The two icons remain faintly visible for touch devices and become more prominent on hover. They are separate hit targets from PLAY.

By default, worlds, screenshots, settings, resource packs, and logs use separate per-version game folders. The launcher shares assets, official libraries, client downloads, and Java runtimes; switching modes never migrates or deletes existing game files.

## Build from source

Install current stable Rust. On Linux, a standard desktop session with X11 or Wayland, a working Secret Service for login, and the platform build tools are required. The workflow includes Linux development dependencies.

```sh
cargo test --workspace --locked
cargo build --release --locked -p click-play
```

The output is `target/release/click-play` (or `click-play.exe`). The source workspace consists of an independent core and native Iced/Tiny-Skia desktop binary. It does not use a WebView, browser engine, Electron, telemetry, news, ads, or third-party mod managers.

## Українською

Click & Play — легкий нативний лаунчер для Vanilla Minecraft Java. Виберіть версію, увійдіть у власний ліцензійний акаунт і натисніть PLAY. Олівець відкриває вибір версії, папка — ігровий каталог. Підтримуються українська й англійська локалізації. Потрібен дозволений Microsoft Client ID; без нього вхід не налаштовано.

## License

MIT for Click & Play's source. Dependencies retain their respective licenses. Minecraft and Java packages are obtained from their respective providers; no game files are bundled. Minecraft is a trademark of Mojang/Microsoft. This project is not affiliated with or endorsed by them.
