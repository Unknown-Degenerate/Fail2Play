#!/bin/sh
set -eu
cd "$(dirname "$0")"
# Docker's CPU units are logical CPU cores. One container shares this cap among
# all of its SSH sessions. Default is 10% of the CPUs available to this host.
cores="$(getconf _NPROCESSORS_ONLN)"
TARPIT_CPU_LIMIT="$(LC_ALL=C awk -v n="$cores" 'BEGIN { printf "%.2f", n * 0.10 }')"
export TARPIT_CPU_LIMIT
echo "Collective CPU quota: $TARPIT_CPU_LIMIT logical cores"
exec docker compose up -d --build
