[Spofy](../README.md) / [Windows client](INSTALL.md) / [Dedicated server](DEDICATED_SERVERS.md) / [Relay](RELAY_HOSTING.md)

# Host Spofy on a Linux VPS

**Just playing with friends?** Install the Windows client on each PC. Use the built-in connection service and share a private room code. You only need this guide to operate infrastructure yourself.

| | Dedicated server | Relay |
| --- | --- | --- |
| Who runs the session? | The server process | A player hosts the game |
| What does the VPS do? | Coordinates players, applies server rules and runs Lua resources | Resolves room codes, helps peers connect and forwards traffic when needed |
| What survives a restart? | Data saved to SQLite and files | Configuration. Create a fresh room after a restart |
| How do friends join? | Server browser or direct address | Select the same relay, then use a room code |
| Default inbound port | UDP 27025 | UDP 27019, optionally UDP 27020 for a second STUN endpoint |

For a dedicated server, clients connect to the server address. The optional public directory makes the server easier to find. A dedicated server runs independently of the first player. It does not simulate the entire game or persist every NPC or story mission. A relay does not run a game world. Direct connections may still expose peers' network addresses. Choose a VPS with a good route to **both** players. A new relay cannot guarantee lower latency.

## Before installing

Use an Ubuntu 24.04 VPS with systemd, SSH access, sudo and a reachable UDP address. The game, runner, graphics card and Rust toolchain are unnecessary on the VPS. Both services can share a host on different ports. Install just the one you need.

1. Connect over SSH and check the architecture with `uname -m`. Pick `x86_64` for Intel/AMD or `aarch64` for ARM64.
2. Keep the provider's recovery console available. Check `sudo ufw status verbose` and your provider's network rules. Preserve the SSH rule and keep the game ports closed until you finish configuration. The examples use `--skip-ufw` to leave host firewall policy under your control.
3. Choose a single [release](https://github.com/Makedonskiyy/Spofy/releases/latest) for the clients and server. Pick the version printed next to **Latest**. The example uses the first stable version. Replace the tag for newer builds.

## Download and verify

Run in Bash **on the VPS**. Change `component=server` to `component=relay` for a relay. Use a new directory for each installation or upgrade.

```bash
tag=v4.5.0
component=server
arch=$(uname -m)
case "$arch" in
  x86_64|aarch64) ;;
  arm64) arch=aarch64 ;;
  *) echo "Unsupported CPU: $arch"; exit 1 ;;
esac
base="https://github.com/Makedonskiyy/Spofy/releases/download/$tag"
name="spofy-$component-$tag-linux-$arch-musl"
work=$(mktemp -d) && cd "$work" &&
curl -fLSs "$base/$name.tar.gz" -o "$name.tar.gz" &&
curl -fLSs "$base/SHA256SUMS.txt" -o SHA256SUMS.txt &&
awk -v file="$name.tar.gz" '$2 == file' SHA256SUMS.txt | sha256sum --check - &&
tar -xzf "$name.tar.gz" && cd "$name" && pwd
```

Continue only after `OK` and the extracted directory path appear. If the file is missing, check the tag and CPU. If the checksum differs, stop. The tarball includes the executable, license and deployment script. Bare executables on the release page omit the setup files.

## Dedicated server

From the extracted **server** folder, read `deploy-server-ubuntu.sh`. The installer sets up a service account, systemd unit, UDP tuning and a working directory under `/opt/spofy-server`. Start unlisted with five slots.

```bash
sudo bash ./deploy-server-ubuntu.sh --binary "$PWD/spofy-server" \
  --name "Friday Co-op" --max-players 5 --port 27025 \
  --master-relays "" --skip-ufw
sudo systemctl stop spofy-server
sudoedit /opt/spofy-server/server.toml
```

Edit existing keys without duplicating them. Set `public = false` and `master_relays = []` for an unlisted server. Set a unique `password` in the file before allowing traffic. An unlisted address alone does not restrict access. To list publicly, use `public = true` and configure reachable directory endpoints as described in the [server reference](DEDICATED_SERVERS.md).

For the first release, copy the bundled sample resources if the deployment did not seed them. This preserves existing files. Skip this step if you run your own resources.

```bash
for res in freeroam-core rp-starter; do
  if ! sudo test -e "/opt/spofy-server/resources/$res"; then
    sudo cp -a "resources/$res" /opt/spofy-server/resources/ &&
    sudo chown -R spofy-server:spofy-server "/opt/spofy-server/resources/$res"
  fi
done
sudo systemctl start spofy-server
sudo systemctl is-active spofy-server
sudo journalctl -u spofy-server -n 30 --no-pager
sudo ss -lunp | grep ':27025 '
```

Allow inbound **UDP 27025** on the host and provider firewall. Restrict source addresses to your friends where possible. In Spofy Online, use **Direct Connect** with the server's reachable address and port, for example `203.0.113.10:27025`. Substitute your own address. Confirm a second client can join, then disconnect and reconnect to check saved data.

## Relay

From the extracted **relay** folder, read `deploy-relay-ubuntu.sh`. This creates a separate systemd service. A single port is sufficient to start. Add `--stun-port 27020` only if you intend to allow the second UDP port too.

```bash
sudo bash ./deploy-relay-ubuntu.sh --binary "$PWD/spofy-relay" \
  --region custom --port 27019 --skip-ufw
sudo systemctl is-active spofy-relay
sudo journalctl -u spofy-relay -n 30 --no-pager
sudo ss -lunp | grep ':27019 '
```

Allow inbound **UDP 27019** at both firewalls. Restrict sources if you want to limit use to your group. The region name `custom` does not enforce access control.

1. On **each PC**, choose the **Custom** relay region and set **Custom Relay** to the same endpoint, for example `203.0.113.10:27019` with your own address.
2. One player creates a private online room. The other chooses **Join by Code** and enters the host's code. A code only makes sense to the relay that issued it.
3. Test from two different networks. Look for activity with `sudo journalctl -u spofy-relay -f`. A listening socket alone cannot confirm internet reachability. If the route becomes direct, gameplay packets can bypass the relay.

## Keep the service healthy

| Symptom | Check |
| --- | --- |
| Service fails to start | Read the last 50 journal lines. Check architecture, port conflicts, configuration and working directory permissions. |
| Works locally only | Compare the actual listening port with provider and host **UDP** rules. Behind NAT, forward the same UDP port to the host. A TCP port checker cannot validate UDP. |
| Missing browser listing | Check `public`, `master_relays`, the advertised address and outbound UDP. Try Direct Connect to isolate discovery from gameplay. |
| Code expires or cannot be found | Confirm the host is still online, the clients match and both selected the same endpoint. Recreate the room after a relay restart. |
| High ping | Compare direct and relayed routes. Check VPS bandwidth, CPU load and packet loss. Moving the relay cannot speed up an already direct connection. |

## Upgrade, roll back or remove

- **Server** — Schedule downtime. Stop the service and back up the entire working directory, including `server.toml`, `data/` and `resources/`. Keep a copy off the VPS. For example, run `sudo systemctl stop spofy-server` followed by `sudo tar -C /opt -czf /root/spofy-server-$(date +%Y%m%d-%H%M%S).tar.gz spofy-server`. The installer retains existing configuration unless you pass `--force-config`.
- **Relay** — Finish active sessions first. Save `/etc/spofy-relay/relay.env` and your deployment arguments. Reinstallation regenerates this file. Include any custom limits, ports and region again.
- **Upgrade** — Keep the last working package. Download and verify the replacement in a fresh directory, repeat the corresponding deployment command with the new binary, then repeat the connection test. The in-game updater only changes the Windows client.
- **Rollback** — Stop the affected service. Redeploy the previous verified package with its original settings. Restore a matching database backup if the schema changed. Check logs before reconnecting players.
- **Removal** — From the matching extracted folder, use `sudo bash ./deploy-server-ubuntu.sh --uninstall --skip-ufw` or `sudo bash ./deploy-relay-ubuntu.sh --uninstall --skip-ufw`. The server retains its data directory. The relay removes its configuration. Remove unused UDP rules separately and leave SSH available.
