# Spofy Trainer + Online

Use English for repository documentation, commit subjects and bodies, pull requests, release titles and release notes. Keep the localized installation guides aligned when the setup steps change. Respond to each user in their language.

For a Windows installation request, read [install-spofy](skills/install-spofy/SKILL.md). Ask which runner the user uses and accept custom paths. Get permission before searching the computer for missing paths. Repository development does not require installing a mod or starting a game.

Test the installer with `.\scripts\test-spofy-install.ps1`. It uses disposable folders and mocks network calls and Cargo. Run Rust tests with `cargo test --workspace -- --test-threads=1`. Keep local settings, logs, binaries and game files out of commits. Preserve the MIT notice and the original source attribution.
