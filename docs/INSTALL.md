[← Spofy Trainer + Online](../README.md)

**English** / [Русский](INSTALL.ru.md) / [Français](INSTALL.fr.md) / [Español](INSTALL.es.md) / [Deutsch](INSTALL.de.md) / [Português](INSTALL.pt-BR.md) / [Italiano](INSTALL.it.md) / [Türkçe](INSTALL.tr.md) / [简体中文](INSTALL.zh-CN.md) / [繁體中文](INSTALL.zh-TW.md)

# Install Spofy for GTA 6 on Windows

> From v4.6.1, the Windows client includes a game map and catalog for GTA VI 1.0.2.1. Check integration in the main menu. Overlay-only mode cannot spawn vehicles or start co-op.
>
> `mods` / v4.5.0 → Both / v4.6.0+ → Both, Trainer, Online

Spofy is an unofficial GTA 6 trainer and online co-op mod for Grand Theft Auto VI. Use this guide to set up a private multiplayer session and invite friends with a short code.

**[Download the Windows x64 release](https://github.com/Makedonskiyy/Spofy/releases/latest)** Use Windows x64, your own game files and a separate runner. The game folder is read only during setup. The mod goes into the runner’s `mods` folder.

## Which package should I download?

**`Spofy-v…-Windows-x64.zip`** — For 2–5 friends, use the full Windows ZIP on every PC. Choose **Both** in the installer. One player hosts and the others join by code. No VPS is required.

- [`Spofy-Online-v…-Windows-x64.zip`](DEDICATED_SERVERS.md#1-windows-x64) — Online-only launcher and dedicated server for Windows.
- [`spofy-server`](HOSTING.md#dedicated-server) — Runs a persistent server with SQLite and Lua.
- [`spofy-relay`](RELAY_HOSTING.md) — Helps with room codes and forwards traffic when a direct connection fails.

[Linux VPS setup and checks](HOSTING.md) / Intel & AMD → `x86_64` / ARM64 → `aarch64`.

## Install with an agent

```text
Ask me to choose a stable release tag and edition (Both, Trainer or Online) using buttons or numbered choices.
Install Spofy using the guide below. Ask which runner and version I use, and for both paths. Ask before searching my PC, installing tools or compiling. Verify x64 DLL support.
https://raw.githubusercontent.com/Makedonskiyy/Spofy/main/skills/install-spofy/SKILL.md
```

[SKILL.md](../skills/install-spofy/SKILL.md) / [Install-Spofy.ps1](../skills/install-spofy/scripts/Install-Spofy.ps1)

## 1. Prepare your PC

Close the game and runner. Extract the full ZIP and run `Install-Spofy.cmd`. For the PowerShell method below, extract the source ZIP and open PowerShell 5.1+ in its root. Only local builds need Rust and Build Tools.

[ZIP](https://github.com/Makedonskiyy/Spofy/archive/refs/heads/main.zip) / [Rust](https://rustup.rs/) / [Visual Studio Build Tools](https://visualstudio.microsoft.com/visual-cpp-build-tools/)

```powershell
git clone https://github.com/Makedonskiyy/Spofy.git
cd Spofy
```

## 2. Replace both example paths

```powershell
$installer = '.\skills\install-spofy\scripts\Install-Spofy.ps1'
$setup = @{
    Edition   = 'Both'  # Both | Trainer | Online
    ReleaseTag = 'latest'  # latest | v4.6.1
    GameDir   = 'D:\Games\GTA VI\Game'
    RunnerDir = 'E:\Tools\VODKA'
}
```

`GameDir` contains `.rpf` files. `RunnerDir` contains `vodka.exe`. **Skip the next block for VODKA.** For a different runner, verify in its documentation or loader log that this version loads x64 DLLs from an existing `mods` subfolder. Only then substitute the actual executable filename below. If unsure, stop.

```powershell
$setup.RunnerExe = 'Other Runner.exe'
$setup.ConfirmModsSupport = $true
```

Preview the target. This checks paths and loader conflicts without downloading or installing. If it finds a DLL, identify its owner before backing up an old mod outside `mods`. Never remove an unrelated proxy.

```powershell
& $installer @setup -WhatIf
```

## 3. Install Trainer + Online

The installer verifies SHA-256. For future updates, choose Install in Spofy and restart the game.

```powershell
& $installer @setup
```

<details><summary>Optional local build</summary>

Close the game and runner. Install stable Rust 1.88+ for `x86_64-pc-windows-msvc`, MSVC x64 and Windows SDK via the C++ desktop workload. Extract the source ZIP outside both folders or clone with Git. Open Developer PowerShell for VS at the root next to `Cargo.toml`.

```powershell
$setup.Remove('ReleaseTag')
& $installer @setup -BuildFromSource
```

</details>

## 4. Compare the hash with the installer output

```powershell
Get-FileHash -LiteralPath (Join-Path $setup.RunnerDir 'mods\Spofy.dll') -Algorithm SHA256
```

Start the game through the runner. Press **F7** or **RB/R1 + D-pad down**. Under **Online → Play**, host a private session and share the code. Your friend selects **Join by Code** with the same build. Check `mods\Spofy\spofy_proxy.log` if the menu does not open.

On main, open Online directly with **F5** or hold **RB/R1** and press **D-pad right**.

**Update or remove.** Close both programs and move `mods\Spofy.dll` outside the runner. Keep `Spofy` for settings and translations. To update, repeat setup from the newer revision.

> [!WARNING]
> If antivirus blocks a file, stop, check protection history and verify the source. Keep protection enabled.

---

Independent, unofficial project. No affiliation with Rockstar Games or Take-Two Interactive. [MIT](../LICENSE)
