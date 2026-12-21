// C translation of src/games/packet_paddle/model.rs (solo simulation).
#include "paddle.h"
#include <stdlib.h>

static int sign(int x) { return (x > 0) - (x < 0); }
static int clamp(int x) {
    if (x < PADDLE_HALF) return PADDLE_HALF;
    if (x > PADDLE_HEIGHT - 1 - PADDLE_HALF) return PADDLE_HEIGHT - 1 - PADDLE_HALF;
    return x;
}
static void increment(uint16_t *x) { if (*x != UINT16_MAX) ++*x; }
void paddle_init(struct paddle_game *g) {
    *g = (struct paddle_game){
        .paddles = {PADDLE_HEIGHT/2, PADDLE_HEIGHT/2},
        .x = PADDLE_WIDTH/2, .y = PADDLE_HEIGHT/2, .dx = 1, .dy = 1,
        .serve = PADDLE_SERVE
    };
}
enum side paddle_winner(const struct paddle_game *g) {
    if (g->points[LEFT] >= PADDLE_TARGET) return LEFT;
    if (g->points[RIGHT] >= PADDLE_TARGET) return RIGHT;
    return NO_WINNER;
}
void paddle_move(struct paddle_game *g, enum side side, int direction) {
    if ((side == LEFT || side == RIGHT) && paddle_winner(g) == NO_WINNER)
        g->paddles[side] = clamp(g->paddles[side] + sign(direction)*2);
}
uint64_t paddle_score(const struct paddle_game *g, enum side side) {
    if (side != LEFT && side != RIGHT) return 0;
    return UINT64_C(100) * g->points[side] + UINT64_C(5) * g->returns[side]
        + (paddle_winner(g) == side ? 250 : 0);
}
int paddle_intercept(const struct paddle_game *g, int steps) {
    int y = g->y, dy = g->dy;
    for (int i = 0; i < steps; ++i) {
        if (y + dy < 0 || y + dy >= PADDLE_HEIGHT) dy = -dy;
        y += dy;
    }
    return y;
}
void paddle_ai(struct paddle_game *g) {
    if (g->phase != 0 || paddle_winner(g) != NO_WINNER) return;
    const int error[] = {0, 1, -1, 3, -3};
    unsigned index = ((unsigned)g->returns[LEFT] + g->returns[RIGHT]
                      + g->points[LEFT] + g->points[RIGHT]) % 5;
    int target = g->dx > 0 ? clamp(paddle_intercept(g, PADDLE_WIDTH-1-g->x) + error[index])
        : PADDLE_HEIGHT/2;
    g->paddles[RIGHT] = clamp(g->paddles[RIGHT] + sign(target-g->paddles[RIGHT]));
}
void paddle_tick(struct paddle_game *g) {
    if (paddle_winner(g) != NO_WINNER) return;
    g->phase = (g->phase + 1) % 3;
    if (g->serve > 0) { --g->serve; return; }
    if (g->y + g->dy < 0 || g->y + g->dy >= PADDLE_HEIGHT) g->dy = -g->dy;
    g->x += g->dx;
    g->y += g->dy;
    enum side side;
    if (g->x == 0) side = LEFT;
    else if (g->x == PADDLE_WIDTH - 1) side = RIGHT;
    else return;
    const int offset = g->y - g->paddles[side];
    if (abs(offset) <= PADDLE_HALF) {
        g->dx = -g->dx;
        g->dy = sign(offset);
        increment(&g->returns[side]);
        increment(&g->rally);
    } else {
        ++g->points[side == LEFT ? RIGHT : LEFT];
        g->x = PADDLE_WIDTH/2;
        g->y = PADDLE_HEIGHT/2;
        g->dy = (g->points[LEFT] + g->points[RIGHT]) % 2 == 0 ? 1 : -1;
        g->serve = PADDLE_SERVE;
        g->rally = 0;
    }
}
