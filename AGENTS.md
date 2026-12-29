# Agent instructions — Click & Play

- Click & Play is an independent Vanilla launcher. Do not copy Nexolite code or add mod managers, web UI, ads, telemetry, or unofficial account bypasses.
- Use Rust; keep the core independent of the UI. Prefer small, direct functions and event-driven UI.
- Preserve the MIT project license and third-party dependency licenses.
- Never commit tokens, passwords, private keys, real session data, Minecraft binaries, or user worlds. Public Microsoft client ID is configuration, not secret; do not borrow other apps' IDs.
- Respect verified ownership and account/family permissions. Keep HTTPS and checksums for all executable downloads.
- Default to separate game directories, share assets/libraries/Java, and never delete or migrate user data implicitly.
- Check `cargo fmt --all -- --check`, `cargo test --workspace --locked` and `cargo build --release --locked -p click-play` for relevant changes. Do not repeat checks unnecessarily.
- Update CHANGELOG and DEVELOPMENT_STATUS with real results. Never claim OS support or a successful game launch without evidence.
