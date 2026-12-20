-- The Counter uses its own persistent database; no legacy score migration.
-- Version 1 is tied to the original 13x9 room. A layout change needs migration.
CREATE TABLE IF NOT EXISTS counter_room (
    id INTEGER PRIMARY KEY CHECK(id = 1),
    layout_version INTEGER NOT NULL CHECK(layout_version = 1),
    revision INTEGER NOT NULL CHECK(revision >= 0)
);
CREATE TABLE IF NOT EXISTS counter_crates (
    position INTEGER PRIMARY KEY CHECK(position >= 0 AND position < 117)
);
CREATE TABLE IF NOT EXISTS counter_players (
    id INTEGER PRIMARY KEY AUTOINCREMENT CHECK(id > 0),
    position INTEGER NOT NULL UNIQUE CHECK(position >= 0 AND position < 117),
    seen INTEGER NOT NULL CHECK(seen >= 0)
);
CREATE TABLE IF NOT EXISTS counter_reset_log (
    revision INTEGER PRIMARY KEY CHECK(revision >= 0),
    player_id INTEGER NOT NULL CHECK(player_id > 0),
    reset_at INTEGER NOT NULL CHECK(reset_at >= 0)
);
