-- Counter v3: stable catalog ID and persisted campaign permutation.
CREATE TABLE IF NOT EXISTS counter_room (
    id INTEGER PRIMARY KEY CHECK(id = 1),
    layout_version INTEGER NOT NULL CHECK(layout_version = 3),
    revision INTEGER NOT NULL CHECK(revision >= 0),
    level_index INTEGER NOT NULL CHECK(level_index >= 0 AND level_index < 474)
);
CREATE TABLE IF NOT EXISTS counter_crates (
    position INTEGER PRIMARY KEY CHECK(position >= 0 AND position < 384)
);
CREATE TABLE IF NOT EXISTS counter_players (
    id INTEGER PRIMARY KEY AUTOINCREMENT CHECK(id > 0),
    position INTEGER NOT NULL UNIQUE CHECK(position >= 0 AND position < 384),
    seen INTEGER NOT NULL CHECK(seen >= 0)
);
CREATE TABLE IF NOT EXISTS counter_reset_log (
    revision INTEGER PRIMARY KEY CHECK(revision >= 0),
    player_id INTEGER NOT NULL CHECK(player_id > 0),
    reset_at INTEGER NOT NULL CHECK(reset_at >= 0)
);
CREATE TABLE IF NOT EXISTS counter_order (
    step INTEGER PRIMARY KEY CHECK(step >= 0 AND step < 474),
    level_index INTEGER NOT NULL UNIQUE CHECK(level_index >= 0 AND level_index < 474)
);
