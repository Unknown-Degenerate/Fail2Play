#ifndef F2P_COUNTER_H
#define F2P_COUNTER_H
#include <stdint.h>
#include "move.h"
enum { COUNTER_WIDTH = 24, COUNTER_HEIGHT = 16, COUNTER_CELLS = 384, COUNTER_LEVELS = 474 };
struct counter_game {
    unsigned width, height, player, crates, level;
    char tiles[COUNTER_CELLS];
    unsigned char occupied[COUNTER_CELLS];
};
int counter_load(struct counter_game *g, unsigned level);
int counter_move(struct counter_game *g, enum move direction);
unsigned counter_covered(const struct counter_game *g);
char counter_glyph(const struct counter_game *g, unsigned pos);
void counter_order(unsigned order[COUNTER_LEVELS]);
#endif
