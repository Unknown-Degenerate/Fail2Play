-- Transient, container-local arena state. No peer IPs or player-provided values.
CREATE TABLE IF NOT EXISTS paddle_room (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    paired INTEGER NOT NULL DEFAULT 0 CHECK(paired IN (0,1)),
    left_at INTEGER,
    right_at INTEGER,
    left_move INTEGER NOT NULL DEFAULT 0,
    right_move INTEGER NOT NULL DEFAULT 0,
    next_tick INTEGER NOT NULL,
    state BLOB NOT NULL CHECK(length(state)=16),
    CHECK(paired=1 OR right_at IS NULL)
);
