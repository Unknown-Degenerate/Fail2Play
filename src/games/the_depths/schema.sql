-- Separate database, version 1. Every world mutation is a single transaction.
CREATE TABLE IF NOT EXISTS depths_world (
    id INTEGER PRIMARY KEY CHECK(id=1),
    seed INTEGER NOT NULL CHECK(seed>=0),
    revision INTEGER NOT NULL CHECK(revision>=0),
    tick INTEGER NOT NULL CHECK(tick>=0),
    next_id INTEGER NOT NULL CHECK(next_id>0),
    unlocked INTEGER NOT NULL CHECK(unlocked IN (0,1)),
    pet INTEGER NOT NULL CHECK(pet>=0 AND pet<435),
    owner INTEGER CHECK(owner>0)
);
CREATE TABLE IF NOT EXISTS depths_players (
    id INTEGER PRIMARY KEY CHECK(id>0),
    position INTEGER NOT NULL UNIQUE CHECK(position>=0 AND position<435),
    hp INTEGER NOT NULL CHECK(hp BETWEEN 1 AND 12),
    hunger INTEGER NOT NULL CHECK(hunger BETWEEN 0 AND 40),
    food INTEGER NOT NULL CHECK(food BETWEEN 0 AND 8),
    has_key INTEGER NOT NULL CHECK(has_key IN (0,1)),
    blade INTEGER NOT NULL CHECK(blade IN (0,1)),
    score INTEGER NOT NULL CHECK(score BETWEEN 0 AND 1000000000),
    turns INTEGER NOT NULL CHECK(turns>=0),
    seen INTEGER NOT NULL CHECK(seen>=0)
);
CREATE TABLE IF NOT EXISTS depths_enemies (
    id INTEGER PRIMARY KEY CHECK(id BETWEEN 0 AND 5),
    position INTEGER NOT NULL UNIQUE CHECK(position BETWEEN 0 AND 434),
    hp INTEGER NOT NULL CHECK(hp BETWEEN 1 AND 3)
);
CREATE TABLE IF NOT EXISTS depths_items (
    position INTEGER NOT NULL CHECK(position BETWEEN 0 AND 434),
    kind INTEGER NOT NULL CHECK(kind BETWEEN 0 AND 2),
    qty INTEGER NOT NULL CHECK(qty BETWEEN 1 AND CASE WHEN kind=0 THEN 8 ELSE 1 END),
    PRIMARY KEY(position,kind)
);
CREATE TABLE IF NOT EXISTS depths_corpses (
    player_id INTEGER PRIMARY KEY CHECK(player_id>0),
    position INTEGER NOT NULL CHECK(position BETWEEN 0 AND 434),
    tick INTEGER NOT NULL CHECK(tick>=0)
);
