#!/bin/sh
set -eu
install -d -m 0755 /run/sshd
if [ ! -f /run/sshd/host_ed25519_key ]; then
    ssh-keygen -q -t ed25519 -N '' -f /run/sshd/host_ed25519_key
fi
install -d -o visitor -g visitor -m 0700 /data
sqlite3 /data/highscores.sqlite3 < /usr/local/share/fail2play/schema.sql
chown visitor:visitor /data/highscores.sqlite3
chmod 0600 /data/highscores.sqlite3
install -d -o visitor -g visitor -m 0700 /run/tarpit
sqlite3 /run/tarpit/matches.sqlite3 < /usr/local/share/fail2play/match_schema.sql
sqlite3 /run/tarpit/matches.sqlite3 "PRAGMA journal_mode=WAL;" >/dev/null
chown visitor:visitor /run/tarpit/matches.sqlite3*
chmod 0600 /run/tarpit/matches.sqlite3*
/usr/sbin/sshd -t
exec /usr/sbin/sshd -D -e
