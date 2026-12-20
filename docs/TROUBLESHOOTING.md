# Troubleshooting Guide

This guide covers common setup, mod-coexistence, controller, and Co-Op networking fixes across all Windows DirectX 12 games and runners.

## 1. OptiScaler, ReShade & DLSS 5 Coexistence

Spofy works cleanly alongside OptiScaler, ReShade, DLSS 5, camera mods, and other `dxgi.dll` overlays:

### OptiScaler, Streamline FG, ReShade & DLSS 5 — All 4 Verified Coexistence Modes
> **Important:** OptiScaler ONLY activates under its 9 supported filenames (`dxgi.dll`, `OptiScaler.dll`, `OptiScaler.asi`, `d3d12.dll`, `version.dll`, `winmm.dll`, `dbghelp.dll`, `winhttp.dll`, `wininet.dll`), and Streamline Frame Generation requires OptiScaler to stay named **`dxgi.dll`**. **Never** rename OptiScaler to `dxgi_chain.dll` or `dxgi_optiscaler.dll`!

1. **Recommended — `version.dll` Proxy Mode (Zero `dxgi.dll` Touch — Best for OptiScaler + Streamline FG / ReShade / DLSS 5):** Leave OptiScaler, ReShade, or DLSS 5 untouched as `dxgi.dll`, then run **`Install-Spofy.cmd`** and pick **`[1] Install Spofy as 'version.dll'`** (or pass `-ProxyName version` on the CLI). Spofy exports all 17 Windows `System32\version.dll` APIs, uses zero-alloc/zero-TLS `DllMain` with deferred loader-lock IAT hooking and `WARP` + `System32\d3d12.dll` inner-swapchain unwrapping to coexist cleanly with OptiScaler, auto-updates via NTFS hot-swap, and verifies its binary marker on uninstall so non-Spofy `version.dll` and coexisting `dxgi.dll` files are never touched! *(If you ever need to bypass background late-attach probing, set `MENYOO_DX12_DISABLE_LATE_ATTACH=1`.)*
2. **Side-by-Side `OptiScaler.dll` (Drop-In `dxgi.dll` Mode):** Pick **`[2] Install Spofy as 'dxgi.dll'`** — the installer renames OptiScaler to **`OptiScaler.dll`** beside Spofy's `dxgi.dll` (and auto-heals any legacy `dxgi_chain.dll` / `dxgi_optiscaler.dll` OptiScaler file on upgrade!), and Spofy auto-loads `OptiScaler.dll` (or `OptiScaler.asi`) on startup. `Uninstall-Spofy.cmd` restores `OptiScaler.dll` back to `dxgi.dll`. *(Even 3-way `Spofy dxgi.dll + ReShade dxgi_chain.dll + OptiScaler.dll` works side by side!)*
3. **Alternative System Proxy:** Keep Spofy as `dxgi.dll` and rename OptiScaler to **`d3d12.dll`**, **`winmm.dll`**, **`dbghelp.dll`**, **`winhttp.dll`**, or **`wininet.dll`**.
4. **OptiScaler Primary (`dxgi.dll`) + `mods\` Folder:** Keep OptiScaler as `dxgi.dll` and place Spofy as **`mods\Spofy.dll`**, **`dxgi-original.dll`**, or **`plugins\dxgi.dll`** (with `Spofy\` in the runner root folder).

### ReShade & Other `dxgi.dll` Mods — Automatic `dxgi_chain.dll` Chaining
1. Install **ReShade** (or your camera/other `dxgi.dll` mod) first so its `dxgi.dll` sits next to your DirectX 12 `.exe`.
2. Run **`Install-Spofy.cmd`** -> **`[1]`** (Trainer), **`[2]`** (Online Co-Op), or **`[3]`** (Both) and select that same `.exe` folder.
3. The installer detects ReShade automatically, preserves it as **`dxgi_chain.dll`**, and places Spofy as `dxgi.dll`. Spofy chain-loads `dxgi_chain.dll` on startup, and `Uninstall-Spofy.cmd` restores your original `dxgi.dll`.
4. **Installed ReShade *after* Spofy?** Rename ReShade's `dxgi.dll` to **`dxgi_chain.dll`**, or simply re-run **`Install-Spofy.cmd`** and let the installer chain it for you.

### `mods\` Folder Mode (Zero `dxgi.dll` Touching)
If your DirectX 12 runner supports loading native `.dll` mods from a `mods\` folder:
1. Leave OptiScaler, ReShade, or DLSS 5 untouched as `dxgi.dll`.
2. Copy and rename Spofy's `dxgi.dll` to **`mods\menyoo.dll`** (or **`mods\Spofy.dll`**).
3. Place **`Spofy\`** either inside `mods\` or in the parent runner folder.
4. Confirm third-party mods are enabled in your runner's settings. Spofy hooks DXGI automatically (including mid-game late-attach discovery) without replacing `dxgi.dll`.

## 2. 16:9 In-Game Map Misalignment (`ultrawide\dxgi.dll` — Issue `#23`)

Some runners bundle a **dormant** `ultrawide\dxgi.dll` inside a subfolder even on standard `16:9` displays. Chaining an ultrawide DLL into `dxgi_chain.dll` on a `16:9` monitor (`aspect < 2.0`) shifts or misaligns in-game map icons and pause screens.

- **Automatic Protection:** `Install-Spofy.cmd` checks your primary screen aspect ratio and **never** recommends chaining a dormant `ultrawide\dxgi.dll` on `16:9` monitors (offering only to disable it to `ultrawide\dxgi.dll.disabled` or leave it untouched).
- **Already Chained on an Older Version?** Re-run **`Install-Spofy.cmd`** to auto-unchain it, or manually move `dxgi_chain.dll` to `ultrawide\dxgi.dll.disabled` and delete `Spofy\.spofy_chained_from_ultrawide`.

## 3. Keyboard-Only Mode & Controller Hot-Plug Issues (Issue `#60`)

As of `v4.1.0`, `controller_support = true` heap-corruption (`0xC0000374`) crashes under XInput/HID controllers are fixed (XInput ordinal ABI fix, zero synchronous HID calls on overlapped handles, LFH-safe `OVERLAPPED` cleanup, and zero dynamic `kernel32` file I/O hooking). If you still prefer pure keyboard and mouse — or want to isolate a third-party controller driver — you can disable Spofy's controller hooks completely:

- **Before Launching (`Spofy\spofyConfig.ini`):**
  ```ini
  [controls]
  controller_support = false
  ```
- **In-Game:** Toggle **Settings -> Controls -> Controller Support (Restart)** OFF and restart your game/runner.
- When `controller_support = false`, Spofy skips installing all XInput/HID controller hooks and polling threads completely (`controller_support=false (keyboard-only)` appears in `Spofy\spofy_proxy.log`).
- **Keep Triggers / Sticks Active While Menu Is Open:** Enable **Settings -> Controls -> Controller Passthrough While Open** (`controller_passthrough_while_open = true`) to keep driving/aiming controls passing through while navigating the menu with D-Pad / A / B.

## 4. Co-Op Quick-Join, Zero-Config Hosting & Firewall

- **Zero External Tunnels Needed:** Open **`Main Menu -> Online`** and click **`Host Session`** — Spofy automatically runs the 4-tier waterfall (Official Public Relays **US-West `147.224.15.4:27019`** & **EU-Central Frankfurt `130.61.47.123:27019`**, both with Alt STUN `:27020`, picking the lowest-ping region automatically, plus UPnP IGD, NAT-PMP, Global IPv6, and per-NIC `MYCB` v2 LAN beacons) and copies your 6-character invite code automatically. Friends click **`Join by Code`** (with instant clipboard auto-peek) or join in 1 click from **`Public & LAN Lobbies`**.
- **Windows Defender Firewall:** `Install-Spofy.cmd` automatically configures the **`Spofy Co-Op UDP`** inbound rule (`UDP 7788,27016-27020`, `Private` & `Domain` profiles) in `Online` / `Both` modes when elevated (or run **`Install-Spofy.cmd`** -> **`[5]`** anytime; removed automatically on uninstall). If connections time out, verify your antivirus or router firewall allows outbound UDP on port **`27019`** (or your custom relay port). See [Multiplayer Guide](MULTIPLAYER.md) and [Relay Hosting Guide](RELAY_HOSTING.md).

## 5. Menu Doesn't Open, Missing `dxgi.dll` or Missing Catalog Names

1. **Ran Inside `.zip`:** Right-click the Release `.zip` -> **Extract All** first; never double-click `Install-Spofy.cmd` inside Windows Explorer's `.zip` preview.
2. **Windows Defender / Antivirus Quarantine:** If `Spofy\` exists next to `Install-Spofy.cmd` but `dxgi.dll` vanished, open **Windows Security -> Virus & threat protection -> Protection history -> Restore `dxgi.dll`** (or add a folder exclusion and re-extract).
3. **Updated Your DX12 Runner:** Auto-updaters often replace or clear `dxgi.dll`. Re-run **`Install-Spofy.cmd`** after any runner update.
4. **Check `Spofy\spofy_proxy.log`:**
   - File missing -> `dxgi.dll` is in the wrong folder (must sit next to your Windows DirectX 12 `.exe`, NOT raw game-data files or a `*launcher.exe` GUI wrapper).
   - `SwapChain Present active` -> Spofy loaded cleanly; press **`F7`** (`Fn+F7` on laptops) or change `open_key` under `[settings]` in `Spofy\spofyConfig.ini`.
   - Need advanced memory/attach diagnostics in-game? Set `developer_mode = true` under `[general]` in `Spofy\spofyConfig.ini` to reveal **Settings -> Developer Tools**.
5. **`F7` Open-Key Conflict (e.g., Runner Binds `F7` to First-Person):** If your DirectX 12 runner already binds `F7` to First-Person or another shortcut, edit `Spofy\spofyConfig.ini` and set `open_key = F8` (or `F4`, `F9`, `Insert`) under `[settings]` — existing `open_key` values are always preserved across reinstalls and `Update-Spofy.cmd` updates — or open Spofy on controller with **`RB + D-Pad Down`** / **`R1 + D-Pad Down`** and rebind under **`Settings -> Menu Open Key`**.
6. **Generic `"Wildlife"` / `"Loaded NPC"` Labels:** Copy `Spofy\names.json` from the Release `.zip` into your runner's `Spofy\` folder and press **`Ctrl + F7`** to reload live (check `names_total` / `names_peds` in `spofy_proxy.log`).

## 6. Linux, SteamOS, Proton & CrossOver / WinMac (Issues `#5`, `#76`)

Spofy Release `.zip` archives use strictly POSIX forward-slash (`/`) paths so `unzip` extracts nested folders cleanly on Linux, Steam Deck / SteamOS, and macOS CrossOver / Wine without literal backslash filenames, and automatically detects Wine (`wine=true` in `spofy_proxy.log`) with safe NT HID PDO fallbacks and self-handle `System32\dxgi.dll` guards.

1. Extract the Release `.zip` with `unzip Spofy-*-Windows-x64.zip`.
2. Copy **`dxgi.dll`** and the **`Spofy/`** directory into the exact folder containing your Windows DirectX 12 `.exe` (not the raw game-data folder).
3. In Steam Launch Options (or your Wine / Proton / Lutris / Heroic environment), override `dxgi` so Wine loads Spofy's native `dxgi.dll` first and falls back to built-in `dxgi`:
   ```bash
   WINEDLLOVERRIDES="dxgi=n,b" %command%
   ```
   *(If you are already chaining another mod DLL as `dxgi_chain.dll`, `WINEDLLOVERRIDES="dxgi=n,b"` lets Spofy load `dxgi_chain.dll` cleanly too; alternatively, if your runner supports a `mods/` folder, drop `dxgi.dll` as `mods/menyoo.dll` with `Spofy/` and no `WINEDLLOVERRIDES` is needed.)*
4. Launch once and verify **`Spofy/spofy_proxy.log`** shows `SwapChain Present active — overlay ready!`. If a controller causes issues under Proton/Wine, set `controller_support = false` under `[controls]` in `Spofy/spofyConfig.ini`.

For additional notes, see [Install Guide](INSTALL.md), [Multiplayer Guide](MULTIPLAYER.md), and [Known Issues](KNOWN_ISSUES.md).
