"""Record terrain allocation, data and camera order on login and Overworld death."""

import argparse
from contextlib import closing
from itertools import groupby
from pathlib import Path
import struct
import tempfile

from reference_fall_restart import server
from reference_gameplay import ReferencePlayer, stage_visitors, string


class Trace(ReferencePlayer):
    def __init__(self, port, name):
        super().__init__(port, name)
        self.packet_trace = []
        self.terrain = []

    def read(self, size):
        data = super().read(size)
        if size == 9 and self.packet_trace and self.packet_trace[-1] == 0x32:
            x, z, allocate = struct.unpack(">iiB", data)
            self.terrain.append((len(self.packet_trace), (x, z), "allocate" if allocate else "unload"))
        return data

    def store_column(self, x, z, whole, mask, add, data):
        self.terrain.append((len(self.packet_trace), (x, z), "data"))
        super().store_column(x, z, whole, mask, add, data)

    def landed(self):
        return self.position and any(
            pos == tuple(c // 16 for c in self.position) and kind == "data"
            for _, pos, kind in self.terrain
        )

    def report(self, phase):
        trace = self.packet_trace
        landing = tuple(c // 16 for c in self.position)
        print(phase, self.mode, self.corrections[-1], self.abilities, flush=True)
        print(" ".join(f"{k:02x}x{len(list(g))}" for k, g in groupby(trace)), flush=True)
        events = [(i, kind) for i, pos, kind in self.terrain if pos == landing]
        camera = trace.index(13) + 1
        print("Camera", camera, "column", landing, events, flush=True)
        assert trace.index(0x33) + 1 > camera
        assert events[-1][1] == "data"
        assert sum(kind == "allocate" for _, _, kind in self.terrain) == 49
        if 9 in trace:
            assert 6 not in trace and trace.count(202) == 2
            assert trace[camera - 4:camera] == [202, 202, 9, 13]
            assert self.abilities == [(0, 0, 0, 0)] * 3
            assert [kind for _, _, kind in self.terrain[:49]] == ["unload"] * 49
            assert self.terrain[48][0] < camera - 3
            assert self.terrain[49][0] > camera
            return any(kind == "unload" for _, kind in events)
        assert trace[:3] == [1, 6, 202]
        assert trace.count(6) == trace.count(202) == 1
        assert self.abilities == [(self.mode, 0, self.mode, self.mode)]
        assert self.terrain[48][0] < camera


def trial(port, name, survival):
    with closing(Trace(port, name)) as p:
        p.wait(p.landed, seconds=20)
        assert p.mode == int(not survival) and p.login_dimension == 0
        p.report("Login " + name)
        if not survival:
            return
        p.pump(3.5)
        p.send(b"\x03" + string("/kill"))
        p.wait(lambda: p.health and p.health[0] <= 0)
        p.packet_trace.clear()
        p.terrain.clear()
        p.pump(1)
        assert 9 not in p.packet_trace and 13 not in p.packet_trace
        p.packet_trace.clear()
        p.terrain.clear()
        count = len(p.corrections)
        p.send(b"\x09" + struct.pack(">ibbH", 0, 1, 0, 256) + string("flat"))
        p.wait(lambda: p.respawns and len(p.corrections) > count)
        p.wait(p.landed, seconds=20)
        p.pump(1)
        assert p.respawns[0][0][0] == 0 and p.health[0] == 20
        previously_loaded = p.report("Respawn " + name)
        assert previously_loaded == (name == "Near")


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("jar", type=Path)
    jar = parser.parse_args().jar.resolve(strict=True)
    with tempfile.TemporaryDirectory() as tmp:
        root = Path(tmp)
        stage_visitors(root / "world", (1032, 4, 1032), offsets=(.5,), names=("Far",), survival=True)
        with server(jar, root, mode=0) as port:
            trial(port, "Near", True)
            trial(port, "Far", True)
    with tempfile.TemporaryDirectory() as tmp:
        with server(jar, Path(tmp)) as port:
            trial(port, "Builder", False)


if __name__ == "__main__":
    main()
