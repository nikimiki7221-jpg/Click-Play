# Architecture

The Cargo workspace contains two packages.

| Package / module | Responsibility |
|---|---|
| `click-play-core/config` | Atomic public settings, independent local launch profiles and account metadata |
| `click-play-core/storage` | Shared/per-version directories, path checks, file manager integration and install locking |
| `click-play-core/download` | TLS, streaming verified downloads, atomic replacement, bounded workers and retries |
| `click-play-core/minecraft` | Manifest, metadata, assets, libraries, platform rules, legacy/modern arguments, preparation and process spawning |
| `click-play-core/java` | Required Java major, system/manual detection and verified managed Temurin installation |
| `click-play-core/auth` | Microsoft device OAuth, Xbox/XSTS, Minecraft ownership and profile, OS credential vault |
| `click-play` | Iced/Tiny-Skia UI, app messages, bilingual labels, progress, keyboard shortcuts, animation and navigation |

The desktop has no browser engine. Iced processes window and user events, uses a software renderer, and subscribes to window frames only while transitions are active. Progress polling runs only during preparation or while a game process is tracked. Downloading, Java checks, authentication and process preparation happen on worker threads rather than in the UI update loop. Six parallel file workers verify and reuse existing files. The catalog is cached for six hours and paginated in the GUI.

## Data layout

```
settings.json                 # no credentials
minecraft/
  metadata/versions.json
  versions/<version>/
    version.json
    client.jar
    installed.json
    natives/<os>-<arch>-<metadata hash>/
  assets/
    indexes/
    objects/
    virtual/
    log_configs/
  libraries/
  java/
  games/<version>/            # separate mode, default
  shared-game/                # shared mode
  .install.lock
```

Files are written to temporaries before atomic installation. Game content is obtained using verified checksums from official metadata. Maven fallback checksums are stored for legacy versions. Resource mapping does not overwrite existing user resources. The launch command uses individual argument strings, not a shell. Credentials are never intentionally logged or placed in settings. Java process arguments contain the Minecraft token, as required by the game protocol; do not share process listings or command lines.

## Launch path

1. Require selected account; refresh Microsoft login then perform ownership verification (or use a still-valid previously verified cached session if the refresh endpoint is unreachable).
2. Lock installation directory; fetch/check version metadata, identify required platform libraries and asset files.
3. Download or repair missing/corrupt files; extract native files into stable platform/version directories.
4. Match Java major or download and verify a matching Temurin runtime. A system or manual Java can also be selected.
5. Build the JVM and game argument lists from the official metadata. Launch in the selected mode's game directory with logs redirected to `logs/click-play-latest.log`.

An installed marker describes a prepared installation, not proof of game compatibility. Launch errors without game-process diagnostics appear in the UI; game-process output is in its log folder.

Local profiles only retain preferences (version, memory and storage mode); they are not Minecraft identities or authentication bypasses.
