#ifndef F2P_CROSSING_H
#define F2P_CROSSING_H
#include <stdint.h>
#include "move.h"
enum { CROSS_WIDTH = 33, CROSS_HEIGHT = 15, CROSS_RELAY = 7, CROSS_STAGES = 36 };
enum cross_kind { CROSS_SAFE, CROSS_ROAD, CROSS_WATER, CROSS_BARRIER };
enum cross_phase { CROSS_PLAYING, CROSS_WON, CROSS_LOST };
enum cross_event { CROSS_NONE, CROSS_TRAFFIC, CROSS_DROWNED, CROSS_SWEPT, CROSS_CHECKPOINT, CROSS_DELIVERY };
struct cross_lane {
    enum cross_kind kind;
    unsigned period, interval, offset;
    uint64_t mask;
    int right, pulsed;
};
struct cross_game {
    unsigned x, y, gate, stage, lives, delivered, furthest;
    uint64_t tick, moves, score, seed;
    int checkpoint;
    enum cross_phase phase;
    enum cross_event event;
    struct cross_lane lanes[CROSS_HEIGHT];
};
void cross_init(struct cross_game *g, uint64_t seed);
void cross_step(struct cross_game *g, enum move move);
char cross_glyph(const struct cross_game *g, unsigned x, unsigned y);
const char *cross_title(const struct cross_game *g);
#endif
