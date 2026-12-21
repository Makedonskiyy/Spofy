<div align="center">

[English](docs/INSTALL.md) / [Русский](docs/INSTALL.ru.md) / [Français](docs/INSTALL.fr.md) / [Español](docs/INSTALL.es.md) / [Deutsch](docs/INSTALL.de.md) / [Português](docs/INSTALL.pt-BR.md) / [Italiano](docs/INSTALL.it.md) / [Türkçe](docs/INSTALL.tr.md) / [简体中文](docs/INSTALL.zh-CN.md) / [繁體中文](docs/INSTALL.zh-TW.md)

<img src="docs/screenshots/spofy_trainer.png" width="100%" alt="Spofy Trainer + Online for Grand Theft Auto VI">

# Spofy Trainer + Online for GTA 6

[![Rust 1.88+](https://img.shields.io/badge/Rust-1.88%2B-1878ed?style=flat-square&logo=rust&logoColor=white&labelColor=111827)](Cargo.toml)
![Windows x64](https://img.shields.io/badge/Windows-x64-1878ed?style=flat-square&labelColor=111827)
![DirectX 12](https://img.shields.io/badge/DirectX-12-1878ed?style=flat-square&labelColor=111827)
[![Languages](https://img.shields.io/badge/Languages-10-1878ed?style=flat-square&labelColor=111827)](config/languages)
[![MIT license](https://img.shields.io/badge/License-MIT-1878ed?style=flat-square&labelColor=111827)](LICENSE)

Spofy is an unofficial **GTA 6 trainer and online co-op mod** for Grand Theft Auto VI on Windows. Create a private multiplayer lobby, invite friends by code and explore the world together.

> **Compatibility** — Windows clients from v4.6.1 include the address map and names catalog from [Menyoo DX12 v4.3.2](https://github.com/joeplenty/menyoo-dx12/releases/tag/v4.3.2) for GTA VI 1.0.2.1. Check integration in the main menu. Overlay-only mode cannot spawn vehicles or run co-op.

**Item previews** — Trainer and Both include [studio images by afkarxyz for Menyoo](https://github.com/joeplenty/menyoo-dx12/pull/170) for all 327 vehicle IDs. Builds from main also include 113 weapon and inventory entries. Highlight a model in **Vehicle → Spawner** or select an item in **Weapon Locker**. No separate download is needed. If previews were disabled in an older config, enable **Settings → Show Item Preview PNGs**. [GTABase](https://www.gtabase.com/gta-6/vehicles/) ratings and prices appear for verified base vehicles only. Speed is a score out of 10.

**Catalogs on main after v4.6.2** — Open **Vehicle → Spawner → Police** for 42 police configurations, or **Weapon Locker → Unique Variants** for named weapons. **Object Spooner** searches all 4,760 bundled props plus live entries across pages. These catalogs use [Kerosene data](https://github.com/ACDevkit/Kerosene/tree/0fc654d9e759595af89479eea26faaaafe138d46/data) under MIT. Variants can share a base preview. Missing artwork never hides an item. The game must support the selected model and preset.

For source builds, run `./scripts/prepare-vehicle-art.ps1` before Cargo. Pass `-Archive <path>` to use a local copy of the original archive. Release CI and the Windows packaging scripts do this automatically.

**Object editor** — Press **F9** by default. Hold the left mouse button to move an object, use **Alt + wheel** to change its distance and right-click for properties. Character flight is a separate **Camera → Noclip Flight** option with no default toggle key.

**[Spofy Docs](https://makedonskiyy.github.io/Spofy-Docs/)** &nbsp; / &nbsp; **[Installation guide](docs/INSTALL.md)** &nbsp; / &nbsp; [Play online with friends](#how-to-play-gta-6-online-with-friends) &nbsp; / &nbsp; [Troubleshooting](#troubleshooting) &nbsp; / &nbsp; [Issues](https://github.com/Makedonskiyy/Spofy/issues)

</div>

## Installation

**[Get the latest release](https://github.com/Makedonskiyy/Spofy/releases/latest)** / [Windows setup](docs/INSTALL.md) / [Hosting on a VPS](docs/HOSTING.md)

For a private game with two to five friends, install the full client on every PC. One player hosts, the others join by code. You can use the built-in relay directory without renting a server.

| I want to… | Download from Assets | Start here |
| --- | --- | --- |
| Play on Windows x64 | `Spofy-v…-Windows-x64.zip` | [Install Trainer, Online or Both](docs/INSTALL.md) |
| Browse dedicated servers or host on Windows | `Spofy-Online-v…-Windows-x64.zip` | [Standalone launcher](docs/DEDICATED_SERVERS.md) |
| Run a permanent server on Linux | `spofy-server-v…-linux-…-musl.tar.gz` | [Server, saves and Lua](docs/HOSTING.md#dedicated-server) |
| Run my own connection service | `spofy-relay-v…-linux-…-musl.tar.gz` or the full Windows ZIP | [Relay and room codes](docs/RELAY_HOSTING.md) |

Choose **x86_64** for Intel/AMD or **aarch64** for ARM64 on Linux. Bare Linux binaries are for scripted deployment. Source archives are for developers. The version number is shared across packages.

<details>
<summary><strong>Verify a download with GitHub CLI</strong></summary>

For releases **after v4.5.0**, GitHub records the source commit, tag and build workflow for the release assets, including `SHA256SUMS.txt`, and the Windows DLLs and EXEs inside the ZIPs. See [Spofy attestations](https://github.com/Makedonskiyy/Spofy/attestations).

Install [GitHub CLI](https://cli.github.com/), sign in with `gh auth login`, and open a terminal in your download folder. Replace both occurrences of `vX.Y.Z` with the release tag.

```sh
gh attestation verify Spofy-vX.Y.Z-Windows-x64.zip --repo Makedonskiyy/Spofy --signer-workflow Makedonskiyy/Spofy/.github/workflows/release.yml --source-ref refs/tags/vX.Y.Z
```

You can also pass a path to an extracted file such as `bins/both/Spofy.dll`. If verification fails, check the tag and download source before installing. This check confirms build provenance. Windows Authenticode and antivirus checks are separate.

</details>

### Install with an AI agent

Paste this into an agent that has access to your PC. You can enter custom paths or let the agent search locations you approve.

```text
Install Spofy Trainer + Online using this guide:
https://raw.githubusercontent.com/Makedonskiyy/Spofy/main/skills/install-spofy/SKILL.md
Offer actual stable release tags and ask me to choose Both, Trainer or Online.
Use an interactive choice menu or numbered CLI prompts. Explain overlay-only limitations.
Ask which runner I use and where it and the game are installed.
Ask permission before searching my PC. Verify DLL support in mods.
If no release is available, ask before installing tools or building locally.
```

Already installed the skill? Use `$install-spofy`. You can also review the [agent instructions](skills/install-spofy/SKILL.md) and [PowerShell installer](skills/install-spofy/scripts/Install-Spofy.ps1).

### Install manually

1. Close the game and runner. Locate the game data folder with `.rpf` files and the folder containing the runner executable.
2. Follow the [Windows setup guide](docs/INSTALL.md) to check your paths with `-WhatIf`. VODKA can be installed anywhere outside the game directory. Other runners need verified support for loading x64 DLLs from `mods`.
3. Extract the full release and run `Install-Spofy.cmd`, or use the verified PowerShell installer. Open the menu with <kbd>F7</kbd> or <kbd>RB / R1</kbd> + <kbd>D-pad ↓</kbd> unless you changed your bindings.

Choose **Install** to update the active client DLL, then restart the game. **Skip** keeps the current version. Use the manual download for the launcher, server or relay.

**In builds from main after v4.6.2**, Spofy checks in the background when the runner initializes the mod. The welcome card is off by default. Available updates still appear when the game can display the prompt. While up to date, Spofy checks again every 15 minutes. If the GitHub API is unavailable, Spofy tries the stable release checksum file. A failed check is retried after one minute. Open **Settings → About** or **Online → Network** to check manually or enable **Install updates automatically** (off by default). Automatic installation verifies the download and preserves your edition. Restart the game to load the new version. If an older client misses the prompt, install the latest published ZIP manually with the game closed.

## How to play GTA 6 online with friends

In current main builds with Online, press **F5** or hold **RB/R1** and press **D-pad right** to open Online directly. Repeat to close it. The trainer shortcut still works.

Install the same Spofy build on each PC. For a private game, one player hosts the session. You can [run a dedicated server](docs/DEDICATED_SERVERS.md) if you want a persistent world.

**When is the world ready?** In player-hosted sessions with both players on the latest main build, the guest waits for the area to load and checks the host character and occupied vehicle in the game. The host checks the guest on its own game thread and sends a confirmation. This synchronizes the nearby world without replacing either player's save. Ambient traffic can continue loading after entry.

If you disable automatic travel and join far away, characters appear when you get close. Player-hosted sessions check the protocol and release version before travel. Use the same build on both PCs. Dedicated servers retain their separate admission flow. If entry stalls, note the last loading step and collect diagnostics from both PCs.

**What does the invite code do?** It finds the host through a session lookup service. You can share the code without sending friends your IP address. Keep the code and password private.

![Spofy Online lobby settings for GTA VI Story Co-Op and Free Roam](docs/screenshots/spofy-play-en.png)

| Host | Guest |
| --- | --- |
| Open **Online → Play**, set your lobby name and party size, then choose **Host Story Co-Op** or **Host Free Roam**. Keep **Public Lobby** off for a private session. | Open **Play → Join by Code**, paste the invitation with <kbd>Ctrl</kbd> + <kbd>V</kbd> and enter the password if prompted. |

| Join by code | Player status |
| --- | --- |
| [![Join a private Spofy lobby by invite code](docs/screenshots/spofy-code-en.png)](docs/screenshots/spofy-code-en.png) | [![Check ping and choose a story partner](docs/screenshots/spofy-player-en.png)](docs/screenshots/spofy-player-en.png) |

*These previews use the menu renderer at 1920 × 1080 with sample data. The example code is not a live invitation.*

## Upgrading from Menyoo

Close the game and runner. Move the old trainer DLL outside the runner before installing `mods\Spofy.dll`. Keep the old `menyooStuff` folder as a backup.

The bundled installer imports missing settings, keybinds, favourites, teleports, saved outfits and startup preferences from `mods\menyooStuff`. Existing Spofy files take priority. For a manual upgrade, Spofy can read a neighbouring `menyooStuff\menyooConfig.ini`. New saves go to `Spofy\spofyConfig.ini`. Copy any custom previews, headers and vehicle saves separately. Review plugins and scripts before enabling them again.

Server operators should keep their existing `server.toml` and `db_path`. Fresh servers default to `data/spofy_server.db`. See the [trainer UI notes](docs/trainer-ui.md) for display settings, diagnostics and the offline preview.

## Troubleshooting

For more detail, see [connection options](docs/MULTIPLAYER.md) and [co-op performance diagnostics](docs/coop-performance.md).

| Problem | First check |
| --- | --- |
| The menu stays closed | Check the active runner's `mods` folder, `open_key` in `spofyConfig.ini` and the load path in `spofy_proxy.log`. |
| A code fails to resolve | Check both client revisions, the code and the host's network status. Short codes depend on a reachable session lookup service. |
| Movement stutters | Compare the player's ping with frame times in `mods\Spofy\spofy_diagnostics.log`. Include the runner version, commit and reproduction steps in a report. Redact personal paths, IPs, codes and passwords. |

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

Based on [Menyoo DX12](https://github.com/joeplenty/menyoo-dx12) under the [MIT license](LICENSE). The [earlier development history](https://github.com/Makedonskiyy/Spofy/tree/history) is preserved. [Inter](assets/fonts/Inter-OFL.txt) is bundled with the project.

---

<div align="center">

### Spofy on GitHub

[![GitHub stars](https://img.shields.io/github/stars/Makedonskiyy/Spofy?style=for-the-badge&logo=github&logoColor=white&label=Stars&labelColor=111827&color=1878ed)](https://github.com/Makedonskiyy/Spofy/stargazers)
[![Total downloads of release files](https://raw.githubusercontent.com/Makedonskiyy/Spofy/codex/stats/downloads.svg)](https://github.com/Makedonskiyy/Spofy/releases)

<sub>Downloads count individual files across all releases, including updates and checksums. The badge shows the last successful count, refreshed every six hours.</sub>

</div>
