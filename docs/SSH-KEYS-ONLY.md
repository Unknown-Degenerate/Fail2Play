# Recommended deployment: key-only administration and a separate decoy

This is the preferred production arrangement for an authorized host. Keep
a working console or existing administrative SSH session open while changing
settings. Never replace the host's SSH service with the container. The real
service must never use the decoy's host key, account, password, or data volume.

## 1. Set up and verify the administrator's key

On the client, generate a key if you do not already have one:

```sh
ssh-keygen -t ed25519
```

Install the **public** key on the real host using the currently working
authenticated connection (substitute your actual administrator and address):

```sh
ssh-copy-id -i ~/.ssh/id_ed25519.pub admin@MANAGEMENT_ADDRESS
ssh -o IdentitiesOnly=yes -i ~/.ssh/id_ed25519 admin@MANAGEMENT_ADDRESS
```

Verify that you can administer the host in the new session before proceeding.
Never upload a private key. Keep the current session open.

## 2. Make the real OpenSSH service key-only

Back up the real configuration:

```sh
sudo cp -a /etc/ssh/sshd_config /etc/ssh/sshd_config.before-block-tarpit
sudoedit /etc/ssh/sshd_config
```

In the global section, **before any Match blocks**, ensure the effective
configuration contains:

```text
PubkeyAuthentication yes
PasswordAuthentication no
KbdInteractiveAuthentication no
AuthenticationMethods publickey
PermitRootLogin no
PermitEmptyPasswords no
```

Modify conflicting existing settings instead of appending duplicates. Check
included drop-in files and Match rules. OpenSSH normally uses the first value
obtained for a setting. If you have a required root-only login or nonstandard
authentication setup, create and verify a non-root administrator first.

Prefer a private management-only interface (or a properly configured VPN).
Where an address is actually assigned to the host and stable, bind the real
daemon to that address, replacing a conflicting ListenAddress if one exists:

```text
Port 22
ListenAddress MANAGEMENT_IP
```

Do not paste an unreplaced placeholder into the configuration. Tailscale
userspace networking does not guarantee an OS-visible tailscale0 address;
verify the actual interface/address or use the separately configured Tailscale
SSH service rather than assuming an OpenSSH ListenAddress will work.
Alternatively restrict port 22 to a verified management network using the
host/router firewall. Verify IPv4 **and** IPv6 exposure.

Validate before reloading:

```sh
sudo sshd -t
sudo sshd -T | grep -E '^(pubkeyauthentication|passwordauthentication|kbdinteractiveauthentication|authenticationmethods|permitrootlogin|listenaddress|port) '
```

For applicable Match blocks, also inspect the effective settings for the
administrator and client address using sshd -T -C.

On Arch/EndeavourOS use the active OpenSSH unit:

```sh
sudo systemctl reload sshd
```

On Debian/Ubuntu it is usually:

```sh
sudo systemctl reload ssh
```

If using socket activation, inspect its unit and actual listening sockets;
modifying sshd_config alone may not change socket binding. Verify with
`sudo ss -ltnp`.

From a second client terminal:

```sh
ssh -o PasswordAuthentication=no -o KbdInteractiveAuthentication=no admin@MANAGEMENT_ADDRESS
```

Verify normal access, privilege elevation, and that password-only authentication
does not work. Keep the original SSH session until all tests pass. If anything
fails, restore the backed-up configuration (and any edited drop-ins),
validate it, and reload the correct service from that session or console.

## 3. Route non-management ingress to Fail2Play

First run locally:

```sh
./start.sh
ssh -t -p 2222 visitor@127.0.0.1
```

The default publishes only on localhost. In a **network you own or administer**,
choose a distinct decoy address/interface or separate VM and its firewall.
For a decoy host with an authorized lab-facing address, e.g. 192.168.50.20:

```sh
TARPIT_BIND_ADDRESS=192.168.50.20 TARPIT_HOST_PORT=2222 ./start.sh
```

Use your actual dedicated address. Do not bind on all interfaces casually:
Docker publishing can make a service reachable even where a host firewall
frontend seems to deny it. Confirm exposure from both trusted and untrusted
test networks. Keep the management daemon restricted independently.

On an authorized edge router, if desired, forward the non-management ingress
TCP port 22 to the **decoy** host's address and TCP port 2222, *not* to the
real administrator service. Do not configure public forwarding until the
management path has been tested independently.

| Ingress | Destination |
| --- | --- |
| Verified private management network/VPN | Real SSH, port 22, public keys only |
| Authorized decoy-facing network / public test ingress | Fail2Play, port 2222 |

This separates network destinations before SSH negotiation; it is NOT a
rule that recognizes a key and transfers a rejected session. SSH authentication
occurs inside an established encrypted connection. A connection with a rejected
key cannot be handed to a different SSH server mid-session. Unknown usernames
are not automatically accepted by the decoy; the intentional game account is
`visitor`, with an empty password. Never present or reuse real credentials.
The decoy uses its own host key and never grants a shell, even after 2000 rows; reaching that display milestone never ends play.
Verify its host fingerprint separately; do not disable host-key checking.
The current demo host key is recreated on container recreation.

To stop the decoy without deleting high scores:

```sh
docker compose down
```

Remove the dedicated ingress forwarding rule if you added one.

References:
- https://man.openbsd.org/sshd_config.5
- https://docs.docker.com/engine/network/port-publishing/
