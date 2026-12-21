#include "crossing.h"
#include <assert.h>
#include <inttypes.h>
#include <stdio.h>
static void emit(const struct cross_game *g, uint64_t seed, char key) {
    uint64_t hash = UINT64_C(14695981039346656037);
    for (unsigned y = 0; y < CROSS_HEIGHT; ++y)
        for (unsigned x = 0; x < CROSS_WIDTH; ++x)
            hash = (hash ^ (unsigned char)cross_glyph(g,x,y))*UINT64_C(1099511628211);
    printf("%" PRIu64 " %c %u %u %u %u %u %u %" PRIu64 " %" PRIu64 " %" PRIu64 " %d %d %" PRIu64 "\n",
           seed,key,g->x,g->y,g->gate,g->stage,g->lives,g->delivered,g->tick,g->moves,g->score,g->phase,g->event,hash);
}
int main(void) {
    struct cross_game g;
    char line[512], key;
    uint64_t seed, active = 0;
    while (fgets(line, sizeof line, stdin)) {
        assert(sscanf(line, "%" SCNu64 " %c", &seed, &key) == 2);
        if (key == 'I') { cross_init(&g, seed); active = seed; }
        else {
            assert(seed == active && active != 0);
            enum move move = key == 'U' ? MOVE_UP : key == 'D' ? MOVE_DOWN :
                key == 'L' ? MOVE_LEFT : key == 'R' ? MOVE_RIGHT : MOVE_WAIT;
            cross_step(&g,move);
        }
        emit(&g, seed, key);
    }
    return ferror(stdin) || ferror(stdout);
}
