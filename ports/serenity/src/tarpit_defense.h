#ifndef F2P_TARPIT_DEFENSE_H
#define F2P_TARPIT_DEFENSE_H
#include "tarpit.h"
enum { BT_SAMPLES=64, BT_INTRO_MS=2400, BT_WAVE_MS=90000, BT_COOLDOWN_MS=30000 };
struct bt_sample { uint64_t at,placed,rows; };
struct bt_defense {
    struct bt_game opponent;
    struct bt_sample samples[BT_SAMPLES];
    unsigned head,len,tier,survived;
    int master_sent;
    uint64_t seed,rng,solo,last,started,next,next_sample;
};
void bt_defense_init(struct bt_defense *d,uint64_t seed);
int bt_defense_observe(struct bt_defense *d,struct bt_game *g,uint64_t now);
int bt_defense_paused(const struct bt_defense *d,uint64_t now);
void bt_defense_attack(struct bt_defense *d,struct bt_game *g,unsigned cleared);
int bt_defense_step(struct bt_defense *d,struct bt_game *g,uint64_t now);
unsigned bt_bot_place(struct bt_game *g,unsigned tier,uint64_t *rng);
#endif
