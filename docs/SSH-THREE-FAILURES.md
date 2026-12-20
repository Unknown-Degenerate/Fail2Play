# Alternative lab guide: three failed passwords → a new decoy connection

**Do not enable passwords on a production administration endpoint for this
feature.** Prefer [key-only SSH](SSH-KEYS-ONLY.md) for real administration.

Three failures in a ten-minute window from one source IP can trigger routing
of subsequent TCP connections for one hour. An existing encrypted SSH
connection cannot move to another daemon after an authentication failure.
The third failure does not switch the current session; the client must reconnect.
A different host key and the separate decoy username are expected. Do not
suppress client host-key warnings, reuse the genuine host key, collect
passwords, or impersonate a real administrative account.

This example is deliberately IPv4-only and scoped to a separate routed lab.
It assumes you already have a disposable, isolated password-test SSH listener,
not a real admin service. Do not apply these values unchanged to production.

## Example topology

| Component | Example |
| --- | --- |
| Lab client subnet | 192.168.50.0/24 |
| Linux lab gateway interface facing test clients | lab0 |
| Gateway address and dedicated test SSH listener | 192.168.50.1:2200 |
| Separate decoy host behind gateway | 192.168.60.2:2222 |
| Production management SSH | Different network/endpoint, keys only |

The lab gateway must already route between the two isolated networks, with
return traffic from the decoy to the test clients going back through the
gateway. Ensure its firewall permits only the intended lab flow. No SNAT is
needed in this topology, so the source IP can be preserved. Never add a
broad forwarding accept rule or flush existing firewall policy. If your
network differs, adapt and validate the topology before proceeding.
Do not test from the administrator's connection or IP.

The dedicated test SSH daemon on the gateway should log its own failures to
`/var/log/block-tarpit-lab-auth.log` in normal sshd log format. It must use a
separate host key and disposable test accounts with no real administrator
access, no root login, and no forwarding; ideally only a harmless fixed test
command. Configure it to listen exclusively on the lab address and port shown.
Use real OpenSSH logs, not client-provided data. Never record actual passwords.
If you do not already have this isolated listener and routing, stop here;
the key-only guide is the recommended alternative.

## 1. Launch the separate decoy host

On 192.168.60.2 (substitute your lab host address):

```sh
TARPIT_BIND_ADDRESS=192.168.60.2 TARPIT_HOST_PORT=2222 ./start.sh
```

Verify `ssh -t -p 2222 visitor@192.168.60.2` from the isolated client subnet;
verify the decoy's host fingerprint separately.

## 2. Install Fail2Ban and nftables on the lab gateway

Arch/EndeavourOS:

```sh
sudo pacman -S fail2ban nftables
```

Debian/Ubuntu:

```sh
sudo apt install fail2ban nftables
```

Do not replace an existing system firewall or enable a new global nftables
configuration blindly. Use a dedicated table and keep a local console available.

Create a separate rules file, with verified lab interface and addresses:

```sh
sudo tee /etc/block-tarpit-lab.nft >/dev/null <<'RULES'
table ip block_tarpit_lab {
    set failed4 {
        type ipv4_addr
        flags timeout
        timeout 1h
    }

    chain redirect_new {
        type nat hook prerouting priority -110; policy accept;
        iifname "lab0" ip saddr 192.168.50.0/24 ip saddr @failed4 ip daddr 192.168.50.1 tcp dport 2200 ct state new counter dnat to 192.168.60.2:2222
    }
}
RULES
sudo nft -c -f /etc/block-tarpit-lab.nft
sudo nft -f /etc/block-tarpit-lab.nft
sudo nft list table ip block_tarpit_lab
```

Only new tracked connections to the dedicated test destination can be
translated. The table intentionally changes no input or forward filtering,
other destinations, or other SSH ports. A routed lab firewall must already
allow the scoped translated flow. This example does not persist nft rules
across reboot; load the dedicated file before starting the jail each boot
or integrate it into the gateway's existing managed ruleset after testing.

## 3. Count only failed password events

Create a filter matching the test daemon's normal SSH password-failure messages,
including its invalid-user password failures. This deliberately does not
count a failed public key as a password attempt.

```sh
sudo tee /etc/fail2ban/filter.d/block-tarpit-password.conf >/dev/null <<'FILTER'
[INCLUDES]
before = common.conf

[Definition]
_daemon = sshd(?:-session|-auth)?
failregex = ^%(__prefix_line)sFailed password for (?:invalid user )?\S+ from <HOST> port \d+(?: ssh2)?\s*$
ignoreregex =
FILTER

sudo tee /etc/fail2ban/action.d/block-tarpit-lab.conf >/dev/null <<'ACTION'
[Definition]
actionstart = nft list set ip block_tarpit_lab failed4
actioncheck = nft list set ip block_tarpit_lab failed4
actionban = nft add element ip block_tarpit_lab failed4 { <ip> timeout 1h }
actionunban = nft delete element ip block_tarpit_lab failed4 { <ip> } 2>/dev/null || true
ACTION

sudo tee /etc/fail2ban/jail.d/block-tarpit-lab.local >/dev/null <<'JAIL'
[block-tarpit-lab]
enabled = true
filter = block-tarpit-password
logpath = /var/log/block-tarpit-lab-auth.log
backend = polling
usedns = no
maxretry = 3
findtime = 10m
bantime = 1h
ignoreip = 127.0.0.1/8 192.168.50.1
action = block-tarpit-lab
JAIL
```

Add any trusted test-source addresses to ignoreip before enabling. The
listener should be restricted to the IPv4 lab subnet; IPv6 is out of scope.
Validate the filter against the actual dedicated server log, not the real
admin log. Fail2Ban log formats and package behavior vary; continue only if
each intentional failed password maps to exactly one match.

```sh
sudo fail2ban-regex /var/log/block-tarpit-lab-auth.log /etc/fail2ban/filter.d/block-tarpit-password.conf
sudo fail2ban-client -t
sudo systemctl enable --now fail2ban
sudo fail2ban-client reload
sudo fail2ban-client status block-tarpit-lab
```

## 4. Test from a disposable lab client

Use three intentional wrong-password submissions to the dedicated test
listener. Close that session, wait for Fail2Ban to process the records,
then check on the gateway:

```sh
sudo fail2ban-client status block-tarpit-lab
sudo nft list set ip block_tarpit_lab failed4
sudo nft list chain ip block_tarpit_lab redirect_new
```

The test source should appear in the set. A subsequent connection from
that source to the test port will reach the separate decoy. Connect using
the game account `visitor` and verify the **decoy** host key rather than
trusting a changed server identity. For example, a disposable test client's
separate known-hosts file can hold the verified decoy key:

```sh
ssh -t -p 2200 -o UserKnownHostsFile=~/.ssh/known_hosts_block_tarpit_lab visitor@192.168.50.1
```

Do not change or remove your real server's known_hosts entry.
Other client IPs are not redirected. Shared NAT addresses can affect multiple
clients; do not use shared management addresses for this test.
The decoy accepts only `visitor`; the original test username may be rejected.
No shell is granted. This is source-based routing, not an authentication bypass.
The one-hour timeout applies to *new* connections; existing connections retain
their connection-tracked destination until closed.

## 5. Roll back

Unban the test IP if desired:

```sh
sudo fail2ban-client set block-tarpit-lab unbanip 192.168.50.10
```

Or remove this setup only (do not stop unrelated jails):

```sh
sudo fail2ban-client stop block-tarpit-lab
sudo rm /etc/fail2ban/jail.d/block-tarpit-lab.local
sudo nft delete table ip block_tarpit_lab
sudo rm /etc/block-tarpit-lab.nft
sudo fail2ban-client reload
```

Disconnect old test sessions and verify the test listener and real admin path.
Stop the decoy with `docker compose down` if no longer needed.

References:
- https://manpages.debian.org/trixie/fail2ban/jail.conf.5.en.html
- https://wiki.nftables.org/wiki-nftables/index.php/Element_timeouts
- https://wiki.nftables.org/wiki-nftables/index.php/Performing_Network_Address_Translation_(NAT)
- https://man.openbsd.org/sshd_config.5

This is a deployment example, not an automatically installed rule. Live
firewall, SSH routing and Fail2Ban behavior need validation in your lab.
