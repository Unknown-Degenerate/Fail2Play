"""Exercise the production terminal wrapper against a test program using a real PTY."""
import os
import pathlib
import pty
import select
import subprocess
import tempfile
import termios
import time
import unittest

ROOT = pathlib.Path(__file__).resolve().parents[1]

class TerminalInputTest(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        directory = pathlib.Path(self.temp.name)
        self.mock = directory / "mock_game"
        self.mock.write_text(
            "#!/usr/bin/env python3\n"
            "import os\n"
            "print('READY', flush=True)\n"
            "data = os.read(0, 1)\n"
            "print('KEY:' + data.decode('ascii'), flush=True)\n"
        )
        self.mock.chmod(0o755)
        self.wrapper = directory / "session.sh"
        # Only replace the fixed game path; the terminal setup under test is unchanged.
        wrapper = (ROOT / "session.sh").read_text().replace(
            "/usr/local/bin/fail2play", str(self.mock)
        )
        self.wrapper.write_text(wrapper)
        self.wrapper.chmod(0o755)

    def tearDown(self):
        self.temp.cleanup()

    def test_key_without_enter_and_restores_terminal(self):
        master, slave = pty.openpty()
        before = termios.tcgetattr(slave)
        proc = subprocess.Popen(
            [str(self.wrapper)], stdin=slave, stdout=slave, stderr=slave
        )
        received = bytearray()
        try:
            def read_until(marker):
                limit = time.monotonic() + 3
                while marker not in received:
                    remaining = limit - time.monotonic()
                    self.assertGreater(remaining, 0, received.decode(errors="replace"))
                    ready, _, _ = select.select([master], [], [], remaining)
                    self.assertTrue(ready, received.decode(errors="replace"))
                    received.extend(os.read(master, 4096))

            read_until(b"READY")
            attrs = termios.tcgetattr(slave)
            self.assertFalse(attrs[3] & termios.ICANON)
            self.assertFalse(attrs[3] & termios.ECHO)
            self.assertFalse(attrs[3] & termios.ISIG)
            self.assertFalse(attrs[0] & termios.IXON)
            self.assertEqual(attrs[6][termios.VMIN],1)
            self.assertEqual(attrs[6][termios.VTIME],0)
            os.write(master, b"a")  # Deliberately no newline.
            read_until(b"KEY:a")
            self.assertEqual(proc.wait(timeout=3), 0)
            self.assertEqual(termios.tcgetattr(slave), before)
        finally:
            if proc.poll() is None:
                proc.kill()
                proc.wait()
            os.close(master)
            os.close(slave)

    def test_control_c_delivered_as_a_byte_and_restored(self):
        self.mock.write_text("#!/usr/bin/env python3\nimport os\nprint('READY',flush=True)\nprint('BYTE:',os.read(0,1).hex(),flush=True)\n")
        master,slave=pty.openpty()
        before=termios.tcgetattr(slave)
        proc=subprocess.Popen([str(self.wrapper)],stdin=slave,stdout=slave,stderr=slave)
        try:
            received=b""
            deadline=time.monotonic()+3
            while b"READY" not in received:
                ready,_,_=select.select([master],[],[],max(0,deadline-time.monotonic()))
                self.assertTrue(ready,received)
                received+=os.read(master,4096)
            os.write(master,b"\x03") # No Enter.
            while b"BYTE: 03" not in received:
                ready,_,_=select.select([master],[],[],max(0,deadline-time.monotonic()))
                self.assertTrue(ready,received)
                received+=os.read(master,4096)
            self.assertEqual(proc.wait(timeout=3),0)
            self.assertEqual(termios.tcgetattr(slave),before)
        finally:
            if proc.poll() is None:
                proc.kill();proc.wait()
            os.close(master);os.close(slave)

    def test_failed_terminal_setup_never_launches_buffered_game(self):
        stub=pathlib.Path(self.temp.name)/"stty"
        stub.write_text("#!/bin/sh\nif [ \"$1\" = -g ]; then echo mock-mode; exit 0; fi\nexit 1\n")
        stub.chmod(0o755)
        env=dict(os.environ,PATH=f"{self.temp.name}:{os.environ['PATH']}")
        master,slave=pty.openpty()
        proc=subprocess.Popen([str(self.wrapper)],stdin=slave,stdout=slave,stderr=slave,env=env)
        try:
            self.assertNotEqual(proc.wait(timeout=3),0)
            self.assertTrue(select.select([master],[],[],1)[0])
            text=os.read(master,4096)
            self.assertIn(b"Cannot enable immediate keypress input",text)
            self.assertNotIn(b"READY",text)
        finally:
            if proc.poll() is None:
                proc.kill();proc.wait()
            os.close(master);os.close(slave)

    def test_remote_arguments_are_not_forwarded_to_dispatcher(self):
        self.mock.write_text("#!/usr/bin/env python3\nimport sys\nprint('ARGS:',sys.argv[1:])\n")
        proc=subprocess.run([str(self.wrapper),"-c","--game","rogue-access"],
                            input=b"",capture_output=True,timeout=3,check=True)
        self.assertIn(b"ARGS: []",proc.stdout)

    def test_non_pty_script_input_still_works(self):
        proc = subprocess.run([str(self.wrapper)], input=b"x\n",
                              capture_output=True, timeout=3, check=True)
        self.assertIn(b"KEY:x", proc.stdout)

if __name__ == "__main__":
    unittest.main()
