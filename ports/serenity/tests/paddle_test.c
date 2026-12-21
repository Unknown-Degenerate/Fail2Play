#include "paddle.h"
#include <assert.h>
#include <stdio.h>

static void serve_and_reflection(void) {
    struct paddle_game g; paddle_init(&g);
    for (unsigned i=0; i<PADDLE_SERVE; ++i) {
        paddle_tick(&g); assert(g.x==PADDLE_WIDTH/2 && g.y==PADDLE_HEIGHT/2);
    }
    g.y=0;g.dy=-1;paddle_tick(&g);assert(g.y==1 && g.dy==1);
    g.y=PADDLE_HEIGHT-1;g.dy=1;paddle_tick(&g);assert(g.y==PADDLE_HEIGHT-2 && g.dy==-1);
}
static void steering_returns(void) {
    for (int off=-PADDLE_HALF;off<=PADDLE_HALF;++off) {
        struct paddle_game g;paddle_init(&g);g.serve=0;g.x=1;g.dx=-1;g.dy=0;g.y=g.paddles[LEFT]+off;
        paddle_tick(&g);
        assert(g.x==0 && g.dx==1 && g.dy==(off>0)-(off<0));
        assert(g.returns[LEFT]==1 && g.rally==1 && paddle_score(&g,LEFT)==5);
    }
}
static void points_winner(void) {
    struct paddle_game g;paddle_init(&g);
    for(unsigned n=1;n<=PADDLE_TARGET;++n) {
        g.serve=0;g.x=PADDLE_WIDTH-2;g.y=0;g.dx=1;g.dy=0;paddle_tick(&g);
        assert(g.points[LEFT]==n && g.x==PADDLE_WIDTH/2);
    }
    assert(paddle_winner(&g)==LEFT && paddle_score(&g,LEFT)==950);
    int p=g.paddles[LEFT];paddle_move(&g,LEFT,-1);paddle_tick(&g);assert(p==g.paddles[LEFT]);
}
static void match_skill(void) {
    struct paddle_game g;paddle_init(&g);
    for (int t=0;t<5000 && paddle_winner(&g)==NO_WINNER;++t) {
        paddle_ai(&g);paddle_tick(&g);
    }
    assert(paddle_winner(&g)==RIGHT && g.points[LEFT]==0);
    paddle_init(&g);
    for (int t=0;t<5000 && paddle_winner(&g)==NO_WINNER;++t) {
        if (g.dx<0) {
            int target=paddle_intercept(&g,g.x);
            if (target<PADDLE_HALF)target=PADDLE_HALF;
            if (target>PADDLE_HEIGHT-1-PADDLE_HALF)target=PADDLE_HEIGHT-1-PADDLE_HALF;
            paddle_move(&g,LEFT,target-g.paddles[LEFT]);
        }
        paddle_ai(&g);paddle_tick(&g);
        assert(g.x>=0 && g.x<PADDLE_WIDTH && g.y>=0 && g.y<PADDLE_HEIGHT);
    }
    assert(paddle_winner(&g)==LEFT && g.returns[LEFT]>0 && paddle_score(&g,LEFT)>=950);
}
static void bounds_saturation(void) {
    struct paddle_game g;paddle_init(&g);
    for(int i=0;i<100;++i){paddle_move(&g,LEFT,-1);paddle_move(&g,RIGHT,1);}
    assert(g.paddles[LEFT]==PADDLE_HALF && g.paddles[RIGHT]==PADDLE_HEIGHT-1-PADDLE_HALF);
    g.serve=0;g.x=1;g.y=g.paddles[LEFT];g.dx=-1;g.dy=0;g.returns[LEFT]=g.rally=UINT16_MAX;
    paddle_tick(&g);assert(g.returns[LEFT]==UINT16_MAX && g.rally==UINT16_MAX);
}
int main(void) {
    serve_and_reflection();steering_returns();points_winner();match_skill();bounds_saturation();
    puts("Packet Paddle: 5 model tests passed");
    return 0;
}
