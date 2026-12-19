# Block-Tarpit operator bot lab

The **survivor** test pilot now uses a Seer-derived three-ply search.
Divine Smite uses the same search with a victory-focused objective and
a configurable random-placement rate. It remains the final defensive opponent. Neither
operator test changes the live detector, creates a matchmaking entry,
nor saves a player score.

## Observe the survivor in the actual session

From a local operator terminal:

```sh
cargo build --release --locked
BOT_SEED=17 FAIL2PLAY_SURVIVOR_TEST=1 target/release/fail2play --game block-tarpit
```

This uses the real gameplay loop, real clock and normal defensive opponents.
The pilot tries to survive rather than guarantee a win. Stop with Ctrl-C.
The final operator-only summary records the seed and defensive waves
entered/survived, along with the ordinary elapsed time, rows and score.
Change BOT_SEED to test independent runs.

The prior aggressive pilot is still available with FAIL2PLAY_MASTER_TEST=1.

## Round-robin and solo evaluation

```sh
report="$HOME/Downloads/Fail2Play-bot-lab-$(date -u +%Y%m%dT%H%M%SZ).csv"
BOT_LAB_TRIALS=3 BOT_LAB_SECONDS=300 BOT_LAB_KEY_MS=45 \
  FAIL2PLAY_BOT_LAB="$report" target/release/fail2play --game block-tarpit
printf 'Report: %s\n' "$report"
```

Use a fresh filename. The lab refuses to overwrite existing records.
The lab runs sequentially, without rendering, sleeping, or accessing
match/score databases. It uses the shared game engine, including actual
rotation, hidden rows, cascade gravity, scoring, attack cycle and garbage.

The 13 configurations are:

- Spectator styles: steady, hunter, seer (diluted), and seer-pure (unchanged local baseline).
- Defensive tiers 1–5, using their usual placement policies/cadences.
- Divine Smite (tier 6), using the calibrated 60 ms whole-piece cadence; divine-smite-legacy retains the old policy and 180 ms cadence.
- Master-pilot, using the live aggressive key planner.
- Survivor, using the new endurance key planner.

Each seed runs 13 solo trials and 91 unordered duels (including 13
self-matches as a symmetry check). All start with identical piece-stream
seeds within a pair; attacks generated at the same virtual time are
exchanged together. Policies receive normal gravity except calibrated
tier six, which places whole pieces with no independent gravity tick. Defensive tier
placement intervals are preserved, but their 90-second production wave
timeout is intentionally disabled in the lab. Key-driven styles share
the specified key interval. The lab does not apply the live detection
system during isolated solo or paired trials; the live pilot command
above evaluates that separately.

The default three seeds therefore produce 312 trial rows. Virtual
elapsed time is measured independently of CPU or wall-clock runtime.
For a shorter survey, use BOT_LAB_TRIALS=1 BOT_LAB_SECONDS=120.
For sustained survival, increase BOT_LAB_SECONDS up to 3600. The time cap
is an experiment boundary, never a win, death or in-game limit. Surviving
bots are right-censored at the cap or at the opponent's top-out.
BOT_LAB_SEED selects the first seed; BOT_LAB_KEY_MS accepts 20–250 ms.
BOT_LAB_SEER_NOISE_PCT and BOT_LAB_SMITE_NOISE_PCT accept 0–100 (defaults: 5 and 0 respectively).
The rate is sampled once per piece; random decisions choose legal placements,
not arbitrary keypresses. Zero disables dilution. The unchanged seer-pure
and divine-smite-legacy baselines are never diluted. Both rates are saved
in the CSV.

The tournament may take significant CPU time depending on search depth
and trial count. Ctrl-C stops it; completed rows are flushed immediately.

### Report fields

Each row includes mode, seed, two policy names, outcome, virtual elapsed
milliseconds, key interval, experiment cap, actual wall-clock milliseconds,
and each side's pieces, rows, score, quads, ordinary garbage requested,
legacy special formations requested, exact cascade rows requested and
top-out flag. Solo rows leave the unused opponent fields blank.
Report time-limit survival as **at least** the recorded virtual duration,
not an observed death. A duel winner need not be the best solo survivor.

Send the CSV and the live survivor's final summary for analysis. No
tournament or endurance runs have been executed by the maintainer in this
revision; actual ranking and effectiveness remain to be measured.

### Adaptive Survivor pacing
The Survivor pilot uses 55 ms between actions alone and 20 ms against an opponent. The lab uses the same intervals; other keyboard styles retain BOT_LAB_KEY_MS. New CSV columns a_action_ms and b_action_ms record effective cadence (tier bots place whole pieces per action). Compare new runs separately from the old 45 ms fixed-cadence results. The first five defense tiers retain their existing timing.

### Operator results, 2026-12-19 (old fixed-cadence runs)

Two reports of 231 rows each use identical seeds (17, 7936, 15855) and
45 ms keyboard cadence. The five-minute run and extended one-hour run are
not six independent seeds; compare the longer run separately. Excluding
self-matches, each policy has 30 duels. All 165 cross-policy duels in the
one-hour report ended with a winner.

| Policy | Wins / 30 | Median solo seconds |
|---|---:|---:|
| seer | 30 | >=3600 |
| steady | 22 | 2334.95 |
| hunter | 22 | 581.535 |
| master-pilot | 21 | 77.085 |
| divine-smite | 18 | 73.95 |
| survivor | 14 | 108.99 |
| defense-3 | 9 | 79.05 |
| defense-5 | 9 | 33.15 |
| defense-4 | 8 | 52.7 |
| defense-1 | 7 | 147.05 |
| defense-2 | 5 | 48.45 |

Survivor's solo times were 108.99, 587.35 and 13.6 seconds: not a reliable
endurance champion. Seer survived the entire hour for all three seeds and
won all 30 duels. The live Survivor report recorded 310 rows, 806 pieces,
72 seconds, two defensive waves entered and one survived. The new pacing
is an experiment, not a demonstrated improvement. If endurance still fails,
evaluate a Seer-derived survival policy while retaining Divine Smite as-is.


### Adaptive-pacing report, 2026-12-19

The later five-minute and one-hour CSVs again used the same three seeds.
In the one-hour report, Seer won 28 of 30 cross-policy duels and reached
the one-hour solo cap on every seed. Survivor won 22, lost six and drew
two; its solo durations were 136.62, 718.25 and 16.15 seconds (median
136.62 seconds). Pacing alone did not provide consistent endurance.

### Three-ply successor

Survivor and the new Divine Smite examine the active piece, the visible
preview, and each of the seven possible third tetrominoes. The first two
plies use bounded beams of six and two candidate placements; the third
evaluates reachable landings, weighting the mean and worst-case outcome.
They do not peek at the unseen piece stream. Survivor prioritizes a low,
clean stack; Smite prioritizes victory without a specific quad preference.
Survivor retains 55 ms solo and 20 ms duel action intervals. In the initial
preview, Smite retained its historical 180 ms tier-six cadence and both bots
used a 5% chance per piece to choose a random legal landing;
seer-pure retains the original deterministic foresight as a local benchmark.

The 5% rates are starting hypotheses, not measured optimal values. Run
the new roster and compare noise rates, survival and CPU time before
adjusting them. No new tournament was run during implementation.

### Operator report after v0.18.1

The one-hour 312-row report across three seeds had Survivor 35/36 wins
and three capped solo runs; Seer Pure 34/36; Divine Smite 22/36; legacy
Smite 19/36; Seer at 5% dilution 14/36. Smite lost all three duels against
Survivor. Different action intervals confound strategy-only comparisons.

### Focused Divine Smite calibration (v1.0 RC)

```sh
cargo build --release --locked
report="$HOME/Downloads/Fail2Play-smite-$(date -u +%Y%m%dT%H%M%SZ).csv"
SMITE_SWEEP_TRIALS=3 SMITE_SWEEP_SECONDS=90 \
  FAIL2PLAY_SMITE_SWEEP="$report" target/release/fail2play --game block-tarpit
python3 scripts/rank-smite-sweep.py "$report"
```

24 configurations: 60/90/120/180 ms per piece, 0/1/5% random legal
placements, and 100/150% line-reward weights. Five opponents (Survivor,
Seer Pure, Seer at 5%, Hunter, Master Pilot), three seeds, 360 duels.
Uses real garbage/cascade and preview policy, no extra gravity for the
whole-piece Smite (matching live defense). The 90-second cap represents
active duel time, not the intro. CSV records actual process CPU time for
Smite steps and both bots combined, max step CPU time and wall time.
Projected one-core percentage = 100 * Smite CPU seconds / virtual seconds.
It excludes terminal, SSH and database overhead and is not a measured
host utilization percentage. Rank hard-opponent wins first, total wins
second, median winning time third, then projected average CPU. The
default ranking screens out >10% of one core or a step longer than the
placement interval (conservative screening, not the host quota).

Validate the best configurations on independent seeds (BOT_LAB_SEED=19001).
Do not promote the calibrated release candidate to production until live CPU load passes.

### Calibration and independent validation (v1.0.0-rc.2)

Operator CSVs: Fail2Play-smite-20261219T205528Z.csv (360 duels, seeds
17, 7936, 15855) and Fail2Play-smite-validation-20261219T210447Z.csv
(600 duels, independent seeds 19001, 26920, 34839, 42758, 50677).

| Profile (ms / noise / reward) | Calibration wins | Validation wins |
| --- | ---: | ---: |
| 60 / 0% / 100% | 15/15 | 25/25 |
| 60 / 0% / 150% | 15/15 | 23/25 |
| 60 / 1% / 100% | 14/15 | 23/25 |
| 60 / 1% / 150% | 13/15 | 24/25 |
| 180 / 5% / 100% (previous default) | 5/15 | 5/25 |

Select 60 ms, 0% random landings, 100% of the original victory reward.
All five opponents were beaten on all eight seeds (including 16/16
against Survivor and Seer Pure). Combined median victory time 15.345 s;
longest 89.910 s (45.405 s on validation alone). Measured Smite processing
time 17.582603 CPU seconds for 884.010 virtual seconds = 1.989% of one
logical CPU; max single-step CPU 6.541 ms. The validation-only projected
rate is 2.033%. On a 22-logical-CPU host, 32 active Smite opponents would
project to 2.89% host CPU from Smite processing alone, excluding SSH,
rendering, database access, user gameplay and all other services.

The stage-six live implementation now uses this calibrated profile; the
legacy 180 ms comparison is unchanged. Ordinary bot lab stage six also
uses whole-piece timing without extra gravity, matching the focused sweep
and real defense opponent. Seer and tiers one through five are unchanged.
The live wave cap and normal disconnection remain unchanged. No claim of
guaranteed victory on unseen seeds, or of verified aggregate host usage.
