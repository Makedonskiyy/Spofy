<div align="center">

[English](docs/INSTALL.md) / [Русский](docs/INSTALL.ru.md) / [Français](docs/INSTALL.fr.md) / [Español](docs/INSTALL.es.md) / [Deutsch](docs/INSTALL.de.md) / [Português](docs/INSTALL.pt-BR.md) / [Italiano](docs/INSTALL.it.md) / [Türkçe](docs/INSTALL.tr.md) / [简体中文](docs/INSTALL.zh-CN.md) / [繁體中文](docs/INSTALL.zh-TW.md)

<img src="docs/screenshots/spofy_trainer.png" width="100%" alt="Spofy Trainer + Online for Grand Theft Auto VI">

# Spofy Trainer + Online for GTA 6

[![Rust 1.88+](https://img.shields.io/badge/Rust-1.88%2B-1878ed?style=flat-square&logo=rust&logoColor=white&labelColor=111827)](Cargo.toml)
![Windows x64](https://img.shields.io/badge/Windows-x64-1878ed?style=flat-square&labelColor=111827)
![DirectX 12](https://img.shields.io/badge/DirectX-12-1878ed?style=flat-square&labelColor=111827)
[![Languages](https://img.shields.io/badge/Languages-10-1878ed?style=flat-square&labelColor=111827)](config/languages)
[![MIT license](https://img.shields.io/badge/License-MIT-1878ed?style=flat-square&labelColor=111827)](LICENSE)

Spofy is a **GTA 6 co-op mod and trainer** for Windows. Start a private session, send a friend a short code and meet in the same part of the world. For a group of two to five, one player can host from their PC.

**[Download for Windows](https://github.com/Makedonskiyy/Spofy/releases/latest)** &nbsp; / &nbsp; [Spofy Docs](https://makedonskiyy.github.io/Spofy-Docs/) &nbsp; / &nbsp; [Project board](https://github.com/users/Makedonskiyy/projects/3) &nbsp; / &nbsp; [Report a problem](https://github.com/Makedonskiyy/Spofy/issues)

</div>

## 🎮 Play with friends

1. Download the same **Spofy-v…-Windows-x64.zip** on each PC. Close the game and runner, extract the archive and run `Install-Spofy.cmd`. Choose **Both** for the trainer and co-op, or **Online** for co-op alone.
2. Launch the game through your runner. Press **F7** or hold **RB/R1** and press **D-pad down**. Open **Online → Play**.
3. **Host** — choose **Host Free Roam**, leave **Public Lobby** off and share the invite privately. **Guest** — choose **Join by Code**, paste the code and enter the password if asked.

You need a compatible x64 runner with mod support and a supported game build. The Windows package includes integration data for GTA VI 1.0.2.1. If only the overlay loads, spawning and co-op are unavailable. [Check your setup](docs/INSTALL.md).

![Spofy Online session options](docs/screenshots/spofy-play-en.png)

| Join by code | Player list |
| --- | --- |
| [![Enter a private invite](docs/screenshots/spofy-code-en.png)](docs/screenshots/spofy-code-en.png) | [![Check a player’s ping](docs/screenshots/spofy-player-en.png)](docs/screenshots/spofy-player-en.png) |

<sub>Menu previews use sample data. The code shown here is an example.</sub>

The code helps players find each other. Spofy tries a direct connection and can use a relay when the network requires it. Open **Online → Network** to check the route and ping. Story co-op is experimental. Keep a backup of your saves.

## 🧪 Try co-op on one PC

**Available in source builds from main.** The current release may have different controls. Press **F5** or hold **RB/R1** and press **D-pad right** to open Online directly.

1. Load a save, stand on a clear, flat street and leave any active session.
2. Choose **Play → Solo co-op test**. A simulated player moves around your starting point. With a vehicle available, the player switches between running and driving every 12 seconds.
3. Select **Pause packets for 4 s**. Watch the status on that row, then check whether the player moves again. Choose **Stop solo test** to leave.

The session runs on this PC over local UDP. Your game creates the remote character and checks the driving seat. This checks one game instance. To measure internet latency or see what a friend sees on their screen, use two PCs.

## Trainer controls

| What you want to do | Where to go |
| --- | --- |
| Spawn a car and see its preview | **Vehicle → Spawner** |
| Choose a weapon | **Weapon Locker** |
| Move objects | **F9** opens the editor. Drag with the left mouse button, adjust distance with **Alt + wheel** and right-click for properties. |
| Fly freely | **Camera → Noclip Flight** |
| Check for updates | **Settings → About** or **Online → Network** |

Select **Trainer** during installation if you only play offline. The trainer and Both editions include vehicle previews. Additional catalogs and item previews in main may differ from the published ZIP. [Controls and display settings](docs/trainer-ui.md).

## Installation and updates

Use the [Windows setup guide](docs/INSTALL.md) for custom runner paths and manual installation. You can also give this prompt to an agent with access to your PC.

```text
Install Spofy using the guide at
https://raw.githubusercontent.com/Makedonskiyy/Spofy/main/skills/install-spofy/SKILL.md
Show me the stable release versions and ask me to choose Both, Trainer or Online.
Ask which runner I use and where it and the game are installed.
Ask permission before searching my PC. Check that the runner supports mods.
```

Spofy checks for updates when the runner loads the mod. Choose **Install**, then restart the game. You can enable automatic installation in settings. If a prompt is missing, close the game and install the latest ZIP manually. Back up `mods\Spofy` before replacing files.

<details>
<summary><strong>Optional servers and Linux packages</strong></summary>

| Package | Use |
| --- | --- |
| [Windows launcher](docs/DEDICATED_SERVERS.md) | Browse dedicated servers with the separate Spofy Online ZIP. |
| [Dedicated server](docs/HOSTING.md#dedicated-server) | Run a persistent world with `spofy-server`. |
| [Relay](docs/RELAY_HOSTING.md) | Provide room lookup and packet forwarding with `spofy-relay`. |

For Linux, choose **x86_64** for Intel or AMD and **aarch64** for ARM64. The game client runs on Windows.

</details>

## Troubleshooting

| Symptom | First check |
| --- | --- |
| Menu stays closed | Check your runner’s `mods` folder, `open_key` in `spofyConfig.ini` and the load path in `spofy_proxy.log`. |
| Joining stops before travel | On main, the protocol and Spofy release must match. Use the same build and a fresh code. |
| Waiting for a character or seat | Let both games finish loading. Try joining while both players are on foot in an open area. |
| Movement stutters | Compare ping with frame times on both PCs. Check `mods\Spofy\spofy_diagnostics.log`. Remove IP addresses, codes, passwords and personal paths before sharing logs. |

[Connection guide](docs/MULTIPLAYER.md) / [Performance notes](docs/coop-performance.md) / [Documentation source](https://github.com/Makedonskiyy/Spofy-Docs)

<details>
<summary><strong>Building from source</strong></summary>

Spofy is written in Rust. For a Windows source build, run `./scripts/prepare-vehicle-art.ps1` before Cargo. Pass `-Archive <path>` to use an existing local archive. Release builds prepare the previews automatically.

</details>

<details>
<summary><strong>Verify a download with GitHub CLI</strong></summary>

For releases **after v4.5.0**, GitHub records the source commit, tag and build workflow for the release assets, including `SHA256SUMS.txt`, and the Windows DLLs and EXEs inside the ZIPs. See [Spofy attestations](https://github.com/Makedonskiyy/Spofy/attestations).

Install [GitHub CLI](https://cli.github.com/), sign in with `gh auth login`, and open a terminal in your download folder. Replace both occurrences of `vX.Y.Z` with the release tag.

```sh
gh attestation verify Spofy-vX.Y.Z-Windows-x64.zip --repo Makedonskiyy/Spofy --signer-workflow Makedonskiyy/Spofy/.github/workflows/release.yml --source-ref refs/tags/vX.Y.Z
```

You can also pass a path to an extracted file such as `bins/both/Spofy.dll`. If verification fails, check the tag and download source before installing. This check confirms build provenance. Windows Authenticode and antivirus checks are separate.

</details>

<details>
<summary><strong>Maintainers / Publish a release from GitHub</strong></summary>

1. Push changes to `main`. Wait for both [CI checks](https://github.com/Makedonskiyy/Spofy/actions/workflows/ci.yml) to pass on that exact commit.
2. To rehearse, open [Release](https://github.com/Makedonskiyy/Spofy/actions/workflows/release.yml), select **Run workflow** on `main` and inspect the **verified** artifact. Manual runs cannot publish.
3. To publish, create and push a new stable tag `vMAJOR.MINOR.PATCH` pointing to the tested commit. Use a higher version than Latest. Only do this when you intend to publish. With GitHub CLI in a browser-based shell, replace both placeholders:

```bash
gh api --method POST repos/Makedonskiyy/Spofy/git/refs \
  -f ref='refs/tags/vMAJOR.MINOR.PATCH' -f sha='FULL_TESTED_COMMIT_SHA'
```

The tag is the release version. Actions stamps the Rust packages and installer in disposable checkouts. Source archives retain the development version. Tag builds reuse the successful main CI run. The separate ZIP test exercises the actual updater once for all five DLLs. Windows components and both Linux architectures build concurrently, subject to runner availability.

4. Verify the **Release** summary and [Latest](https://github.com/Makedonskiyy/Spofy/releases/latest). Expect two Windows ZIPs, four Linux tarballs, four Linux executables and `SHA256SUMS.txt`. Temporary build artifacts expire after one day. Published downloads stay on GitHub.

If CI fails, fix the problem on main first. A failed build before publication can be retried on the same tag. If publication has started, inspect Releases for a draft or an already published version before retrying. Never move a published tag or replace its binaries. Ship a higher patch version instead.

</details>

## Project and rights

Spofy Trainer + Online is an independent, unofficial community project. It is not affiliated with, sponsored by, endorsed by or approved by Rockstar Games or Take-Two Interactive. Grand Theft Auto and related names and marks belong to their respective owners. Spofy claims no rights to the game or its assets and is not intended to infringe anyone’s intellectual property. The game and runner are distributed separately.

[MIT license](LICENSE) / [Source and asset credits](docs/SOURCES.md)

---

<div align="center">

### Spofy on GitHub

[![GitHub stars](https://img.shields.io/github/stars/Makedonskiyy/Spofy?style=for-the-badge&logo=github&logoColor=white&label=Stars&labelColor=111827&color=1878ed)](https://github.com/Makedonskiyy/Spofy/stargazers)
[![Total downloads of release files](https://raw.githubusercontent.com/Makedonskiyy/Spofy/codex/stats/downloads.svg)](https://github.com/Makedonskiyy/Spofy/releases)

<sub>Downloads count individual files across all releases, including updates and checksums. The badge shows the last successful count, refreshed every six hours.</sub>

</div>
