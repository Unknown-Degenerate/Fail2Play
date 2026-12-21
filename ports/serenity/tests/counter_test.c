#include "counter.h"
#include <assert.h>
#include <stdio.h>
#include <string.h>

int main(int argc, char **argv) {
    assert(argc == 2);
    FILE *solutions = fopen(argv[1], "r");
    assert(solutions);
    struct counter_game g;
    unsigned moves = 0, order[COUNTER_LEVELS], seen[COUNTER_LEVELS] = {0};
    counter_order(order);
    assert(order[0] == 0);
    for (unsigned level = 0; level < COUNTER_LEVELS; ++level) {
        assert(order[level] < COUNTER_LEVELS && !seen[order[level]]++);
        assert(counter_load(&g, level) == 0);
        unsigned initial = g.crates;
        char line[65536];
        assert(fgets(line, sizeof line, solutions));
        assert(strchr(line, '\n') || feof(solutions));
        for (char *p = line; *p && *p != '\n' && *p != '\r'; ++p) {
            enum move dir = *p == 'w' ? MOVE_UP : *p == 's' ? MOVE_DOWN :
                *p == 'a' ? MOVE_LEFT : *p == 'd' ? MOVE_RIGHT : MOVE_NONE;
            assert(dir != MOVE_NONE && counter_move(&g, dir) > 0);
            unsigned count = 0;
            for (unsigned i = 0; i < g.width*g.height; ++i) {
                count += g.occupied[i];
                assert(!g.occupied[i] || (g.tiles[i] != '#' && i != g.player));
            }
            assert(count == initial && g.tiles[g.player] != '#');
            ++moves;
        }
        assert(counter_covered(&g) == initial);
    }
    assert(fgetc(solutions) == EOF);
    fclose(solutions);
    assert(counter_load(&g, 0) == 0);
    unsigned pos = g.player;
    assert(counter_move(&g, MOVE_UP) == 0 && g.player == pos);
    assert(counter_move(&g, MOVE_RIGHT) == 1);
    assert(counter_load(&g, 0) == 0 && g.player == pos);
    assert(counter_load(&g, COUNTER_LEVELS) == -1);
    printf("Counter: %d levels, %u certified moves, campaign permutation and reset passed\n", COUNTER_LEVELS, moves);
}
