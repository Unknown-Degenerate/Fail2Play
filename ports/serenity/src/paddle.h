#ifndef F2P_PADDLE_H
#define F2P_PADDLE_H
#include <stdint.h>
enum { PADDLE_WIDTH = 36, PADDLE_HEIGHT = 14, PADDLE_HALF = 2, PADDLE_TARGET = 7, PADDLE_SERVE = 8 };
enum side { LEFT = 0, RIGHT = 1, NO_WINNER = -1 };
struct paddle_game {
    int paddles[2], x, y, dx, dy;
    unsigned points[2], serve, phase;
    uint16_t returns[2], rally;
};
void paddle_init(struct paddle_game *g);
enum side paddle_winner(const struct paddle_game *g);
void paddle_move(struct paddle_game *g, enum side side, int direction);
void paddle_ai(struct paddle_game *g);
void paddle_tick(struct paddle_game *g);
uint64_t paddle_score(const struct paddle_game *g, enum side side);
int paddle_intercept(const struct paddle_game *g, int steps);
#endif
