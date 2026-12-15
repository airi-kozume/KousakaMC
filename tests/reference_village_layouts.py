"""Survey flat village footprints in temporary saves from a local reference jar."""

import argparse
import contextlib
import io
import json
import socket
import struct
import subprocess
import tempfile
import time
import zlib
from collections import Counter
from pathlib import Path

from reference_gameplay import ReferencePlayer, stage_visitors


def generate(jar, path, seed, *, early_stop=False):
    with socket.socket() as s:
        s.bind(("127.0.0.1", 0))
        port = s.getsockname()[1]
    stage_visitors(path / "world", (192, 40, 192))
    (path / "server.properties").write_text(
        f"server-ip=127.0.0.1\nserver-port={port}\nonline-mode=false\nlevel-type=FLAT\nlevel-seed={seed}\nview-distance=15\nspawn-npcs=true\nspawn-animals=false\nspawn-monsters=false\nallow-flight=true\n"
    )
    with (path / "console.log").open("w") as log:
        proc = subprocess.Popen(
            ["java", "-Xmx384M", "-jar", str(jar), "nogui"],
            cwd=path,
            stdin=subprocess.PIPE,
            stdout=log,
            stderr=log,
        )
        try:
            for _ in range(200):
                if "Done (" in (path / "console.log").read_text(errors="replace"):
                    break
                if proc.poll() is not None:
                    raise RuntimeError("startup failure")
                time.sleep(0.1)
            else:
                raise TimeoutError("reference server startup")
            with contextlib.closing(ReferencePlayer(port, "QA")) as peer:
                if early_stop:
                    # Terrain has loaded by login. Minimize AI ticks before saving occupants.
                    peer.wait(lambda: hasattr(peer, "entity"), seconds=25)
                else:
                    peer.wait(
                        lambda: peer.position and len(peer.columns) >= 60, seconds=25
                    )
                    peer.pump(1)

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
        if proc.returncode:
            raise RuntimeError(f"reference exit {proc.returncode}")


def nbt(data):
    f = io.BytesIO(data)

    def read(fmt):
        return struct.unpack(">" + fmt, f.read(struct.calcsize(">" + fmt)))[0]

    def text():
        return f.read(read("H")).decode(errors="replace")

    def get(tag):
        if 0 < tag < 7:
            return read("bhiqfd"[tag - 1])
        if tag in (7, 11):
            return f.read(read("i") * (1 if tag == 7 else 4))
        if tag == 8:
            return text()
        if tag == 9:
            t = read("B")
            return [get(t) for _ in range(read("i"))]
        if tag == 10:
            d = {}
            while t := read("B"):
                k = text()
                d[k] = get(t)
            return d
        raise ValueError(tag)

    assert read("B") == 10
    text()
    return get(10)["Level"]


def load(root):
    blocks = {}
    villagers = []
    chunks = set()
    for path in (root / "world/region").glob("*.mca"):
        r = path.read_bytes()
        for i in range(0, 4096, 4):
            start = int.from_bytes(r[i : i + 3], "big") * 4096
            if not start:
                continue
            n = int.from_bytes(r[start : start + 4], "big")
            assert r[start + 4] == 2
            col = nbt(zlib.decompress(r[start + 5 : start + n + 4]))
            x, z = col["xPos"], col["zPos"]
            if col["TerrainPopulated"]:
                chunks.add((x, z))
            villagers.extend(
                (e["Pos"], e["Profession"])
                for e in col["Entities"]
                if e["id"] == "Villager"
            )
            for sec in col["Sections"]:
                if sec["Y"] != 0:
                    continue
                for k, v in enumerate(sec["Blocks"][1024:], 1024):
                    if v:
                        blocks[(x * 16 + k % 16, k // 256, z * 16 + (k // 16) % 16)] = v
    return blocks, villagers, chunks


def measure(root, seed):
    b, v, c = load(root)

    def get(x, y, z):
        return b.get((x, y, z), 0)

    wells = [
        (x, z)
        for (x, y, z), id in b.items()
        if y == 6
        and id == 85
        and all(get(x + i, 6, z + j) == 85 for i, j in [(0, 3), (3, 0), (3, 3)])
        and get(x + 1, 8, z + 1) == 4
    ]
    # Reject incomplete samples and overlapping survey windows.
    for wx, wz in sorted(wells):
        if not all(
            (i, j) in c
            for i in range((wx - 80) // 16, (wx + 80) // 16 + 1)
            for j in range((wz - 80) // 16, (wz + 80) // 16 + 1)
        ):
            continue
        if any(0 < max(abs(x - wx), abs(z - wz)) < 161 for x, z in wells):
            continue

        def near(x, z):
            return abs(x - wx) <= 80 and abs(z - wz) <= 80

        counts = Counter(m for (x, y, z), m in v if near(x, z))
        local = {(x, y, z): k for (x, y, z), k in b.items() if near(x, z)}

        def cells(y, k):
            return {(x, z) for (x, j, z), n in local.items() if y == j and n == k}

        def size(y, k):
            return len(cells(y, k))

        footprints = {
            (x, z) for (x, y, z), k in local.items() if y == 4 and k not in (67, 13, 85)
        }
        if max(max(abs(x - wx), abs(z - wz)) for x, z in footprints) > 74:
            continue
        box = [max(values) - min(values) + 1 for values in zip(*footprints)]
        # These signatures are estimates. Skip sites with non-integral markers.
        # The 5x5 stone floor also needs four raised corner posts.
        squares = sum(
            all(get(x + i, 4, z + j) == 4 for i in range(5) for j in range(5))
            and all(
                get(x + i, 5, z + j) == 4 for i, j in ((0, 0), (4, 0), (0, 4), (4, 4))
            )
            for x, z in cells(4, 4)
        )
        smiths = size(5, 54)
        if size(7, 47) != 7 * size(5, 58) or size(5, 11) != 2 * smiths:
            continue
        hut_logs = size(5, 17) - 3 * smiths
        counters = size(4, 43)
        house_planks = size(4, 5) - 19 * (counters // 9)
        if hut_logs % 4 or house_planks % 53 or counters % 9 or size(4, 60) % 28:
            continue
        yield dict(
            seed=seed,
            well=[wx, wz],
            extent=box,
            professions=[counts[i] for i in range(5)],
            doors=size(5, 64),
            beds=size(4, 60) // 28,
            huts=hut_logs // 4,
            squares=squares,
            large=house_planks // 53,
            libraries=size(5, 58),
            towers=size(13, 65),
            smithies=smiths,
            butchers=counters // 9,
        )


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("jar", type=Path)
    parser.add_argument("seeds", type=int, nargs="*", default=list(range(1, 17)))
    args = parser.parse_args()
    for seed in args.seeds:
        with tempfile.TemporaryDirectory(prefix="village-survey-") as world:
            root = Path(world)
            generate(args.jar.resolve(strict=True), root, seed)
            for row in measure(root, seed):
                print(json.dumps(row), flush=True)


if __name__ == "__main__":
    main()
