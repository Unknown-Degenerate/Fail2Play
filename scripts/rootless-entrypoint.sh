#!/bin/sh
# The rootless profile has a separate root-owned key volume, not /data.
# Do not change the original v1.0 entrypoint or v1.0 host keys.
set -eu
umask 077
keys=/var/lib/fail2play/hostkeys
install -d -m 0700 "$keys"
chown root:root "$keys"
chmod 0700 "$keys"
key="$keys/host_ed25519_key"
if [ -L "$key" ] || [ -L "$key.pub" ]; then
    echo "Refusing symlink in host-key volume" >&2
    exit 1
fi
if [ ! -e "$key" ]; then
    ssh-keygen -q -t ed25519 -N '' -f "$key"
fi
test -f "$key" && test -s "$key"
chmod 0600 "$key"
chown root:root "$key"
install -d -m 0755 /run/sshd
install -o root -g root -m 0600 "$key" /run/sshd/host_ed25519_key
exec /usr/local/bin/entrypoint
