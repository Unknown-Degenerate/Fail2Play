#include "crossing.h"
#include <string.h>

static const struct {
    const char *title, *upper, *lower;
} chapters[] = {
    {"TRANSIT", "RRRRRR", "RRRRRR"},
    {"CANALS", "WWWWWW", "RRRRRR"},
    {"INTERCHANGE", "WWRBRR", "RRBRWW"},
    {"TIDAL LOCKS", "WBWWWW", "WWWBWW"},
    {"FREIGHT", "RRBRWW", "WRRBRR"},
    {"FLOODGATE", "WWBWRR", "RRWBWW"}
};
static uint64_t random64(uint64_t *s) {
    *s ^= *s << 13;
    *s ^= *s >> 7;
    *s ^= *s << 17;
    return *s;
}
static uint64_t bits(unsigned n) { return (UINT64_C(1) << n)-1; }
static unsigned chapter(const struct cross_game *g) { return (g->stage-1)/6; }
static unsigned at_least_two(int n) { return n < 2 ? 2U : (unsigned)n; }
static int safe(unsigned y) { return y == 0 || y == CROSS_RELAY || y == CROSS_HEIGHT-1; }
static uint64_t shift(struct cross_lane l, uint64_t tick) {
    uint64_t n = tick/l.interval;
    return l.pulsed ? (n/7)*5 + (n%7 < 5 ? n%7 : 5) : n;
}
static int marked(struct cross_lane l, unsigned x, uint64_t tick) {
    if (l.kind == CROSS_BARRIER) return (l.mask & (UINT64_C(1) << x)) != 0;
    unsigned s = (unsigned)(shift(l,tick)%l.period);
    unsigned p = l.right ? x+l.period-s : x+s;
    return (l.mask & (UINT64_C(1) << ((p+l.offset)%l.period))) != 0;
}
static int wall(const struct cross_game *g, unsigned x, unsigned y) {
    return g->lanes[y].kind == CROSS_BARRIER && !marked(g->lanes[y],x,0);
}
static int gate(const struct cross_game *g, unsigned x, unsigned y) {
    unsigned delta = x > g->gate ? x-g->gate : g->gate-x;
    return y == 0 && delta <= (unsigned)(chapter(g) < 5);
}
static void setup(struct cross_game *g) {
    g->x = CROSS_WIDTH/2;
    g->y = g->furthest = CROSS_HEIGHT-1;
    g->checkpoint = 0;
    g->gate = 1+(unsigned)(random64(&g->seed)%(CROSS_WIDTH-2));
    unsigned c = chapter(g), v = (g->stage-1)%6;
    for (unsigned y = 0; y < CROSS_HEIGHT; ++y) {
        struct cross_lane l = { CROSS_SAFE, 1, 1, 0, 0, 1, 0 };
        if (safe(y)) { g->lanes[y] = l; continue; }
        char code = y < CROSS_RELAY ? chapters[c].upper[y-1] : chapters[c].lower[y-CROSS_RELAY-1];
        uint64_t r = random64(&g->seed);
        l.kind = CROSS_ROAD;
        l.period = 9+(unsigned)(r%3);
        l.interval = at_least_two((int)(8+y%3)-(int)(c+v/3));
        l.right = c >= 2 ? (y+v+r%2)%2 == 0 : (y+g->stage)%2 == 0;
        l.pulsed = c >= 2 && (y+v)%3 == 0;
        if (code == 'R') {
            if (c >= 2 && (y+v)%2 == 0) {
                l.period = 12+(unsigned)(r%3);
                l.mask = bits(3U+(c>=4)) | (bits(1U+(unsigned)(r%2)) << 7);
            } else l.mask = bits(2U+(v>=3)+(c>=4));
        } else if (code == 'W') {
            l.kind = CROSS_WATER;
            l.period = 10+(unsigned)(r%3);
            l.interval = at_least_two((int)(7+y%3)-(int)(c+v/3));
            l.mask = c == 1 ? bits(6) | (bits(1) << 8) : bits(4U+(unsigned)(r%2)) | (bits(3) << 7);
        } else {
            l.kind = CROSS_BARRIER;
            unsigned gap = c < 4 ? 4U : 2U+(v<3);
            for (unsigned base = 2; base <= 22; base += 10)
                l.mask |= bits(gap) << (base+(unsigned)(random64(&g->seed)%5));
        }
        l.offset = (unsigned)(random64(&g->seed)%l.period);
        struct cross_lane previous = g->lanes[y-1];
        if ((previous.kind == CROSS_ROAD && l.kind == CROSS_WATER) ||
            (previous.kind == CROSS_WATER && l.kind == CROSS_ROAD)) {
            l.right = !previous.right;
            if (l.interval == previous.interval) l.interval = l.interval > 2 ? l.interval-1 : l.interval+1;
        }
        g->lanes[y] = l;
    }
}
void cross_init(struct cross_game *g, uint64_t seed) {
    memset(g, 0, sizeof *g);
    g->seed = seed ? seed : 1;
    g->stage = 1;
    g->lives = 3;
    setup(g);
}
const char *cross_title(const struct cross_game *g) { return chapters[chapter(g)].title; }
char cross_glyph(const struct cross_game *g, unsigned x, unsigned y) {
    if (gate(g,x,y)) return 'G';
    if (y == CROSS_RELAY) return '=';
    struct cross_lane l = g->lanes[y];
    switch (l.kind) {
        case CROSS_ROAD: return marked(l,x,g->tick) ? (l.right ? '>' : '<') : ' ';
        case CROSS_WATER: return marked(l,x,g->tick) ? (l.right ? ']' : '[') : '~';
        case CROSS_BARRIER: return wall(g,x,y) ? '#' : '.';
        default: return '.';
    }
}
void cross_step(struct cross_game *g, enum move action) {
    if (g->phase != CROSS_PLAYING) return;
    g->event = CROSS_NONE;
    int x = (int)g->x, y = (int)g->y;
    switch (action) {
        case MOVE_UP: --y; break;
        case MOVE_DOWN: ++y; break;
        case MOVE_LEFT: --x; break;
        case MOVE_RIGHT: ++x; break;
        default: break;
    }
    if (x < 0 || x >= CROSS_WIDTH || y < 0 || y >= CROSS_HEIGHT || wall(g,(unsigned)x,(unsigned)y)) {
        x = (int)g->x; y = (int)g->y;
    }
    if ((unsigned)x != g->x || (unsigned)y != g->y) ++g->moves;
    struct cross_lane l = g->lanes[y];
    enum cross_event failure = CROSS_NONE;
    if (l.kind == CROSS_ROAD && (marked(l,(unsigned)x,g->tick) || marked(l,(unsigned)x,g->tick+1))) {
        failure = CROSS_TRAFFIC;
    } else if (l.kind == CROSS_WATER) {
        if (!marked(l,(unsigned)x,g->tick)) failure = CROSS_DROWNED;
        else {
            if (shift(l,g->tick) != shift(l,g->tick+1)) x += l.right ? 1 : -1;
            if (x < 0 || x >= CROSS_WIDTH) failure = CROSS_SWEPT;
            else if (!marked(l,(unsigned)x,g->tick+1)) failure = CROSS_DROWNED;
        }
    }
    ++g->tick;
    if (failure != CROSS_NONE) {
        --g->lives;
        g->event = failure;
        if (!g->lives) g->phase = CROSS_LOST;
        g->x = CROSS_WIDTH/2;
        g->y = g->checkpoint ? CROSS_RELAY : CROSS_HEIGHT-1;
        return;
    }
    g->x = (unsigned)x; g->y = (unsigned)y;
    if (g->y < g->furthest) {
        g->score += (g->furthest-g->y)*10U;
        g->furthest = g->y;
    }
    if (g->y == CROSS_RELAY && !g->checkpoint) {
        g->checkpoint = 1;
        g->event = CROSS_CHECKPOINT;
    }
    if (gate(g,g->x,g->y)) {
        ++g->delivered;
        g->score += 100U+50U*g->stage;
        g->event = CROSS_DELIVERY;
        if (g->delivered == CROSS_STAGES) g->phase = CROSS_WON;
        else { ++g->stage; setup(g); }
    }
}
