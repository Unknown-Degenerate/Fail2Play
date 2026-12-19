#!/bin/sh
set -eu
cd "$(dirname "$0")"
case "${1:-all}" in
    block-tarpit|rogue-access|the-counter|the-depths|nethack|packet-paddle|brute-force-bricks|packet-crossing|port-invaders|brogue-ce|angband|all) game="${1:-all}";;
    *) echo "Usage: $0 [all|block-tarpit|rogue-access|the-counter|the-depths|nethack|packet-paddle|brute-force-bricks|packet-crossing|port-invaders]" >&2; exit 2;;
esac
# A per-game top 100, not a comparison of incompatible game scores.
exec docker compose exec -T fail2play sqlite3 -header -column /data/highscores.sqlite3 "WITH combined AS (SELECT 'block-tarpit' AS game_id,source_ip,score,0 AS depth,duration_seconds,'legacy' AS outcome,updated_at FROM high_score UNION ALL SELECT game_id,source_ip,score,depth,duration_seconds,outcome,updated_at FROM game_high_score), ranked AS (SELECT *,ROW_NUMBER() OVER(PARTITION BY game_id ORDER BY score DESC,depth DESC,duration_seconds DESC,updated_at DESC,source_ip) AS rank FROM combined) SELECT game_id,rank,source_ip,score,depth,duration_seconds,outcome,datetime(updated_at,'unixepoch') AS updated_utc FROM ranked WHERE rank<=100 AND ('$game'='all' OR game_id='$game') ORDER BY game_id,rank;"
