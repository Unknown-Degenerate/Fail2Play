CREATE TABLE IF NOT EXISTS match_player (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    heartbeat_ms INTEGER NOT NULL,
    board BLOB NOT NULL CHECK(length(board) = 200),
    score INTEGER NOT NULL CHECK(score >= 0),
    lines INTEGER NOT NULL CHECK(lines >= 0),
    partner INTEGER,
    pause_until_ms INTEGER NOT NULL DEFAULT 0,
    incoming INTEGER NOT NULL DEFAULT 0 CHECK(incoming BETWEEN 0 AND 32),
    incoming_patterns INTEGER NOT NULL DEFAULT 0 CHECK(incoming_patterns BETWEEN 0 AND 4),
    incoming_cascades INTEGER NOT NULL DEFAULT 0 CHECK(incoming_cascades BETWEEN 0 AND 1048575)
);
CREATE INDEX IF NOT EXISTS match_waiting ON match_player(partner,id);
