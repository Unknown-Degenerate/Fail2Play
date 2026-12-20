# Changelog

## Unreleased

- Block-Tarpit rewards multi-row clears and cascades with increasing points; duel points remain doubled. Existing high scores are retained.
- Remove development-only documentation and centralize disposable session setup.

## v1.0.0

Eleven-game UTC carousel: eight original terminal games and three separately
launched native roguelike adapters. The release candidate series included
immediate-keypress and confinement checks, persistence testing, automatic
matchmaking and calibrated Block-Tarpit defensive play. Public deployment
remains a separate acceptance decision. Documentation includes the
GPL-3.0-or-later license, upstream notices, prerequisites, formation
references and outstanding verification work.

See [CPU measurements](docs/BOT-BENCHMARK.md) and the
[Block-Tarpit calibration](docs/BLOCK-TARPIT-BOT-LAB.md).

## Pre-1.0 development

- v0.6–0.7: Daily dispatcher, Rogue Access, multiplayer falling-block play
  and hidden playfield rows.
- v0.9–0.12: The Counter, The Depths, NetHack and Packet Paddle.
- v0.13–0.16: Brute Force Bricks, defensive opponents, bot load testing,
  Packet Crossing, Port Invaders and expanded campaigns.
- v0.17–0.18: Brogue CE and Angband native adapters, eleven-game integration.
