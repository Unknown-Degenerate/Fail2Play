# Fail2Play beside a self-hosted Minecraft server

## Recommended layout

Use a separate VM/host for the public decoy when possible. If sharing hardware,
use a dedicated Docker service or VM, with no Minecraft/world mounts, host
network mode, credentials, Docker socket, SSH keys or privileged mode. Treat
public ingress as hostile. This release is a preview: finish RELEASE-REVIEW.md
before exposing any public listener. Assuming Minecraft Java, leave TCP
25565 unchanged (Bedrock normally uses UDP 19132; keep its actual port).

| Endpoint | Destination |
|---|---|
| IPv4 TCP 22 and IPv6 TCP 22 | Fail2Play container TCP 2222 |
| Private management/VPN TCP 22222 (example) | Real SSH, keys only |
| Minecraft configured game port | Existing Minecraft service |

Only SSH port 22 is routed to the decoy, NOT every protocol/port. Non-default
ports are not security themselves. Use a firewall or VPN for administrative
access. If using a different VM, configure router NAT to that VM's IPv4 and
IPv6 firewall rules to its own address; avoid redirecting real SSH sessions.

## 1. Test the decoy on loopback

```sh
cd ~/Documents/Fail2Play
./start.sh
ssh -tt -p 2222 visitor@127.0.0.1
docker compose ps
docker compose exec -T fail2play /usr/local/bin/fail2play --today
docker stats --no-stream
```

Back up scores and world data separately before deployment. Never remove the
score volume. Verify cgroup limits and Minecraft tick performance under load.
Keep one decoy service so the CPU quota is shared, not multiplied by replicas.

## 2. Move the real management SSH safely

On the actual management host (not the decoy container), ensure working key
authentication first. Keep an existing admin session and physical console or
out-of-band access. Inspect the effective configuration:

```sh
sudo sshd -T | grep -E '^(port|listenaddress|pubkeyauthentication|passwordauthentication|kbdinteractiveauthentication|permitrootlogin) '
sudo ss -ltnp
```

Use sudoedit /etc/ssh/sshd_config (and any included files). Initially add
Port 22222 **in addition to 22**; confirm firewall allows new port only from
your VPN/management IP and real public-key authentication works. Ensure
PubkeyAuthentication yes, PasswordAuthentication no,
KbdInteractiveAuthentication no, PermitRootLogin no, PermitEmptyPasswords no.
Check existing Match blocks and ListenAddress directives. Do not reroute
existing legitimate sessions.

```sh
sudo sshd -t
# Debian/Ubuntu/Mint: sudo systemctl reload ssh
# Arch/EndeavourOS: sudo systemctl reload sshd
sudo ss -ltnp
```

If ssh.socket is active, its ListenStream controls the listener; adapt the
distribution's socket configuration rather than blindly restarting it.
From a SECOND terminal on your management network:

```sh
ssh -p 22222 -o PreferredAuthentications=publickey -o PasswordAuthentication=no YOUR_ADMIN@YOUR_MANAGEMENT_ADDRESS
```

Only after verifying login, delete Port 22 from real sshd configuration,
validate and reload, check listeners again. Keep the old session until
rollback is known to work. Never enable passwords on real sshd to imitate
the decoy. Retain the real SSH host key and verify it on the new port.

## 3. Opt-in dual stack after all security gates pass

On a dedicated public-facing VM prefer explicit public interface addresses
and upstream firewall allowlists initially. The supplied overlay assumes
both host address families are enabled and Docker's bridge is in normal NAT
mode. The service listens on both families inside the container. Do not
expose it on the host that holds sensitive worlds unless you accept residual
container escape risk; a dedicated VM is strongly recommended.

```sh
cd ~/Documents/Fail2Play
export TARPIT_CPU_LIMIT="$(LC_ALL=C awk -v n="$(getconf _NPROCESSORS_ONLN)" 'BEGIN {printf "%.2f", n*0.10}')"
export TARPIT_BIND_ADDRESS=0.0.0.0
export TARPIT_HOST_PORT=22
docker compose -f compose.yaml -f compose.dual-stack.yaml config
docker compose -f compose.yaml -f compose.dual-stack.yaml up -d --build
docker compose -f compose.yaml -f compose.dual-stack.yaml ps
docker inspect "$(docker compose ps -q fail2play)" --format '{{json .NetworkSettings.Ports}} CPU={{.HostConfig.NanoCpus}} memory={{.HostConfig.Memory}} pids={{.HostConfig.PidsLimit}}'
```

Use the same files and environment for subsequent starts. IPv4 NAT/router
forward TCP22 to the decoy host; IPv6 normally needs a router/firewall inbound
allow rule to its public IPv6 address, not IPv4-style port forwarding. Do not
publish any other port from Fail2Play. A CGNAT connection may not be reachable
from public IPv4. DNS A/AAAA must point to the intended decoy ingress.
Docker publishes ports via its own firewall rules; do not assume UFW alone
blocks them. Verify actual filter rules from an external authorized test
network and block new decoy egress to management/LAN/Minecraft resources
while allowing reply traffic. The exact firewall rules are topology-specific.
No router, DNS or host firewall settings were changed by this patch.

## 4. Verify from another authorized machine

```sh
ssh -4 -tt -p 22 visitor@YOUR_PUBLIC_IPV4
ssh -6 -tt -p 22 visitor@YOUR_PUBLIC_IPV6
ssh -p 22222 YOUR_ADMIN@YOUR_MANAGEMENT_ADDRESS
```

Verify host key fingerprints out of band. Real SSH must keep its own host
keys; the decoy's is ephemeral at present. Check that remote commands and
forwarding cannot obtain a shell, disconnect works, IPv4 and IPv6 source
addresses appear as expected (NAT/proxies may mask them), and Minecraft
continues serving normally. Monitor docker stats and Minecraft TPS/MSPT.
Stop if the sandbox, memory, PID, CPU or isolation gates fail.

Rollback: keep admin access and stop only the decoy service using the same
Compose files with `down` (never `down -v`). Remove public port forwarding
and IPv6 firewall allowances. Restore real SSH port 22 only after the decoy
listener is gone, using validated config and separate admin session.

References:
- https://docs.docker.com/engine/network/port-publishing/
- https://docs.docker.com/engine/containers/resource_constraints/
- https://docs.docker.com/compose/how-tos/multiple-compose-files/merge/
- https://man.openbsd.org/sshd_config
