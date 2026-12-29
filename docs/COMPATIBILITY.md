# Compatibility

This document distinguishes build targets from tested operating systems. Initial CI targets are not claims of functional support.

| Platform | Status in 0.1.1 Pre-Alpha |
|---|---|
| Windows 10/11 x64 | CI candidate; requires end-to-end testing |
| Linux x86-64 | Local Rust compilation; requires desktop/game testing |
| Linux ARM64 | Native CI candidate; many older Minecraft versions lack ARM64 natives |
| Linux x86 | Candidate only; needs a suitable toolchain, dependencies, and available 32-bit Java/native libraries |
| macOS Intel / Apple Silicon | Native CI candidates; unsigned binary, game testing needed |
| Windows 7 SP1 / 8 / 8.1 | Not supported by this build; separate legacy work and validation required |
| Windows XP SP3 / Vista | Not supported; feasibility research only |

Iced uses Tiny-Skia CPU rendering instead of requiring a modern GPU. A supported OS window system, font stack, and system libraries are still required. Minecraft itself has separate OpenGL and Java requirements.

## Legacy Windows research

The ordinary modern Rust Windows target is not a Windows XP/Vista compatibility solution. Rust documents separate tier-3 Windows 7 targets that require custom-built standard libraries/toolchains; the project would also have to validate GUI/windowing, TLS, OS credential storage, Java, and Microsoft account authentication independently. A compiler target alone cannot demonstrate compatibility. XP/Vista would require a substantial independent legacy backend/toolchain effort, and modern TLS and authentication are not realistically guaranteed on unpatched systems. Do not disable certificate checks or sign-in/ownership checks to accommodate an old OS.

References:
- [Rust Windows 7 MSVC tier-3 targets](https://doc.rust-lang.org/rustc/platform-support/win7-windows-msvc.html)
- [Rust platform support](https://doc.rust-lang.org/rustc/platform-support.html)
- [GitHub-hosted runner labels](https://docs.github.com/en/actions/reference/runners/github-hosted-runners)
- [Microsoft device code flow](https://learn.microsoft.com/en-us/entra/identity-platform/v2-oauth2-device-code)

Future legacy builds should preserve the same Rust core API but separately validate the platform-specific renderer, system integration, TLS and credentials; only announce them after real OS tests.

## Minecraft

The resolver understands modern argument objects and legacy minecraftArguments. The manifest includes Release, Snapshot, Old Beta, Old Alpha. Inclusion in the version list does not imply the old game can run on current hardware or that each version is already validated. Some legacy Maven artifacts or platform natives may be unavailable; report those errors clearly. ARM64 and x86 availability vary by Minecraft and Java version. Auto Java uses official Eclipse Temurin package metadata; if a platform has no matching runtime, select a manually installed compatible Java in Settings.
