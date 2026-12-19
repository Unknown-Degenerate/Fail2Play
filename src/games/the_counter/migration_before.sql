-- Execute in the same immediate transaction as the new schema and migration_after.
ALTER TABLE counter_room RENAME TO counter_room_v1;
ALTER TABLE counter_crates RENAME TO counter_crates_v1;
ALTER TABLE counter_players RENAME TO counter_players_v1;
