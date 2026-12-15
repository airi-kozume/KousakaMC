"""Compare a saved fall with a second fall after touching an elevated platform."""

import argparse
from contextlib import ExitStack, closing, contextmanager
import gzip
from pathlib import Path
import socket
import struct
import subprocess
import tempfile
import time

from reference_gameplay import ReferencePlayer, stage_visitors, string


@contextmanager
def server(jar, root, mode=1):
    with socket.socket() as sock:
        sock.bind(("127.0.0.1", 0))
        port = sock.getsockname()[1]
    (root / "server.properties").write_text(
        f"server-ip=127.0.0.1\nserver-port={port}\nonline-mode=false\nlevel-type=FLAT\n"
        "level-seed=12529\nview-distance=3\nallow-flight=true\nspawn-monsters=false\n"
        f"gamemode={mode}\ndifficulty=1\nspawn-animals=false\nspawn-npcs=false\n"
    )
    log = root / "console.log"
    with log.open("w") as output:
        proc = subprocess.Popen(["java", "-Xmx384M", "-jar", str(jar), "nogui"],
                                cwd=root, stdin=subprocess.PIPE, stdout=output,
                                stderr=subprocess.STDOUT)
        try:
            for _ in range(300):
                if "Done (" in log.read_text(errors="replace"):
                    break
                if proc.poll() is not None:
                    raise RuntimeError(log.read_text(errors="replace")[-1200:])
                time.sleep(.1)
            else:
                raise TimeoutError("reference server startup")
            yield port
        finally:
            if proc.poll() is None:
                proc.stdin.write(b"stop\n")
                proc.stdin.flush()
                try:
                    proc.wait(timeout=30)
                except subprocess.TimeoutExpired:
                    proc.kill()
                    proc.wait()
                    raise
            proc.stdin.close()
        assert proc.returncode == 0


def platform(port):
    with closing(ReferencePlayer(port, "Builder")) as builder:
        builder.wait(lambda: builder.position is not None)
        assert builder.mode == 1
        builder.select(1)
        for y in range(4, 10):
            builder.move(1036.5, y, 1032.5)
            builder.use((1035, y - 1, 1032), 1, 1)
            builder.expect({(1035, y, 1032): (1, 0)})


def distance(root, name):
    raw = gzip.decompress((root / "world" / "players" / (name + ".dat")).read_bytes())
    marker = b"\x00\x0cFallDistance"
    assert raw.count(marker) == 1
    off = raw.index(marker)
    assert raw[off - 1] == 5  # TAG_Float
    value, = struct.unpack_from(">f", raw, off + len(marker))
    print(name, "FallDistance TAG_Float", value, flush=True)
    return value


def step(player, x, y, grounded):
    player.send(struct.pack(">BddddB", 11, x, y, y + 1.62, 1032.5, grounded))
    player.grounded = grounded


def run(jar, root, restart):
    # Keep both clients connected through the clean stop.
    with ExitStack() as peers, server(jar, root) as port:
        if not restart:
            platform(port)
        a, b = [peers.enter_context(closing(ReferencePlayer(port, name)))
                for name in ("QA", "Watcher")]
        for player in a, b:
            player.grounded = restart and player is b
            player.wait(lambda: player.health and player.position is not None)
            print("Login", player.mode, player.corrections[-1], player.health, flush=True)
            assert player.mode == 0
            assert player.corrections[-1][2] == (10 if restart else 16.25)
            player.wait(lambda: player.block((1035, 9, 1032)) == (1, 0))
        time.sleep(3.3)
        if restart:
            step(b, 1036.5, 10, False)
        for y in (range(9, 3, -1) if restart else range(15, 9, -1)):
            step(a, 1032.5, y, y == 4)
            step(b, 1036.5 if restart else 1035.5, y, y == (4 if restart else 10))
            time.sleep(.05)
        for player, label in ((a, "QA"), (b, "Watcher")):
            player.send(b"\x03" + string(label))
            player.wait(lambda: f"<{label}> {label}" in player.chats)
            hp = [value for _, value in player.health_events]
            hits = [old - new for old, new in zip(hp, hp[1:]) if new < old]
            print(label, "HP", hp, "hits", hits, flush=True)
            if player is a:
                assert hits == ([9] if restart else [])
            else:
                # Watcher can regenerate between the two landings.
                assert hits == ([2] if restart else [3])


def main():
    args = argparse.ArgumentParser()
    args.add_argument("jar", type=Path)
    jar = args.parse_args().jar.resolve(strict=True)
    with tempfile.TemporaryDirectory() as tmp:
        root = Path(tmp)
        stage_visitors(root / "world", (1032, 16.25, 1032), offsets=(.5, 3.5), survival=True)
        stage_visitors(root / "world", (1036, 4, 1032), offsets=(.5,), names=("Builder",))
        for restart in (False, True):
            run(jar, root, restart)
            assert distance(root, "QA") == (0.0 if restart else 6.25)
            assert distance(root, "Watcher") == 0.0


if __name__ == "__main__":
    main()
