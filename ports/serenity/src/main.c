// Experimental local-only C port for SerenityOS and legacy NT. Not an SSH session wrapper.
#ifdef _WIN32
#ifndef _WIN32_WINNT
#define _WIN32_WINNT 0x0502
#endif
#else
#define _POSIX_C_SOURCE 200809L
#endif
#include "paddle.h"
#include <errno.h>
#include <inttypes.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#ifdef _WIN32
#define WIN32_LEAN_AND_MEAN
#include <windows.h>
#else
#include <poll.h>
#include <signal.h>
#include <termios.h>
#include <time.h>
#include <unistd.h>
#endif

#ifdef _WIN32
static HANDLE input, output;
static DWORD saved_mode;
static int raw;
static volatile LONG stopping;
static BOOL WINAPI stop(DWORD event) {
    if (event != CTRL_C_EVENT && event != CTRL_BREAK_EVENT) return FALSE;
    InterlockedExchange(&stopping, 1);
    return TRUE;
}
static void restore(void) {
    if (raw) { (void)SetConsoleMode(input, saved_mode); raw = 0; }
}
static int terminal_enter(void) {
    input = GetStdHandle(STD_INPUT_HANDLE);
    output = GetStdHandle(STD_OUTPUT_HANDLE);
    DWORD mode;
    if (!GetConsoleMode(input, &saved_mode) || !GetConsoleMode(output, &mode)) return -1;
    if (atexit(restore) != 0 || !SetConsoleCtrlHandler(stop, TRUE)) return -1;
    mode = (saved_mode | ENABLE_EXTENDED_FLAGS) &
        ~(ENABLE_LINE_INPUT | ENABLE_ECHO_INPUT | ENABLE_PROCESSED_INPUT | ENABLE_QUICK_EDIT_MODE);
    if (!SetConsoleMode(input, mode)) return -1;
    raw = 1;
    return 0;
}
static int is_interactive(void) { return 1; }
static int should_stop(void) { return InterlockedCompareExchange(&stopping, 0, 0) != 0; }
static int64_t milliseconds(void) {
    static DWORD last;
    static uint64_t elapsed;
    static int initialized;
    DWORD now = GetTickCount();
    if (initialized) elapsed += (DWORD)(now-last);
    last = now;
    initialized = 1;
    return (int64_t)elapsed;
}
static int screen_clear(void) {
    CONSOLE_SCREEN_BUFFER_INFO info;
    if (!GetConsoleScreenBufferInfo(output, &info)) return -1;
    if (info.srWindow.Right < info.srWindow.Left || info.srWindow.Bottom < info.srWindow.Top) return -1;
    DWORD width = (DWORD)(info.srWindow.Right - info.srWindow.Left + 1), count;
    COORD point = {info.srWindow.Left, info.srWindow.Top};
    if (fflush(stdout) == EOF) return -1;
    for (int y = info.srWindow.Top; y <= info.srWindow.Bottom; ++y) {
        point.Y = (SHORT)y;
        if (!FillConsoleOutputCharacterA(output, ' ', width, point, &count) || count != width) return -1;
        if (!FillConsoleOutputAttribute(output, info.wAttributes, width, point, &count) || count != width) return -1;
    }
    point.Y = info.srWindow.Top;
    return SetConsoleCursorPosition(output, point) ? 0 : -1;
}
#else
static struct termios saved;
static int raw;
static volatile sig_atomic_t stopping;
static void stop(int sig) { (void)sig; stopping = 1; }
static void restore(void) {
    if (raw) { (void)tcsetattr(STDIN_FILENO, TCSANOW, &saved); raw = 0; }
}
static int terminal_enter(void) {
    if (!isatty(STDIN_FILENO)) return 0;
    if (tcgetattr(STDIN_FILENO, &saved) != 0) return -1;
    struct termios mode = saved;
    mode.c_lflag &= (tcflag_t)~(ICANON|ECHO|ISIG|IEXTEN);
    mode.c_iflag &= (tcflag_t)~(IXON|IXOFF|ICRNL|INLCR|IGNCR);
    mode.c_cc[VMIN] = 1;
    mode.c_cc[VTIME] = 0;
    if (atexit(restore) != 0) return -1;
    if (tcsetattr(STDIN_FILENO, TCSANOW, &mode) != 0) return -1;
    raw = 1;
    return 0;
}
static int64_t milliseconds(void) {
    struct timespec ts;
    if (clock_gettime(CLOCK_MONOTONIC, &ts) != 0) return -1;
    return (int64_t)ts.tv_sec * 1000 + ts.tv_nsec / 1000000;
}
static int is_interactive(void) { return isatty(STDOUT_FILENO); }
static int should_stop(void) { return stopping != 0; }
static int screen_clear(void) { return fputs("\033[2J\033[H", stdout) == EOF ? -1 : 0; }
#endif
static int draw(const struct paddle_game *g, int interactive) {
    if (interactive && screen_clear() < 0) return -1;
    printf("PACKET PADDLE\nSOLO | YOU LEFT | AI RIGHT\n"
           "LEFT %u : %u RIGHT | FIRST TO %d | SCORE %" PRIu64 "\n"
           "PADDLE ROW %d | LEFT ROW %d | RIGHT ROW %d\n",
           g->points[LEFT], g->points[RIGHT], PADDLE_TARGET, paddle_score(g, LEFT),
           g->paddles[LEFT]+1, g->paddles[LEFT]+1, g->paddles[RIGHT]+1);
    enum side winner = paddle_winner(g);
    if (winner != NO_WINNER) printf("%s | FINAL RALLY %u\n", winner == LEFT ? "YOU WIN" : "YOU LOSE", (unsigned)g->rally);
    else if (g->serve) printf("SERVE %u | RALLY %u\n", g->serve, (unsigned)g->rally);
    else printf("RALLY %u | RETURNS %u\n", (unsigned)g->rally, (unsigned)g->returns[LEFT]);
    puts("+------------------------------------+");
    for (int y = 0; y < PADDLE_HEIGHT; ++y) {
        putchar('|');
        for (int x = 0; x < PADDLE_WIDTH; ++x) {
            if (x == g->x && y == g->y) putchar('o');
            else if (x == 0 && abs(y-g->paddles[LEFT]) <= PADDLE_HALF) putchar('#');
            else if (x == PADDLE_WIDTH-1 && abs(y-g->paddles[RIGHT]) <= PADDLE_HALF) putchar('#');
            else putchar(x == PADDLE_WIDTH/2 ? '.' : ' ');
        }
        puts("|");
    }
    puts("+------------------------------------+\nW/S  K/J  8/2  UP/DOWN  MOVE | Q QUIT");
    return fflush(stdout) == EOF || ferror(stdout) ? -1 : 0;
}
// Like the Rust parser: at most one movement per tick, escape state survives ticks.
static int key(unsigned char byte, unsigned *escaped, int *direction) {
    if (byte == 'q' || byte == 'Q' || byte == 3) return 1;
    if (byte == 27) { *escaped = 1; return 0; }
    if (*escaped == 1 && (byte == '[' || byte == 'O')) { *escaped = 2; return 0; }
    if (*escaped == 2) {
        *escaped = 0;
        if (byte == 'A') *direction = -1;
        else if (byte == 'B') *direction = 1;
        return 0;
    }
    *escaped = 0;
    switch (byte) {
        case 'w': case 'W': case 'k': case 'K': case '8': *direction = -1; break;
        case 's': case 'S': case 'j': case 'J': case '2': *direction = 1; break;
    }
    return 0;
}
#ifdef _WIN32
static int collect(int64_t deadline, unsigned *escaped, int *direction) {
    unsigned count = 0;
    while (!should_stop()) {
        int64_t now = milliseconds();
        if (now >= deadline) return 0;
        DWORD timeout = (DWORD)(deadline-now);
        if (count >= 64) { Sleep(timeout); continue; }
        DWORD wait = WaitForSingleObject(input, timeout);
        if (wait == WAIT_TIMEOUT) return 0;
        if (wait != WAIT_OBJECT_0) return -1;
        INPUT_RECORD record;
        DWORD read;
        if (!ReadConsoleInputW(input, &record, 1, &read) || read != 1) return -1;
        ++count;
        if (record.EventType != KEY_EVENT || !record.Event.KeyEvent.bKeyDown) continue;
        KEY_EVENT_RECORD event = record.Event.KeyEvent;
        if (event.wVirtualKeyCode == VK_UP) *direction = -1;
        else if (event.wVirtualKeyCode == VK_DOWN) *direction = 1;
        else if (event.wVirtualKeyCode == 'C' &&
                 (event.dwControlKeyState & (LEFT_CTRL_PRESSED|RIGHT_CTRL_PRESSED))) return 1;
        else if (event.uChar.UnicodeChar > 0 && event.uChar.UnicodeChar <= 127 &&
                 key((unsigned char)event.uChar.UnicodeChar, escaped, direction)) return 1;
    }
    return 1;
}
#else
static int collect(int64_t deadline, unsigned *escaped, int *direction) {
    unsigned count = 0;
    while (!should_stop()) {
        int64_t now = milliseconds();
        if (now < 0) return -1;
        if (now >= deadline) return 0;
        int timeout = (int)(deadline - now);
        if (count >= 64) {
            if (poll(NULL, 0, timeout) < 0 && errno != EINTR) return -1;
            continue;
        }
        struct pollfd pfd = { .fd = STDIN_FILENO, .events = POLLIN };
        int status = poll(&pfd, 1, timeout);
        if (status < 0) { if (errno == EINTR) continue; return -1; }
        if (status == 0) return 0;
        if (!(pfd.revents & POLLIN)) return 1;
        unsigned char byte;
        ssize_t amount = read(STDIN_FILENO, &byte, 1);
        if (amount < 0 && errno == EINTR) continue;
        if (amount <= 0) return amount == 0 ? 1 : -1;
        ++count;
        if (key(byte, escaped, direction)) return 1;
    }
    return 1;
}
#endif
int main(int argc, char **argv) {
    if (getenv("SSH_CONNECTION")) {
        fputs("C port is local-only until confinement and transport are verified.\n", stderr);
        return 1;
    }
    if (argc == 2 && !strcmp(argv[1], "--today")) { puts("packet-paddle"); return 0; }
    if (argc != 1 && !(argc == 3 && !strcmp(argv[1], "--game") && !strcmp(argv[2], "packet-paddle"))) {
        fputs("usage: fail2play [--today | --game packet-paddle]\n", stderr);
        return 2;
    }
    if (terminal_enter() < 0) { fputs("Cannot enable immediate terminal input.\n", stderr); return 1; }
#ifndef _WIN32
    struct sigaction sa = { .sa_handler = stop };
    sigemptyset(&sa.sa_mask);
    if (sigaction(SIGTERM, &sa, NULL) != 0 || sigaction(SIGINT, &sa, NULL) != 0 ||
        sigaction(SIGHUP, &sa, NULL) != 0) { perror("sigaction"); return 1; }
#endif
    struct paddle_game g;
    paddle_init(&g);
    uint64_t score = 0;
    int64_t opened = milliseconds(), restart = 0;
    unsigned escaped = 0;
    int interactive = is_interactive();
    if (opened < 0 || draw(&g, interactive) < 0) return 1;
    while (!should_stop()) {
        int64_t now = milliseconds();
        if (now < 0) return 1;
        if (now - opened >= 30*60*1000) break;
        int direction = 0;
        int status = collect(now+100, &escaped, &direction);
        if (status < 0) return 1;
        if (status > 0) break;
        if (restart) {
            now = milliseconds();
            if (now < 0) return 1;
            if (now < restart) continue;
            paddle_init(&g);
            restart = 0;
        } else {
            paddle_move(&g, LEFT, direction);
            paddle_ai(&g);
            paddle_tick(&g);
            uint64_t current = paddle_score(&g, LEFT);
            if (current > score) score = current;
            if (paddle_winner(&g) != NO_WINNER) {
                now = milliseconds();
                if (now < 0) return 1;
                restart = now+1000;
            }
        }
        if (draw(&g, interactive) < 0) return 1;
    }
    restore();
    printf("ACCESS DENIED - SESSION CLOSED | Score %" PRIu64 "\n", score);
    return fflush(stdout) == EOF ? 1 : 0;
}
