# Spofy Online Dedicated Servers (`spofy-server`)

[Choose a package](HOSTING.md) / [Linux installation](HOSTING.md#dedicated-server) / [Relay](RELAY_HOSTING.md)

A dedicated server runs separately from the players. It maintains session rules, stores player data in SQLite and loads Lua resources. Players still run the game locally. For a small room that ends when the host leaves, use [ordinary co-op](https://github.com/Makedonskiyy/Spofy#how-to-play-gta-6-online-with-friends) instead.

## 1. Windows x64

Download **`Spofy-Online-v…-Windows-x64.zip`** from [Releases](https://github.com/Makedonskiyy/Spofy/releases/latest). Extract everything into a writable folder outside the game and runner. Keep `bins\online`, `resources`, the launcher and server together.

### Play on an existing server

1. Close the game. Open `spofy-online-launcher.exe` and configure the compatible runner in **Settings**. Check any existing loader before allowing installation. The standalone ZIP includes an online-only DXGI client. Do not rename it to `version.dll` or load a second copy of Spofy.
2. Select a listed server in **Servers** or enter the host's address in **Direct Connect**. Enter the session password when requested.
3. Choose **Join**. If the launcher reports a loader conflict, stop and check the runner path. For a compatible mods loader, the [full client](https://github.com/Makedonskiyy/Spofy/releases/latest) includes a separate `bins\both\Spofy.dll`.

### Host with the launcher

1. Open **Host**. Choose a server name, five slots for a small group and UDP port `27025`. Disable public registration and set a unique password for a private server.
2. Click **Start Server**. Look for the listening address and loaded resources in the console. Enter `status`, then `players` once a friend joins.
3. Allow inbound UDP on the chosen port in Windows Firewall for the intended network. For internet hosting behind a router, forward that UDP port to the Windows host. If your ISP uses carrier-grade NAT, use a reachable VPS or ordinary room-code co-op.
4. Type `stop` to save and shut down before moving files. Back up `server.toml`, the whole `data` folder and any custom `resources`.

### Host without the launcher

Open PowerShell in the extracted folder. Create a private configuration before exposing the service. Skip file creation if you already have settings.

```powershell
if (!(Test-Path .\server.toml)) {
    @'
name = "Friday Co-op"
bind_addr = "0.0.0.0:27025"
max_players = 5
public = false
master_relays = []
password = ""
'@ | Set-Content -Encoding ascii .\server.toml
}
notepad .\server.toml
```

Set a password, save and close the editor. Then run `.\spofy-server.exe --config .\server.toml`. Without a configuration file the process creates one and starts with public defaults. Run it from the same directory on each start so relative paths resolve consistently.

### Update Windows hosting files

Close the launcher, game and server. Back up the entire installation. Run `Update-Spofy-Online.cmd` from File Explorer or extract the newer standalone ZIP into a fresh directory and restore your settings, database and custom resources. Check `status` and test a reconnect. The in-game prompt updates only the active client DLL.

## 2. Ubuntu VPS

Follow [download and verification](HOSTING.md#download-and-verify) with `component=server`, then [install the service](HOSTING.md#dedicated-server). The tarball includes `deploy-server-ubuntu.sh` beside the executable. In a source checkout it lives in `scripts/`. The guide covers both CPU architectures, private setup, firewall rules, backups and recovery.

## 3. Configuration (`server.toml`)

```toml
name = "My Community Server"
description = "Dedicated Spofy Online server with SQLite persistence and Lua 5.4 resources."
tags = "freeroam,community"
bind_addr = "0.0.0.0:27025"
# Optional: advertise an explicit public IP:Port (auto-detected via relay if omitted)
# public_addr = "203.0.113.10:27025"
max_players = 32
# Leave empty for an open public server, or set a password for private/whitelisted access
password = ""
public = true
# Master relays for Server Browser & in-game Public Lobbies (leave empty [] to unlist)
master_relays = ["147.224.15.4:27019", "130.61.47.123:27019", "152.67.61.235:27019"]
# Optional: server admins (matches persistent player_uid or case-insensitive display name; also editable via `op` / `deop`)
admins = []
db_path = "data/spofy_server.db"
resources_dir = "resources"
autosave_secs = 60
```

| Field | Default | Description |
| :--- | :--- | :--- |
| `public` | `true` | Set to `false` to disable public listing. Set a password separately. |
| `name` | `"Spofy Dedicated Server"` | Server title shown in the Server Browser and in-game lobby list. |
| `description` | *(default summary)* | Longer description displayed in the Desktop Launcher detail panel. |
| `tags` | `"freeroam,lua,sandbox"` | Comma-separated tags indexed by the Server Browser search bar. |
| `bind_addr` | `"0.0.0.0:27025"` | Local UDP socket bind address and port. |
| `public_addr` | *(unset)* | Explicit `IP:Port` advertised to master relays when behind NAT/reverse proxy. |
| `max_players` | `32` | The server accepts 1–64 slots. Use at least two for co-op. |
| `password` | `""` | Optional lobby password; password-protected servers show a `[PW]` badge and prompt before joining. |
| `master_relays` | Three configured endpoints | A public server sends listing heartbeats every 12 seconds by default. Use `[]` for direct connections only. |
| `admins` | `[]` | List of server admin `player_uid`s or case-insensitive display names granted operator permissions on join (also toggleable live via `op` / `deop`). |
| `db_path` | `"data/spofy_server.db"` | Path to the embedded SQLite database file (WAL mode enabled automatically). |
| `resources_dir` | `"resources"` | Directory containing Lua 5.4 resource folders (`<name>/resource.toml` + `server.lua`). |
| `autosave_secs` | `60` | Periodic SQLite autosave interval for online player positions and stats. |

---

## 4. SQLite Persistence Schema (`data/spofy_server.db`)

`spofy-server` embeds SQLite in WAL mode (no external MySQL/MariaDB server required). All player accounts, inventories, vehicles, and custom Lua key-value data persist automatically across restarts:

| Table | Primary Key | Columns |
| :--- | :--- | :--- |
| `players` | `player_uid` | `display_name`, `first_seen`, `last_seen`, `banned`, `ban_reason`, `role`, `cash`, `bank`, `xp`, `level`, `last_x`, `last_y`, `last_z`, `last_heading`, `model_hash`, `outfit_json`, `kv_json` |
| `inventory` | `(player_uid, item_id)` | `label`, `qty`, `metadata_json`, `updated_at` |
| `vehicles` | `veh_uid` | `owner_uid`, `model_hash`, `plate`, `primary_rgb`, `secondary_rgb`, `mods_json`, `stored`, `garage_name`, `pos_x`, `pos_y`, `pos_z` |
| `server_kv` | `(namespace, key)` | `value_json`, `updated_at` |

Stop the server before copying its entire data directory, or use `sqlite3 data/spofy_server.db ".backup backup.db"` for a live SQLite backup.

---

## 5. Interactive Server Console Commands

When running `spofy-server` in a terminal or inside the Desktop Launcher **`Host`** tab:

| Command | Effect |
| :--- | :--- |
| `status` | Prints server uptime, player count, loaded Lua resources, and master-relay status. |
| `players` | Lists connected players (`peer_id`, `player_uid`, display name, cash/bank, ping). |
| `say <message>` | Broadcasts a server announcement to every connected player's chat feed. |
| `kick <peer_id> [reason]` | Disconnects a connected player immediately. |
| `ban <player_uid> [reason]` | Marks a player banned in SQLite and kicks them if currently online. |
| `op <player_uid\|peer_id>` | Grants server operator permissions to a player by persistent UID or connected `peer_id`. |
| `deop <player_uid\|peer_id>` | Revokes server operator permissions from a player by persistent UID or connected `peer_id`. |
| `reload` | Reloads all Lua 5.4 resources from `resources_dir` live without restarting the server. |
| `stop` | Flushes all online profiles to SQLite and shuts down cleanly. |

---

## 6. How Players Connect

See [Windows setup](#1-windows-x64) for the launcher, or use the in-game browser.

### In-Game (`Online -> Public & LAN Lobbies`)
- Public dedicated servers also appear directly inside **`Online -> Public & LAN Lobbies`** tagged with **`[DEDICATED]`**, **`[LUA]`**, and **`[PW]`** (if password-locked), or players can connect directly via **`Online -> Join by Code`** using `IP:Port` (e.g. `203.0.113.10:27025`).

Next step: Write custom game modes, shops, jobs, and chat commands in [**Lua 5.4 Scripting Guide**](LUA_SCRIPTING.md).
