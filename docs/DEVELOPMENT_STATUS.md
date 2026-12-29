# Development status — 0.1.0 Pre-Alpha

## Implemented

- Independent MIT Rust workspace, native Iced/Tiny-Skia GUI (400 × 400 logical pixels, resizable).
- Version catalog, filtering, search, cache, storage layout, local settings profiles, quick actions and language selection.
- HTTP(S) downloader with TLS verification (HTTPS only), retry, checksum, repair, bounded worker pool and atomic writes.
- Version JSON, assets/index, shared libraries, legacy natives, Java runtime detection/verified Temurin download, process spawning.
- Microsoft sign-in flow, Xbox/Minecraft ownership check, OS secure credentials, account selection and removal.
- Multi-platform CI build/test matrix; release profile includes LTO and symbol stripping.

## Verified / not verified

- Local Linux x86-64: 8/8 core tests passed, including a synthetic offline installation fixture covering shared/separate storage and stable native paths.
- Live Mojang catalog smoke check: 936 entries, latest release 26.4.1 on 2026-12-29; cached repeat succeeded.
- Rust desktop compile check and first optimized Linux x86-64 build succeeded. Full GUI rendering could not be exercised in the headless build environment.
- No real Microsoft account credentials or Minecraft-services-approved application ID were available. Authentication and actual game startup have not been tested end-to-end.
- User-facing interface labels are bilingual; some technical errors are displayed in English.
- A color HEX field and six presets are included; not an unrestricted graphical color picker.
- CPU software rendering and conditional animation subscriptions are implemented; startup and idle memory/CPU targets need measurements on real desktops.
- Offline use is deliberately restricted to previously validated, unexpired sessions, with all files available; no unofficial accounts.
- Windows 7/8/8.1/XP/Vista are not supported by this modern build. No platform is claimed as officially supported before real testing.
