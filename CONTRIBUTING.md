# Contributing

1. Fork the repository and create a feature branch.
2. Keep changes small, maintain bilingual UI labels, and add focused tests for behavior.
3. Format with `cargo fmt --all`, test with `cargo test --workspace --locked`, and check the release build.
4. Describe what was changed, the system tested, any performance impact, and known limitations in your pull request.
5. Never include a real account token, secret, personal path, proprietary Minecraft asset, or game jar. Test with synthetic fixtures or locally downloaded official files that remain outside Git.
6. Compatibility reports should include OS version, CPU architecture, Java major, Minecraft version, backend, and sanitized diagnostics. Do not include an authentication command line.

The project accepts improvements to vanilla installation, accessibility, localization, reliability, and resource usage. Large web stacks, intrusive features, unofficial authentication, and mod managers are out of scope.
