-- Level zero is byte-for-byte compatible in geometry and position encoding.
INSERT INTO counter_room(id,layout_version,revision,level_index)
    SELECT id,2,revision+1,0 FROM counter_room_v1;
INSERT INTO counter_crates(position) SELECT position FROM counter_crates_v1;
-- Old processes must not retain memberships across a binary/schema upgrade.
-- Preserve the ID allocation sequence to prevent an old ID claiming a new seat.
INSERT INTO sqlite_sequence(name,seq)
    SELECT 'counter_players',seq FROM sqlite_sequence WHERE name='counter_players_v1';
DROP TABLE counter_room_v1;
DROP TABLE counter_crates_v1;
DROP TABLE counter_players_v1;
