#include "crossing.h"
#include <assert.h>
#include <stdio.h>

static void water_and_barriers(void) {
    struct cross_game g;
    for (int right = 0; right <= 1; ++right) {
        cross_init(&g, 1);
        struct cross_lane water = {CROSS_WATER,10,1,0,63,right,0};
        g.lanes[6] = water;
        g.x = 12; g.y = CROSS_RELAY;
        cross_step(&g, MOVE_WAIT);
        g.tick = 0;
        cross_step(&g, MOVE_UP);
        assert(g.x == (unsigned)(right ? 13 : 11) && g.y == 6 && g.lives == 3);
        unsigned bad = 0;
        while (cross_glyph(&g,bad,6) != '~') ++bad;
        g.x = bad; g.y = CROSS_RELAY;
        cross_step(&g, MOVE_UP);
        assert(g.event == CROSS_DROWNED && g.y == CROSS_RELAY && g.lives == 2);
        g.lanes[6].mask = 1023;
        g.x = right ? CROSS_WIDTH-1 : 0; g.y = 6;
        cross_step(&g, MOVE_WAIT);
        assert(g.event == CROSS_SWEPT && g.y == CROSS_RELAY && g.lives == 1);
    }
    cross_init(&g, 1);
    g.lanes[6] = (struct cross_lane){CROSS_BARRIER,1,1,0,UINT64_C(1)<<12,1,0};
    g.x = 11; g.y = CROSS_RELAY;
    cross_step(&g,MOVE_UP);
    assert(g.x == 11 && g.y == CROSS_RELAY && g.moves == 0);
    cross_step(&g,MOVE_RIGHT);
    cross_step(&g,MOVE_UP);
    assert(g.x == 12 && g.y == 6 && g.moves == 2);
}
static void stages_and_scoring(void) {
    struct cross_game g;
    cross_init(&g, 42);
    unsigned road = 0, water = 0, barriers = 0;
    for (unsigned stage = 1; stage <= CROSS_STAGES; ++stage) {
        assert(g.stage == stage && g.phase == CROSS_PLAYING);
        for (unsigned y = 0; y < CROSS_HEIGHT; ++y) {
            struct cross_lane l = g.lanes[y];
            if (l.kind == CROSS_ROAD) ++road;
            if (l.kind == CROSS_WATER) ++water;
            if (l.kind == CROSS_BARRIER) ++barriers;
            assert(l.period && l.interval);
            for (unsigned x = 0; x < CROSS_WIDTH; ++x) assert(cross_glyph(&g,x,y));
        }
        assert(g.y == CROSS_HEIGHT-1);
        // Force the player onto the gate to exercise every stage's transition.
        g.x = g.gate; g.y = 0;
        cross_step(&g, MOVE_WAIT);
        assert(g.delivered == stage && g.event == CROSS_DELIVERY);
    }
    assert(g.phase == CROSS_WON && road && water && barriers);
    uint64_t tick = g.tick;
    cross_step(&g,MOVE_WAIT);
    assert(g.tick == tick);
}
int main(void) {
    water_and_barriers();
    stages_and_scoring();
    puts("Packet Crossing: raft drift, drowning, swept edges, barriers and 36 stage transitions passed");
}
