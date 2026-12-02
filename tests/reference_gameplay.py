"""Black-box gameplay probes against a locally supplied original 1.2.5 server.

Run: python3 tests/reference_gameplay.py /path/to/server.jar
Only the temporary loopback reference instance accepts synthetic identities.
"""
import argparse
import hashlib
import math
from pathlib import Path
import socket
import struct
import subprocess
import tempfile
import time
import zlib


def string(value):
    data = value.encode("utf-16-be")
    return struct.pack(">H", len(data) // 2) + data


class ReferencePlayer:
    def __init__(self, port):
        self.socket = socket.create_connection(("127.0.0.1", port), timeout=5)
        self.input = self.socket.makefile("rb")
        self.columns = {}
        self.changes = {}
        self.actions = []
        self.position = None
        self.socket.sendall(b"\x02" + string(f"QA;localhost:{port}"))
        assert self.read(1) == b"\x02" and self.text() == "-"
        self.socket.sendall(b"\x01" + struct.pack(">i", 29) + string("QA") + bytes(13))

    def read(self, size):
        data = self.input.read(size)
        if len(data) != size:
            raise EOFError(f"lost reference peer after {self.actions}")
        return data

    def unpack(self, layout):
        return struct.unpack(layout, self.read(struct.calcsize(layout)))

    def text(self):
        return self.read(2 * self.unpack(">H")[0]).decode("utf-16-be")

    def slot(self):
        item, = self.unpack(">h")
        if item >= 0:
            self.read(3)
            tagged = item in (261, 346, 359) or any(lo <= item <= hi for lo, hi in
                         [(256, 259), (267, 279), (283, 286), (290, 294), (298, 317)])
            if tagged:
                self.read(max(0, self.unpack(">h")[0]))

    def packet(self):
        packet, = self.unpack(">B")
        sizes = {4: 8, 5: 10, 6: 12, 8: 8, 21: 24, 22: 8, 28: 10,
                 29: 4, 30: 4, 31: 7, 32: 6, 33: 9, 34: 18, 35: 5, 38: 5,
                 43: 8, 50: 9, 54: 12, 61: 17, 70: 2, 105: 5, 106: 4,
                 200: 5, 202: 4}
        if packet in sizes:
            self.read(sizes[packet])
        elif packet == 0:
            self.socket.sendall(b"\x00" + self.read(4))
        elif packet == 1:
            self.read(4)
            self.text()
            self.text()
            self.read(11)
        elif packet == 3:
            self.text()
        elif packet == 13:
            x, stance, y, z, yaw, pitch, ground = self.unpack(">ddddffB")
            self.position = (math.floor(x), math.floor(z))
            self.socket.sendall(b"\x0d" + struct.pack(">ddddffB", x, y, stance, z, 0, 0, ground))
        elif packet == 51:
            x, z, whole, mask, add, length, unused = self.unpack(">iiBHHii")
            assert 0 < length < 256 * 1024
            data = zlib.decompress(self.read(length))
            if whole:
                self.columns[x, z] = (mask, data)
        elif packet == 52:
            x, z, count, size = self.unpack(">iiHi")
            assert size == 4 * count
            for packed, material in struct.iter_unpack(">HH", self.read(size)):
                p = (16 * x + (packed >> 12), packed & 255, 16 * z + ((packed >> 8) & 15))
                self.changes[p] = (material >> 4, material & 15)
        elif packet == 53:
            x, y, z, block, meta = self.unpack(">iBiBB")
            self.changes[x, y, z] = (block, meta)
        elif packet == 103:
            self.read(3)
            self.slot()
        elif packet == 104:
            self.read(1)
            for _ in range(self.unpack(">H")[0]):
                self.slot()
        elif packet == 201:
            self.text()
            self.read(3)
        else:
            raise ValueError(f"unexpected packet {packet:#04x} after {self.actions}")

    def wait(self, ready):
        deadline = time.monotonic() + 6
        while not ready():
            if time.monotonic() > deadline:
                raise TimeoutError(f"seed 12529, actions={self.actions}, changes={self.changes}")
            self.packet()

    def select(self, item):
        self.socket.sendall(b"\x6b" + struct.pack(">hhBh", 36, item, 1, 0))

    def use(self, p, face, item):
        self.actions.append(("use", p, face, item))
        self.socket.sendall(b"\x0f" + struct.pack(">iBiBhBh", *p, face, item, 1, 0))

    def dig(self, p):
        self.actions.append(("dig", p))
        self.socket.sendall(b"\x0e" + struct.pack(">BiBiB", 0, *p, 1))

    def expect(self, state):
        self.wait(lambda: all(self.changes.get(p) == val for p, val in state.items()))

    def close(self):
        self.socket.sendall(b"\xff" + string("QA complete"))
        self.input.close()
        self.socket.close()


def scenario(player):
    player.wait(lambda: player.position is not None)
    x, z = player.position
    player.wait(lambda: (x // 16, z // 16) in player.columns)
    # Flat generator: bedrock, two layers of dirt, then grass at Y=3.
    base = (x + 2, 3, z)
    lower, upper = (x + 2, 4, z), (x + 2, 5, z)
    player.select(324)
    player.use(base, 1, 324)
    player.expect({lower: (64, 1), upper: (64, 8)})
    player.use(upper, 2, 324)
    player.expect({lower: (64, 5)})
    player.dig(upper)
    player.expect({lower: (0, 0), upper: (0, 0)})

    player.select(330)
    player.use(base, 1, 330)
    player.expect({lower: (71, 1), upper: (71, 8)})
    switch = (x + 2, 4, z + 1)
    player.select(69)
    player.use((switch[0], 3, switch[2]), 1, 69)
    player.wait(lambda: player.changes.get(switch) in [(69, 5), (69, 6)])
    mount = player.changes[switch][1]
    for opened in [True, False]:
        player.use(switch, 2, 69)
        player.expect({lower: (71, 5 if opened else 1), switch: (69, mount | (8 if opened else 0))})

    foot, head = (x - 2, 4, z), (x - 2, 4, z + 1)
    player.select(355)
    player.use((foot[0], 3, foot[2]), 1, 355)
    player.expect({foot: (26, 0), head: (26, 8)})
    player.dig(head)
    player.expect({foot: (0, 0), head: (0, 0)})
    print(f"seed 12529, origin {x},{z}: wooden door 1/8 -> 5/8 -> air; "
          f"iron door 1/8 -> 5/8 -> 1/8; lever {mount} -> {mount|8} -> {mount}; bed 0/8 -> air")


def main():
    args = argparse.ArgumentParser(description=__doc__)
    args.add_argument("jar", type=Path)
    jar = args.parse_args().jar.resolve()
    if hashlib.sha1(jar.read_bytes()).hexdigest() != "d8321edc9470e56b8ad5c67bbd16beba25843336":
        raise ValueError("This reference test expects the original 1.2.5 server")
    with tempfile.TemporaryDirectory(prefix="kousaka-reference-") as root:
        world = Path(root)
        with socket.socket() as s:
            s.bind(("127.0.0.1", 0))
            port = s.getsockname()[1]
        (world / "server.properties").write_text(
            f"server-ip=127.0.0.1\nserver-port={port}\nonline-mode=false\nlevel-type=FLAT\n"
            "level-seed=12529\ngamemode=1\nview-distance=3\nspawn-animals=false\n"
            "spawn-monsters=false\nspawn-npcs=false\n")
        (world / "ops.txt").write_text("QA\n")
        with (world / "console.log").open("w") as log:
            proc = subprocess.Popen(["java", "-Xmx384M", "-jar", str(jar), "nogui"],
                                    cwd=world, stdin=subprocess.PIPE, stdout=log, stderr=log)
            try:
                for _ in range(150):
                    if "Done (" in (world / "console.log").read_text(errors="replace"):
                        break
                    if proc.poll() is not None:
                        raise RuntimeError((world / "console.log").read_text(errors="replace"))
                    time.sleep(.1)
                player = ReferencePlayer(port)
                try:
                    scenario(player)
                finally:
                    player.close()
            finally:
                if proc.poll() is None:
                    proc.stdin.write(b"stop\n")
                    proc.stdin.flush()
                    try:
                        proc.wait(timeout=12)
                    except subprocess.TimeoutExpired:
                        proc.kill()
                        proc.wait()


if __name__ == "__main__":
    main()
