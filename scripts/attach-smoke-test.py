#!/usr/bin/env python3
"""herdr remote-attach smoke test (run on the CLIENT machine).

Spawns `herdr --remote <target>` on a real pty with a fixed window size,
types a marker echo into the focused pane, and verifies the full loop:
TUI -> ssh bridge -> device server -> pane shell -> render stream back.

Exit 0 = attach alive after soak AND marker echoed back.
Usage: python3 attach-smoke-test.py [ssh-target] [soak-seconds]
"""

import fcntl
import os
import pty
import re
import select
import signal
import struct
import sys
import termios
import time

target = sys.argv[1] if len(sys.argv) > 1 else "ipad-ossh"
soak = float(sys.argv[2]) if len(sys.argv) > 2 else 10.0
marker = f"HERDR_SMOKE_{int(time.time())}"

pid, fd = pty.fork()
if pid == 0:
    os.environ["TERM"] = "xterm-256color"
    os.execv("/usr/local/bin/herdr", ["/usr/local/bin/herdr", "--remote", target])

# Real window size: a 0x0 pty makes herdr fail with "zero-sized grid".
fcntl.ioctl(fd, termios.TIOCSWINSZ, struct.pack("HHHH", 40, 120, 0, 0))


def pump(seconds: float) -> bytes:
    out = b""
    deadline = time.time() + seconds
    while time.time() < deadline:
        r, _, _ = select.select([fd], [], [], 0.3)
        if r:
            try:
                chunk = os.read(fd, 65536)
            except OSError:
                break
            if not chunk:
                break
            out += chunk
    return out


initial = pump(soak)
os.write(fd, f"echo {marker}\r".encode())
reply = pump(6)
try:
    os.kill(pid, signal.SIGKILL)
    os.waitpid(pid, 0)
except Exception:
    pass

text = (initial + reply).decode("utf-8", "replace")
text = re.sub(r"\x1b\][^\x07]*\x07", "", text)
plain = re.sub(r"\x1b\[[0-9;?]*[a-zA-Z]", "", text)

alive = len(initial) > 1024  # TUI produced real frames
echoed = marker in plain
print(f"target={target} soak={soak}s frame_bytes={len(initial)} alive={alive} marker_echoed={echoed}")
sys.exit(0 if (alive and echoed) else 1)
