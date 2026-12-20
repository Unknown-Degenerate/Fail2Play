"""Exercise the genuine, sandboxed NetHack engine (never an emulation)."""
import argparse
from concurrent.futures import ThreadPoolExecutor
import os
import pathlib
import pty
import re
import select
import sqlite3
import struct
import subprocess
import tempfile
import termios
import time
import fcntl

ROOT = pathlib.Path(__file__).resolve().parents[1]


def screen_state(data, rows=24, cols=80):
    """Minimal ANSI screen reconstruction for map and status assertions."""
    screen = [[" "] * cols for _ in range(rows)]
    x = y = 0
    # NetHack's xterm tty port uses cursor addresses, relative cursor moves,
    # line/screen erases, and ordinary characters. Ignore display attributes.
    tokens = re.findall(rb"\x1b\[[0-?]*[ -/]*[@-~]|\x1b[()][^\x1b]|\x1b.|[\x08\x09\x0a\x0d\x20-\x7e]", data)
    for token in tokens:
        if token.startswith(b"\x1b["):
            final = token[-1:]
            args = token[2:-1]
            if args.startswith(b"?"):
                if args == b"?1049" and final == b"h":
                    screen = [[" "] * cols for _ in range(rows)]
                    x = y = 0
                continue
            try:
                nums = [int(n or b"0") for n in args.split(b";")]
            except ValueError:
                continue
            n = nums[0] or 1
            if final in (b"H", b"f"):
                y = n - 1
                x = (nums[1] or 1) - 1 if len(nums) > 1 else 0
            elif final == b"A": y = max(0, y - n)
            elif final == b"B": y = min(rows - 1, y + n)
            elif final == b"C": x = min(cols - 1, x + n)
            elif final == b"D": x = max(0, x - n)
            elif final == b"G": x = n - 1
            elif final == b"d": y = n - 1
            elif final == b"K" and 0 <= y < rows:
                if nums[0] == 2: screen[y] = [" "] * cols
                elif nums[0] == 1: screen[y][:x+1] = [" "] * min(cols, x+1)
                else: screen[y][x:] = [" "] * max(0, cols-x)
            elif final == b"J":
                if nums[0] == 2: screen = [[" "] * cols for _ in range(rows)]
                elif nums[0] == 0 and 0 <= y < rows:
                    screen[y][x:] = [" "] * max(0, cols-x)
                    for row in range(y+1, rows): screen[row] = [" "] * cols
        elif token == b"\r": x = 0
        elif token == b"\n": y = min(rows - 1, y + 1)
        elif token == b"\x08": x = max(0, x - 1)
        elif token == b"\t": x = min(cols - 1, ((x // 8) + 1) * 8)
        elif len(token) == 1 and 0x20 <= token[0] <= 0x7e:
            if 0 <= y < rows and 0 <= x < cols: screen[y][x] = chr(token[0])
            x = min(cols, x+1)
    player = [(x, y) for y in range(1, rows-2) for x in range(cols) if screen[y][x] == "@"]
    status = "".join(screen[-1])
    turns = re.search(r"\bT:(\d+)", status)
    return screen, player, int(turns.group(1)) if turns else None

def repeat_wait_result(player_before, turn_before, player, turns, fresh_output):
    """Distinguish an exact two-turn repeat from a native interruption."""
    if player != player_before or turns is None:
        return None
    if turns == turn_before + 2:
        return "complete"
    if turns == turn_before + 1 and b"You stop waiting." in fresh_output:
        return "interrupted"
    # A single ordinary wait, an unrelated message, or an incorrect number
    # of turns must never be accepted as a successful repeat.
    return None


def test_repeat_wait_result():
    player = [(20, 13)]
    assert repeat_wait_result(player, 7, player, 9, b"") == "complete"
    assert repeat_wait_result(player, 7, player, 8, b"The jackal bites!") is None
    assert repeat_wait_result(player, 7, player, 8, b"You stop waiting.") == "interrupted"
    assert repeat_wait_result(player, 7, player, 7, b"You stop waiting.") is None
    assert repeat_wait_result(player, 7, player, 10, b"You stop waiting.") is None
    assert repeat_wait_result(player, 7, [(21, 13)], 9, b"") is None


def play(command, env, native_quit=True, random_creation=False):
    master, slave = pty.openpty()
    fcntl.ioctl(slave, termios.TIOCSWINSZ, struct.pack("HHHH", 24, 80, 0, 0))
    before = termios.tcgetattr(slave)
    proc = subprocess.Popen(command, stdin=slave, stdout=slave, stderr=slave, env=env)
    out = bytearray()
    def wait(pattern, timeout=15, start=0):
        deadline=time.monotonic()+timeout
        while not re.search(pattern, out[start:], re.I):
            if proc.poll() is not None or time.monotonic() >= deadline:
                raise AssertionError(f"missing {pattern!r}: {out[-6000:]!r}")
            if select.select([master], [], [], .1)[0]:
                out.extend(os.read(master,8192))
    def send(key, pattern, timeout=6):
        mark=len(out)
        os.write(master,key)
        wait(pattern,timeout,mark)
    try:
        def state_wait(predicate, timeout=8):
            deadline=time.monotonic()+timeout
            acknowledged=0
            while True:
                screen, player, turns = screen_state(bytes(out))
                # Ordinary gameplay messages can still produce --More--.
                # Acknowledge them with the native single Space key.
                more=any("--More--" in "".join(row) for row in screen)
                if more:
                    if len(out)>acknowledged:
                        os.write(master,b" ")
                        acknowledged=len(out)
                elif predicate(screen,player,turns):
                    return screen, player, turns
                if proc.poll() is not None or time.monotonic()>=deadline:
                    raise AssertionError(f"screen state not reached: {player=}, {turns=}, transcript={out[-5000:]!r}")
                if select.select([master], [], [], .1)[0]:
                    out.extend(os.read(master,8192))

        # A fresh connection must allow genuine native character creation.
        # Only the free-text name requires Return; every menu choice is
        # sent as a single byte and must immediately display the next menu.
        wait(rb"Kill the Wizard of Yendor to gain access")
        send(b" ", rb"Who are you\?")
        send(b"Explorer\r", rb"Shall I pick .*\[ynaq\]")
        if random_creation:
            send(b"a", rb"Explorer, welcome to NetHack")
            print("PASS: fresh connection accepts name and random character creation")
        else:
            send(b"n", rb"w - a Wizard")
            send(b"w", rb"h - human")
            send(b"h", rb"f - female")
            send(b"f", rb"n - neutral")
            send(b"n", rb"Explorer, neutral female human Wizard")
            send(b"y", rb"Hello Explorer, welcome to NetHack! +You are a neutral female human Wizard")
            print("PASS: name, role, race, gender and alignment selected in native single-key menus")

        assert b"It is written in the Book of Tyr" not in out, "intro should not block movement"
        # A welcome message can occasionally wrap or be followed by another
        # native message; let the initial output settle before choosing a tile.
        time.sleep(.15)
        while select.select([master],[],[],0)[0]:
            out.extend(os.read(master,8192))
        assert not termios.tcgetattr(slave)[3] & termios.ICANON
        state_wait(lambda screen,p,t: len(p)==1 and t==1)

        if random_creation:
            send(b"\x03",rb"ACCESS DENIED")
            assert proc.wait(timeout=5)==0
            assert b"REAL_SHELL_MARKER" not in out
            assert termios.tcgetattr(slave)==before
            return

        # Exercise waiting before walking towards potentially hostile monsters.
        # Keypad 5 waits, and the explicit 0 prefix retains repeat counts.
        _, player, turn=state_wait(lambda screen,p,t: len(p)==1 and t is not None)
        os.write(master,b"5")
        _, player, turn=state_wait(lambda screen,p,t: p==player and t==turn+1)
        mark=len(out)
        os.write(master,b"02.")
        _, end_player, end_turn=state_wait(
            lambda screen,p,t: repeat_wait_result(player,turn,p,t,out[mark:]) is not None)
        repeat=repeat_wait_result(player,turn,end_player,end_turn,out[mark:])
        if repeat == "complete":
            print("PASS: explicit 02. advanced exactly two turns without Enter")
        else:
            print("NOTE: NetHack interrupted the repeat wait after one turn; "
                  "another session must verify the full count")

        # Choose an actual open neighbouring map tile based on the rendered
        # dungeon. Assert that @ really changes coordinates, not just T.
        for mode in ("csi","ss3","digit","keypad","vi"):
            screen, player, turn=state_wait(lambda screen,p,t: len(p)==1 and t is not None)
            x,y=player[0]
            directions=((0,-1,b"A",b"k",b"8"),(0,1,b"B",b"j",b"2"),(1,0,b"C",b"l",b"6"),(-1,0,b"D",b"h",b"4"))
            def open_tile(dx,dy):
                return 0<=x+dx<80 and 1<=y+dy<22 and screen[y+dy][x+dx] in ".<#>"
            moves=[(dx,dy,arrow,vi,digit) for dx,dy,arrow,vi,digit in directions if open_tile(dx,dy)]
            if mode in ("digit","keypad"):
                # Prefer actual diagonal keypad movement when the room geometry
                # permits it; avoid diagonal movement through a doorway.
                diagonals=((-1,-1,b"",b"y",b"7"),(1,-1,b"",b"u",b"9"),
                           (-1,1,b"",b"b",b"1"),(1,1,b"",b"n",b"3"))
                moves=[(dx,dy,arrow,vi,digit) for dx,dy,arrow,vi,digit in diagonals
                       if open_tile(dx,dy) and open_tile(dx,0) and open_tile(0,dy)
                       and screen[y+dy][x+dx]=="."]+moves
            # A floor item (but not a boulder) doesn't obstruct movement.
            # On rare starts the only neighbouring square is occupied by the
            # tame starting cat/dog, which can be displaced normally.
            if not moves:
                moves=[(dx,dy,arrow,vi,digit) for dx,dy,arrow,vi,digit in directions
                       if 0<=x+dx<80 and 1<=y+dy<22
                       and screen[y+dy][x+dx] in "!?=/%)[(\"*$"]
            if not moves:
                moves=[(dx,dy,arrow,vi,digit) for dx,dy,arrow,vi,digit in directions
                       if 0<=x+dx<80 and 1<=y+dy<22 and screen[y+dy][x+dx] in "df"]
            assert moves, f"no open cardinal neighbour: {player!r}\n"+ "\n".join(map("".join,screen))
            def neighbours(move):
                dx,dy,*_=move
                return sum(0<=x+dx+ox<80 and 1<=y+dy+oy<22
                           and screen[y+dy+oy][x+dx+ox] in ".<#>@"
                           for ox,oy,*_ in directions)
            # For keypad modes retain preference for actual diagonal moves,
            # then prefer tiles within open areas rather than narrow exits.
            dx,dy,arrow,vi,digit=max(moves,key=lambda move:(
                mode in ("digit","keypad") and bool(move[0] and move[1]), neighbours(move)))
            key={"csi":b"\x1b["+arrow,"ss3":b"\x1bO"+arrow,
                 "digit":digit,"keypad":b"\x1bO"+bytes([ord("p")+int(digit)]),"vi":vi}[mode]
            if mode == "ss3":
                # Exercise delayed bytes arriving in separate SSH/PTY reads.
                os.write(master,key[:1])
                time.sleep(.04)
                os.write(master,key[1:])
            else:
                os.write(master,key)
            state_wait(lambda screen,p,t: p==[(x+dx,y+dy)] and t==turn+1)
            if mode in ("digit","keypad"):
                print(f"PASS: keypad {digit.decode()} moved @ by ({dx},{dy})")
        send(b"i",rb"Weapons|Armor|Comestibles|Wands|Potions|Rings")
        os.write(master,b"\x1b")
        time.sleep(.2)
        # Native '!' is disabled by the source build, not a key filter.
        send(b"!",rb"unknown command|unavailable|not available|not supported|not implemented|cannot|don't know")
        send(b"\x1a",rb"unknown command|unavailable|not available|not supported|not implemented|cannot|don't know")
        if native_quit:
            # NetHack's quit command is a text-entry command; it inherently
            # requires Return after the command name, not for movement/menu keys.
            send(b"#quit\r",rb"Really quit")
            send(b"y",rb"Do you want|Goodbye|ACCESS DENIED")
            for _ in range(12):
                if b"ACCESS DENIED" in out: break
                os.write(master,b"n ")
                try: wait(rb"ACCESS DENIED",.5)
                except AssertionError:
                    if proc.poll() is not None: raise
            wait(rb"ACCESS DENIED")
        else:
            send(b"\x03",rb"ACCESS DENIED")
        assert proc.wait(timeout=5)==0, out[-3000:]
        assert b"REAL_SHELL_MARKER" not in out
        assert termios.tcgetattr(slave)==before
        print("PASS: NetHack arrows, keypad digits/application keys and vi movement changed @ coordinates; wait, inventory and clean exit")
        return repeat
    finally:
        if proc.poll() is None:
            proc.terminate()
            try: proc.wait(timeout=3)
            except subprocess.TimeoutExpired: proc.kill();proc.wait()
        os.close(master);os.close(slave)

def main():
    parser=argparse.ArgumentParser()
    parser.add_argument("--ssh", action="store_true")
    args=parser.parse_args()
    test_repeat_wait_result()
    if args.ssh:
        cmd=["ssh","-tt","-p","2222","-o","StrictHostKeyChecking=no","-o","UserKnownHostsFile=/dev/null",
             "-o","PreferredAuthentications=none","-o","BatchMode=yes","visitor@127.0.0.1"]
        # First connection is the ordinary user command, with no remote arguments.
        repeats=[play(cmd,None),play(cmd+["echo REAL_SHELL_MARKER"],None,False)]
        play(cmd,None,False,random_creation=True)
        assert "complete" in repeats, "Both native repeat waits were interrupted; full count not verified"
    else:
        # Use the actual local branch engine and isolated score database.
        # No SSH_CONNECTION supplied: local test installation is chosen.
        cmd=[str(ROOT/"target/release/fail2play"),"--game","nethack"]
        with tempfile.TemporaryDirectory() as temp:
            db=pathlib.Path(temp)/"scores.sqlite3"
            with sqlite3.connect(db) as con:
                con.executescript((ROOT/"schema.sql").read_text())
            env=dict(os.environ,SSH_CONNECTION="192.0.2.91 12345 192.0.2.1 2222",TARPIT_SCORE_DB=str(db))
            repeats=[play(cmd,env,True)]
            with sqlite3.connect(db) as con:
                row=con.execute("SELECT depth,outcome FROM game_high_score WHERE game_id='nethack'").fetchone()
            assert row and row[0]>=1 and row[1]=="quit",row
            play(cmd,env,False,random_creation=True)
            repeats.append(play(cmd,env,False))
            with sqlite3.connect(db) as con:
                assert con.execute("SELECT depth,outcome FROM game_high_score WHERE game_id='nethack'").fetchone()==row
            print("PASS: native NetHack score and depth persisted; Ctrl-C preserves better historical score")
            with ThreadPoolExecutor(max_workers=2) as pool:
                sessions=[pool.submit(play,cmd,dict(env,SSH_CONNECTION=f"192.0.2.{i} 12345 192.0.2.1 2222"),False) for i in (92,93)]
                for session in sessions: repeats.append(session.result())
            assert "complete" in repeats, "All native repeat waits were interrupted; full count not verified"
            with sqlite3.connect(db) as con:
                assert con.execute("SELECT count(*) FROM game_high_score WHERE game_id='nethack'").fetchone()==(3,)
            print("PASS: two simultaneous independent NetHack dungeons and scores")
if __name__=="__main__":
    main()
