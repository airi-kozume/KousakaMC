"""Observe an imported young animal and an adult without holding tempting food."""
from concurrent.futures import ThreadPoolExecutor
from contextlib import closing
import json
import math
import time
import struct
import zlib
from pathlib import Path


def stage(world, species="Cow", gap=8., child_species=None):
    """Create a disposable native pasture; never modify an existing world."""
    child_species = child_species or species
    allowed = ("Pig", "Sheep", "Cow", "Chicken", "MushroomCow")
    assert species in allowed and child_species in allowed and 0 < gap < 24
    world.mkdir(exist_ok=False)
    (world / "region").mkdir()

    def tag(kind, key, body):
        key = key.encode()
        return struct.pack(">BH", kind, len(key)) + key + body

    def array(key, data):
        return tag(7, key, struct.pack(">i", len(data)) + data)

    def animal(name, x, age):
        encoded = name.encode()
        return b"".join((
            tag(8, "id", struct.pack(">H", len(encoded)) + encoded),
            tag(9, "Pos", struct.pack(">Biddd", 6, 3, x, 4., 8.5)),
            tag(9, "Motion", struct.pack(">Biddd", 6, 3, 0., 0., 0.)),
            tag(9, "Rotation", struct.pack(">Biff", 5, 2, 0., 0.)),
            tag(2, "Health", struct.pack(">h", {"Sheep": 8, "Chicken": 4}.get(name, 10))),
            tag(3, "Age", struct.pack(">i", age)),
            tag(3, "InLove", bytes(4)),
            tag(2, "Fire", struct.pack(">h", -1)),
            tag(2, "Air", struct.pack(">h", 300)),
            tag(1, "OnGround", bytes([1])), bytes(1)))

    regions = {}
    for cx in range(-1, 3):
        for cz in range(-1, 2):
            blocks = bytearray(4096)
            for y, block in enumerate((7, 3, 3, 1)):
                blocks[y*256:(y+1)*256] = bytes([block])*256
            section = (tag(1, "Y", bytes(1)) + array("Blocks", blocks)
                       + array("Data", bytes(2048)) + array("BlockLight", bytes(2048))
                       + array("SkyLight", bytes(512) + bytes([255])*1536) + bytes(1))
            herd = []
            if (cx, cz) == (0, 0):
                herd.append(animal(species, 5.5, 6000))
            if (cx, cz) == (int((5.5+gap)//16), 0):
                herd.append(animal(child_species, 5.5+gap, -24000))
            level = (tag(3, "xPos", struct.pack(">i", cx)) + tag(3, "zPos", struct.pack(">i", cz))
                     + tag(1, "TerrainPopulated", bytes([1])) + tag(4, "LastUpdate", bytes(8))
                     + array("Biomes", bytes([1])*256)
                     + tag(11, "HeightMap", struct.pack(">i", 256) + struct.pack(">256i", *([4]*256)))
                     + tag(9, "Sections", struct.pack(">Bi", 10, 1) + section)
                     + tag(9, "TileEntities", struct.pack(">Bi", 10, 0))
                     + tag(9, "Entities", struct.pack(">Bi", 10, len(herd)) + b"".join(herd)) + bytes(1))
            payload = bytes([2]) + zlib.compress(tag(10, "", tag(10, "Level", level) + bytes(1)))
            region = regions.setdefault((cx//32, cz//32), bytearray(8192))
            index = 4*((cz%32)*32+cx%32)
            sectors = (len(payload)+4+4095)//4096
            region[index:index+4] = struct.pack(">I", len(region)//4096*256+sectors)
            region.extend((struct.pack(">i", len(payload))+payload).ljust(sectors*4096, b"\0"))
    for (rx, rz), region in regions.items():
        (world / f"region/r.{rx}.{rz}.mca").write_bytes(region)
    (world / "following.json").write_text(json.dumps(dict(species=species, child_species=child_species, gap=gap)))


def observe(port, actor, lead=False):
    with closing(type(actor)(port, "Watcher")) as watcher:
        for peer in (actor, watcher):
            peer.wait(lambda: any(m[0] in (90,91,92,93,96) and m[2][12][0] < 0 for m in peer.mobs.values()) and
                      any(m[0] in (90,91,92,93,96) and m[2][12][0] >= 0 for m in peer.mobs.values()))
        child = next(eid for eid, m in actor.mobs.items() if m[0] in (90,91,92,93,96) and m[2][12][0] < 0)
        adult = next(eid for eid, m in actor.mobs.items() if m[0] in (90,91,92,93,96) and m[2][12][0] >= 0)

        if lead:
            for peer in (actor, watcher):
                peer.wait(lambda: peer.position is not None)
            actor.move(9.5, 4., 8.5)
            watcher.move(14.5, 4., 5.5)
            def both(test):
                try:
                    with ThreadPoolExecutor(max_workers=2) as pool:
                        list(pool.map(lambda p: p.wait(lambda: test(p.mobs[child][1]), seconds=15), [actor,watcher]))
                except Exception:
                    print("Following failure",[(p.position,p.corrections,p.mobs[child],p.mobs[adult],p.mode,p.slots.get((0,36))) for p in (actor,watcher)],flush=True)
                    raise
            both(lambda pos: pos[0] >= 17*32)
            actor.select(296)
            actor.wait(lambda: actor.slots.get((0,36)) == (296,1,0))
            with ThreadPoolExecutor(max_workers=2) as pool:
                list(pool.map(lambda p: p.pump(1.5), [actor,watcher]))
            print("Wheat with a nearer empty-handed observer",actor.mobs[child][1],watcher.mobs[child][1],flush=True)
            assert all(p.mobs[child][1][0] >= 17*32 for p in (actor,watcher))
            for step in range(1, 31):
                watcher.move(14.5, 4., 5.5+step*.5)
                watcher.pump(.05)
            both(lambda pos: pos[0] <= 12*32)
            actor.send(bytes([16])+struct.pack(">h", 1))
            both(lambda pos: pos[0] >= 17*32)
            print("Both original observers saw the calf cross, follow wheat and return to its penned adult",flush=True)
            return

        def trace(peer):
            start=time.monotonic()
            samples=[]
            while time.monotonic()-start < 12:
                now=time.monotonic()-start
                if not samples or now-samples[-1][0] >= .5:
                    parent=tuple(v/32 for v in peer.mobs[adult][1])
                    calf=tuple(v/32 for v in peer.mobs[child][1])
                    samples.append((round(now,3),parent,calf,round(math.dist(parent,calf),3)))
                peer.packet()
            same=peer.mobs[adult][0] == peer.mobs[child][0]
            return dict(observer=peer.entity, same_species=same, samples=samples)

        with ThreadPoolExecutor(max_workers=2) as pool:
            traces=list(pool.map(trace,[actor,watcher]))
        for result in traces:
            print(json.dumps(result),flush=True)
            if result['same_species'] and 5 < result['samples'][0][3] <= 8:
                assert min(s[3] for s in result['samples']) < 4


if __name__ == "__main__":
    import argparse
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("destination", type=Path)
    parser.add_argument("--species", default="Cow")
    parser.add_argument("--child-species")
    parser.add_argument("--gap", type=float, default=8.)
    args = parser.parse_args()
    stage(args.destination, args.species, args.gap, args.child_species)
