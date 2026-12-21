// Host-only fixture driving the actual terminal renderer, without a timed session.
#define main f2p_cli_main
#include "../src/main.c"
#undef main
#include <assert.h>

int main(int argc,char **argv){
    assert(argc==2);
    unsigned kind=(unsigned)strtoul(argv[1],NULL,10);
    assert(kind<BT_KINDS);
    struct bt_game g;
    struct bt_defense d;
    bt_init(&g,17);
    bt_defense_init(&d,17);
    bt_pose(&g.active,kind);
    g.active.x=1;
    g.active.y=BT_VANISH;
    g.next_kind=kind;
    struct bt_piece fixed=g.active;
    fixed.x=5; fixed.y=BT_VANISH+5;
    bt_place(g.board,g.bonds,&fixed,kind+1);
    g.board[BT_HEIGHT-1][0]=BT_GARBAGE;
    d.tier=1;
    d.opponent=g;
    assert(draw_tarpit(&g,&d,BT_INTRO_MS+1,1)==0);
    assert(active_color==0);
    return 0;
}
