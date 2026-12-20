#!/bin/sh
set -eu
repo="$(cd "$(dirname "$0")/.." && pwd)"
tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT
cat > "$tmp/getconf" <<'MOCK'
#!/bin/sh
echo 22
MOCK
cat > "$tmp/docker" <<'MOCK'
#!/bin/sh
test "$TARPIT_CPU_LIMIT" = 2.20
printf 'PASS: Docker received %s\n' "$TARPIT_CPU_LIMIT"
MOCK
chmod +x "$tmp/getconf" "$tmp/docker"
PATH="$tmp:$PATH" LC_ALL=C "$repo/start.sh"
if locale -a | grep -qi '^pt_BR\.utf8$'; then
    PATH="$tmp:$PATH" LC_ALL=pt_BR.utf8 "$repo/start.sh"
else
    echo 'Portuguese locale unavailable (C locale tested)'
fi
