#!/bin/sh
# Ignore all SSH-supplied arguments; this is the account's only executable shell.
export TARPIT_SCORE_DB=/data/highscores.sqlite3
export TARPIT_MATCH_DB=/run/tarpit/matches.sqlite3
export TARPIT_COUNTER_DB=/data/counter.sqlite3
export TARPIT_DEPTHS_DB=/data/depths.sqlite3
export TARPIT_PADDLE_DB=/run/tarpit/paddle.sqlite3

# The executable also enables keypress mode for every game, including direct
# local invocations. This wrapper provides an extra PTY guard and restoration.
# No PTY: scripted streams are still accepted, but an interactive SSH client
# must allocate a PTY to prevent its own terminal from buffering input.
if [ -t 0 ]; then
    saved="$(stty -g <&0)" || { echo "Cannot read PTY settings" >&2; exit 1; }
    trap 'stty "$saved" <&0 2>/dev/null || true' 0
    if ! stty -icanon -echo -isig -iexten -ixon -ixoff min 1 time 0 <&0; then
        echo "Cannot enable immediate keypress input" >&2
        exit 1
    fi
    /usr/local/bin/fail2play
    exit $?
fi

exec /usr/local/bin/fail2play
