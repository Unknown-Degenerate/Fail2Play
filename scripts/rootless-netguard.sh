#!/bin/sh
# Host administrator only, from an administrator-owned checkout.
# Restricts the dedicated slirp4netns/rootlesskit host account, not other users.
set -eu
[ "$(id -u)" = 0 ] || { echo 'Run as the host administrator.' >&2; exit 1; }
uid="$(id -u fail2play)"
[ "$uid" -gt 0 ] || exit 1
table=fail2play_rootless
marker=/run/fail2play-rootless.guard
case "${1:-}" in
  install)
    # Never flush the global ruleset, or replace an unknown existing table.
    if nft list table inet "$table" >/dev/null 2>&1; then
      echo 'Guard table exists; inspect it with check first.' >&2; exit 1
    fi
    nft -f - <<EOF
table inet $table {
    chain output {
        type filter hook output priority -10; policy accept;
        meta skuid $uid ct state established,related accept
        meta skuid $uid counter reject with icmpx type admin-prohibited
    }
}
EOF
    # /run is root-owned and cleared at reboot. Not proof against a later
    # administrative firewall reload; the launcher also tests loopback denial.
    printf '%s\n' "$uid" > "$marker"
    chown root:root "$marker"
    chmod 0644 "$marker"
    nft -n list table inet "$table"
    ;;
  check)
    test "$(cat "$marker")" = "$uid"
    nft -n list table inet "$table"
    ;;
  remove)
    # Remove only this table after stopping the entire dedicated daemon.
    for process in dockerd rootlesskit slirp4netns; do
      if pgrep -u "$uid" -x "$process" >/dev/null 2>&1; then
        echo 'Stop the dedicated rootless Docker daemon first.' >&2; exit 1
      fi
    done
    rm -f "$marker"
    nft delete table inet "$table"
    ;;
  *) echo "Usage: $0 install|check|remove" >&2; exit 2;;
esac
