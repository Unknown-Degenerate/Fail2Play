#include "counter.h"
#include <string.h>
#include "counter-levels.h"

int counter_load(struct counter_game *g, unsigned level) {
    if (level >= COUNTER_LEVELS) return -1;
    memset(g, 0, sizeof *g);
    g->level = level;
    const char *rows = counter_levels[level];
    g->width = (unsigned)strcspn(rows, "\n");
    if (g->width < 3 || g->width > COUNTER_WIDTH) return -1;
    unsigned starts = 0, targets = 0;
    while (*rows) {
        if (g->height >= COUNTER_HEIGHT || strcspn(rows, "\n") != g->width) return -1;
        for (unsigned x = 0; x < g->width; ++x) {
            unsigned p = g->height*g->width+x;
            char c = *rows++;
            if (!strchr("#.o$*@+", c)) return -1;
            if ((x == 0 || x+1 == g->width || g->height == 0) && c != '#') return -1;
            if (c == '$' || c == '*') { g->occupied[p] = 1; ++g->crates; }
            if (c == '@' || c == '+') { g->player = p; ++starts; }
            int target = c == 'o' || c == '*' || c == '+';
            targets += (unsigned)target;
            g->tiles[p] = c == '#' ? '#' : target ? 'o' : ' ';
        }
        ++g->height;
        if (*rows++ != '\n') return -1;
    }
    if (g->height < 3 || starts != 1 || !targets || targets != g->crates) return -1;
    for (unsigned x = 0; x < g->width; ++x)
        if (g->tiles[(g->height-1)*g->width+x] != '#') return -1;
    return counter_covered(g) == g->crates ? -1 : 0;
}
static int adjacent(const struct counter_game *g, unsigned pos, enum move dir) {
    int x = (int)(pos % g->width), y = (int)(pos / g->width);
    switch (dir) {
        case MOVE_UP: --y; break;
        case MOVE_DOWN: ++y; break;
        case MOVE_LEFT: --x; break;
        case MOVE_RIGHT: ++x; break;
        default: return -1;
    }
    if (x < 0 || y < 0 || x >= (int)g->width || y >= (int)g->height) return -1;
    return y*(int)g->width+x;
}
int counter_move(struct counter_game *g, enum move dir) {
    if (counter_covered(g) == g->crates) return 0;
    int to = adjacent(g, g->player, dir);
    if (to < 0 || g->tiles[to] == '#') return 0;
    int pushed = g->occupied[to] != 0;
    if (pushed) {
        int beyond = adjacent(g, (unsigned)to, dir);
        if (beyond < 0 || g->tiles[beyond] == '#' || g->occupied[beyond]) return 0;
        g->occupied[beyond] = 1;
        g->occupied[to] = 0;
    }
    g->player = (unsigned)to;
    return pushed ? 2 : 1;
}
unsigned counter_covered(const struct counter_game *g) {
    unsigned total = 0;
    for (unsigned p = 0; p < g->width*g->height; ++p)
        total += g->occupied[p] && g->tiles[p] == 'o';
    return total;
}
char counter_glyph(const struct counter_game *g, unsigned p) {
    if (p == g->player) return '@';
    if (g->occupied[p]) return g->tiles[p] == 'o' ? '*' : '$';
    return g->tiles[p];
}
// Same difficulty bands as the Rust campaign; deterministic ordering within each band.
void counter_order(unsigned order[COUNTER_LEVELS]) {
    const unsigned starts[] = {4,254,304,404}, lengths[] = {250,50,100,70};
    unsigned n = 0;
    order[n++] = 0;
    for (unsigned band = 0; band < 25; ++band) {
        if (band == 0) order[n++] = 1;
        if (band == 1) order[n++] = 2;
        if (band == 15) order[n++] = 3;
        for (unsigned pack = 0; pack < 4; ++pack)
            for (unsigned i = band*10; i < (band+1)*10 && i < lengths[pack]; ++i)
                order[n++] = starts[pack]+i;
    }
}
