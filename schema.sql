CREATE TABLE IF NOT EXISTS high_score (
    source_ip TEXT PRIMARY KEY,
    score INTEGER NOT NULL CHECK(score >= 0),
    duration_seconds INTEGER NOT NULL CHECK(duration_seconds >= 0),
    updated_at INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS high_score_rank
  ON high_score(score DESC, duration_seconds DESC, updated_at DESC, source_ip);

-- New titles use a separate per-game record. Legacy Block-Tarpit rows remain untouched.
CREATE TABLE IF NOT EXISTS game_high_score (
    game_id TEXT NOT NULL,
    source_ip TEXT NOT NULL,
    score INTEGER NOT NULL CHECK(score >= 0),
    depth INTEGER NOT NULL CHECK(depth >= 0),
    duration_seconds INTEGER NOT NULL CHECK(duration_seconds >= 0),
    outcome TEXT NOT NULL CHECK(outcome IN ('playing','dead','cleared','quit','disconnect','output_error')),
    updated_at INTEGER NOT NULL,
    PRIMARY KEY (game_id, source_ip)
);
CREATE INDEX IF NOT EXISTS game_high_score_rank
 ON game_high_score(game_id,score DESC,depth DESC,duration_seconds DESC,updated_at DESC,source_ip);
