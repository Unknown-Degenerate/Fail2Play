#include "paddle.h"
#include <stdio.h>
int main(void) {
    for (int seed=0; seed<24; ++seed) {
        struct paddle_game g;
        paddle_init(&g);
        for (int t=0; t<5000 && paddle_winner(&g)==NO_WINNER; ++t) {
            if ((t+seed)%7==0) paddle_move(&g, LEFT, (t/7+seed)%2==0 ? 1 : -1);
            paddle_ai(&g);
            paddle_tick(&g);
            printf("%d,%d,%d,%d,%d,%d,%u,%u,%u,%u,%u,%u,%u\n",
                g.paddles[0],g.paddles[1],g.x,g.y,g.dx,g.dy,g.points[0],g.points[1],
                (unsigned)g.returns[0],(unsigned)g.returns[1],(unsigned)g.rally,g.serve,g.phase);
        }
    }
}
