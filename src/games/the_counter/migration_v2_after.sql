INSERT INTO counter_room(id,layout_version,revision,level_index)
    SELECT id,3,revision+1,level_index FROM counter_room_v2;
-- Stop old memberships without resetting AUTOINCREMENT or reset history.
DELETE FROM counter_players;
DROP TABLE counter_room_v2;
