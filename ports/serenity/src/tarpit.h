#ifndef F2P_TARPIT_H
#define F2P_TARPIT_H
#include <stdint.h>
#include "move.h"
enum { BT_WIDTH=10, BT_VISIBLE=16, BT_VANISH=4, BT_HEIGHT=20, BT_CELLS=200,
       BT_KINDS=7, BT_GARBAGE=8, BT_TICK_MS=850 };
typedef uint8_t bt_grid[BT_HEIGHT][BT_WIDTH];
struct bt_cell { int x,y; };
struct bt_piece { int x,y; struct bt_cell cells[4]; unsigned kind; };
struct bt_game {
    bt_grid board,bonds;
    struct bt_piece active;
    unsigned next_kind,cascade_bonus,quads;
    int last_formation,versus,attack_received,dead;
    uint64_t drawn[BT_KINDS],state,garbage_state,rows,placed,versus_rows,versus_placed,multi_clear_bonus;
};
struct bt_attack { unsigned lines,patterns,cascade; };
extern const struct bt_cell bt_shapes[BT_KINDS][4];
extern const char bt_names[];
void bt_init(struct bt_game *g,uint64_t seed);
int bt_fits(const struct bt_game *g,const struct bt_piece *p);
int bt_shift(struct bt_game *g,int dx,int dy);
void bt_rotate(struct bt_game *g,int clockwise);
unsigned bt_clear(struct bt_game *g);
unsigned bt_lock(struct bt_game *g);
unsigned bt_step(struct bt_game *g);
unsigned bt_drop(struct bt_game *g);
unsigned bt_action(struct bt_game *g,enum move action);
uint64_t bt_score(const struct bt_game *g);
unsigned bt_cell_at(const struct bt_game *g,unsigned x,unsigned y,int *active);
void bt_insert_mask(struct bt_game *g,unsigned mask);
struct bt_attack bt_attacks(struct bt_game *g,unsigned cleared);
void bt_receive(struct bt_game *g,struct bt_attack attack);
void bt_place(bt_grid b,bt_grid bonds,const struct bt_piece *p,unsigned kind);
unsigned bt_cascade(bt_grid b,bt_grid bonds,unsigned *bonus);
void bt_pose(struct bt_piece *p,unsigned kind);
uint64_t bt_random(uint64_t *state);
#endif
