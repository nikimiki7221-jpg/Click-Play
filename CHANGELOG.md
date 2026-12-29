# Changelog

## 0.1.1 Pre-Alpha — 2026-12-29

- Bundle a tiny original icon font so navigation, folder, pencil, refresh and selection controls no longer rely on system emoji or symbol glyphs.
- Automatically dismiss success messages after three seconds using a one-shot timer; newer messages and errors cannot be cleared by an older timer.
- Display the actual Cargo package version in the UI and test desktop notice logic in CI.

## 0.1.0 Pre-Alpha — 2026-12-29

- Independent Cargo workspace: native desktop and reusable launcher core.
- Minimal resizable dark UI, English/Ukrainian labels, accent presets and HEX, animation control, keyboard shortcuts, and folder/version quick actions.
- Mojang version manifest cache, four version filters, paged search results, selection persistence and installed markers.
- SHA-1/SHA-256 verified atomic downloads, six-worker limit, retries, installation locks, shared libraries/assets, isolated games.
- Legacy and modern launch arguments, platform library rules, native extraction, asset index handling and Temurin Java installation.
- Microsoft device authorization, Xbox/Minecraft token exchange and entitlement/profile verification; OS credential storage and account management. Approved application ID is not included.
- GitHub Actions multi-platform release artifacts, project architecture and compatibility notes.
- Actual launch with a licensed Microsoft account and cross-platform desktop compatibility require further validation.
