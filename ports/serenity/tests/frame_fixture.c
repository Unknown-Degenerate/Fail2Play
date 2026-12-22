#define main f2p_cli_main
#include "../src/main.c"
#undef main
#include <assert.h>
static void layout(int small){
    assert(frame_begin(1)==0);
    frame_line("unchanged");
    assert(frame_color(1)==0);
    frame_text(small?"B":"AAAA",stdout);
    assert(frame_color(0)==0);
    frame_line(small?"":" suffix");
    if(!small)frame_line("removed row");
    assert(frame_present()==0);
}
int main(void){
    managed_frame=1;layout(0);putchar(30);layout(1);putchar(30);layout(1);putchar(30);
    frame_leave();return 0;
}
