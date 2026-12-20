# Self-Hosting a `spofy-relay` Server (Ubuntu 24.04 VPS & Windows)

[Choose a package](HOSTING.md) / [Linux installation](HOSTING.md#relay) / [Dedicated server](DEDICATED_SERVERS.md)

A relay helps players find a room by short code, discover network routes and exchange packets if a direct path fails. The player hosting the room still runs the session. A relay has no game installation, SQLite world or Lua game mode.

## 1. Ubuntu 24.04 VPS

Follow [download and verification](HOSTING.md#download-and-verify) with `component=relay`, then [install the relay](HOSTING.md#relay). Choose a provider that allows UDP and test with friends on their actual networks. Budget for bandwidth if multiple rooms need fallback forwarding.

| Port | Purpose |
| --- | --- |
| **27019/UDP** | Default room lookup, connection negotiation and fallback traffic |
| **27020/UDP** | Optional second STUN endpoint. Only open it when you pass `--stun-port 27020` |
| **27025/UDP** | Separate dedicated server. A relay alone does not need this port |

### What `deploy-relay-ubuntu.sh` Configures Automatically

- On Linux x86-64 and ARM64, the deployment script downloads the matching static relay from GitHub Releases. Pass `--binary` for a local copy or `--source-build` to compile it.
- **Traffic limits:** Throttles unauthenticated control/STUN/listing traffic per source IP (`--max-unauth-pps-per-ip`, default `25` pps/IP — never affects authenticated gameplay packets) and caps concurrent rooms per IP (`--max-rooms-per-ip`, default `4`) to block lobby-slot exhaustion.
- **Zero Secrets:** No API keys, accounts, or private credentials are required or written to disk.
- **Unprivileged Service Account:** Creates a locked-down system user `menyoo` (`/usr/sbin/nologin`, no home directory).
- **Hardened `systemd` Unit (`/etc/systemd/system/spofy-relay.service`):**
  - Automatic restart (`Restart=always`, `RestartSec=2s`), resource caps (`MemoryMax=512M`, `CPUQuota=90%`, `TasksMax=64`, `LimitNOFILE=65536`), and strict sandboxing (`ProtectSystem=strict`, `ProtectHome=true`, `MemoryDenyWriteExecute=true`, empty `CapabilityBoundingSet`, `RestrictAddressFamilies=AF_INET AF_INET6`).
- **UDP Kernel Buffer Tuning (`/etc/sysctl.d/99-spofy-relay.conf`):** Raises `rmem_max` / `wmem_max` to `16 MB` and `netdev_max_backlog` to `16384` to prevent burst packet drops during 8–16 player sessions.
- **`UFW` configuration:** Unless you use `--skip-ufw`, the script detects your active SSH TCP port and applies `ufw limit <ssh>/tcp` **before** enabling UFW, opens `<port>/udp` (IPv4 + IPv6, plus optional `--stun-port`), and sets default deny incoming.
- **Dual-Stack IPv6:** Automatically binds `[::]:<port>` alongside `0.0.0.0:<port>` whenever the host has global IPv6 connectivity (override with `--bind-v6 off`).

---

## 2. Operations and updates

```bash
sudo systemctl status spofy-relay --no-pager
sudo ss -lunp | grep ':27019 '
sudo journalctl -u spofy-relay -f
```

Press **Ctrl+C** to exit the log viewer. Edit `/etc/spofy-relay/relay.env` with `sudoedit`, then run `sudo systemctl restart spofy-relay`. Changing the bind address or extra flags requires matching network rules. Restarting interrupts active rooms.

Save the environment file before reinstalling. The deployment script writes a fresh one. Follow [upgrades and removal](HOSTING.md#upgrade-roll-back-or-remove) for the full procedure.

## 3. Connecting Clients to Your Custom Relay

- **In-Game (Quick):** Open **Online (Co-Op)**, set **Region** to **`Custom`**, enter `<your-vps-ip>:27019` (or `relay.yourdomain.com:27019`), and create or join rooms using 6-character codes.
- **Custom Multi-Region Directory (`Spofy\relays.json`):** Community hosts can override or extend the built-in regional directory without recompiling by dropping a `relays.json` alongside `spofyConfig.ini`.

---

## 4. Windows Self-Hosted Relay

Download the **full** `Spofy-v…-Windows-x64.zip` from [Releases](https://github.com/Makedonskiyy/Spofy/releases/latest). Extract the ZIP and open PowerShell in its top-level folder. Run one of these commands. Keep the console open while the relay is in use.

```powershell
# IPv4 default (UDP 27019)
.\relay\spofy-relay.exe --bind 0.0.0.0:27019 --region custom

# Dual-stack IPv4 + IPv6 with secondary STUN port and DDoS/abuse caps
.\relay\spofy-relay.exe --bind 0.0.0.0:27019 --bind-v6 [::]:27019 --stun-port 27020 --max-unauth-pps-per-ip 25 --max-rooms-per-ip 4 --region custom
```

Allow the selected UDP ports through Windows Firewall. Confirm that both players selected the same **Custom** address and test a fresh room code. Press **Ctrl+C** to shut down. To update, stop the relay and use the newer executable from a verified full ZIP.

Forward **UDP `27019`** (and optional `--stun-port`) in your router/firewall when hosting from a home PC.
