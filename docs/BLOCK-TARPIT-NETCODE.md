# Block-Tarpit: rollback netcode assessment

Status: design assessment only, not an implemented feature.

## Existing architecture

SSH is the input and display transport. Both authoritative game loops run on
the same server, not on the player's computer. Players' own inputs are
applied by their server-side loop, while transactional SQLite matchmaking
exchanges well snapshots and accumulated ordinary/special garbage. The
registry poll interval is 250 ms; normal rendering is rate limited to 150 ms.
Polling both sides can contribute up to roughly two poll intervals of
waiting for a newly sent attack before it reaches the rival, in addition to
scheduling, rendering and SSH transport latency. These are configured
intervals, not a measured end-to-end latency result.

## Would rollback help?

Rollback typically predicts inputs and replays earlier simulation state
when delayed input arrives. Here the terminal has no local simulation to
predict and immediately display a move; a network round trip still exists.
The two wells interact primarily via discrete garbage events, not continuous
shared movement.

Potential benefits:

- A fixed authoritative simulation timeline could define deterministic
  ordering of closely spaced garbage and clears, independent of poll timing.
- With bounded state history and reproducible randomizer state, delayed
  server-side events could be reconciled rather than dropped or retargeted.
- Recorded events and checksums would improve replay and debugging.

Costs and risks:

- Retrospective garbage could alter a completed clear, special-formation
  eligibility, top-out, double scoring or the displayed result. A player
  cannot amend a move made in response to a now-incorrect SSH screen.
- The complete state would need to include the hidden rows, active and
  upcoming pieces, randomizer state, gravity/input timing, pending attacks,
  quad cycle and previous received formation. Existing display snapshots
  alone are insufficient and aggregate counters do not retain event order.
- Replaying must neither duplicate attacks nor persist provisional high
  scores. Match identity, reconnects and disconnects require explicit rules.
- Extra CPU, state history and synchronization work compete with the 10%
  shared host CPU budget. A fixed-window history and bounded replay budget
  would be mandatory. Replaying too much can magnify a local stall.
- Neither rollback nor a client-provided event timestamp eliminates SSH/TCP
  head-of-line blocking or tells the server when the physical key was pressed.
  Server receipt time, not supplied client timestamps, should be authoritative.

## Recommendation: authoritative discrete events first

Keep the working snapshot architecture while measuring real input-to-frame
latency, garbage send-to-receive latency (median and tail), SQLite contention,
CPU and frame sizes at two, four and 32 simultaneous players.

If warranted, introduce explicit match-generation IDs and monotonic event
sequence numbers; queue each attack once, acknowledge once and apply at a
defined simulation boundary. Keep the local player responsive and use a
bounded queue/history. Prefer a shorter event-delivery path or a single
bounded authoritative match actor over replaying players' already-rendered
moves. Test reduced poll intervals against actual server load before changing
defaults; they may increase database contention.

Only prototype rollback on a separate development branch if measured
late-event inconsistency remains a problem. Define the maximum supported
history, deterministic replay hash and late-event policy first; compare
latency, fairness, CPU usage, top-outs, formation selection, score commits
and recovery against the existing implementation. Do not enable it by
default without a measured improvement, and do not introduce new network
listeners or expose client-controlled state.
