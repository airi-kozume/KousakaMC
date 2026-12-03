"""Observe natural lightning from two players on a stormy 1.2.5 world."""

import time
from concurrent.futures import ThreadPoolExecutor


def watch(actor, watcher, herd=False):
    def sample(peer):
        end = time.monotonic() + (160 if herd else 70)
        seen = 0
        sightings = []
        while time.monotonic() < end:
            peer.packet()
            for event in peer.lightning[seen:]:
                entity, kind, x, y, z = event
                position = (x / 32, y / 32, z / 32)
                source = tuple(map(int, position))
                block = peer.block(source)
                sightings.append(event)
                print(
                    "Bolt",
                    peer.entity,
                    entity,
                    kind,
                    position,
                    "loaded block",
                    block,
                    flush=True,
                )
            seen = len(peer.lightning)
        if herd:
            pigmen = {
                eid: loc for eid, (kind, loc) in peer.births.items() if kind == 57
            }
            charged = {
                eid: pos
                for eid, (kind, pos, meta) in peer.mobs.items()
                if kind == 50 and meta.get(17, (0,))[0]
            }
            initial = {
                kind: sum(1 for mob, _ in peer.births.values() if mob == kind)
                for kind in (50, 90)
            }
            print(
                "Herd",
                peer.entity,
                initial,
                "pigmen",
                pigmen,
                "charged",
                charged,
                flush=True,
            )
        return sightings

    with ThreadPoolExecutor(max_workers=2) as readers:
        a, b = tuple(readers.map(sample, (actor, watcher)))
    common = set(a).intersection(b)
    print("Observer totals", len(a), len(b), "identical", len(common), flush=True)
    for peer, bolts in ((actor, a), (watcher, b)):
        print(
            "Listener",
            peer.entity,
            "dimension",
            peer.login_dimension,
            "position",
            peer.corrections[-1],
            "bolts",
            [b[0] for b in bolts],
            flush=True,
        )
    if (
        actor.login_dimension == watcher.login_dimension
        and abs(actor.position[0] - watcher.position[0]) < 32
    ):
        assert common


def stage_herd(world, fuse=None):
    """Build a private flat Anvil fixture with alternating pig and creeper pens."""
    import struct
    import zlib

    def tag(kind, name, body):
        key = name.encode()
        return struct.pack(">BH", kind, len(key)) + key + body

    def flat_mob(x, z, name):
        def vec(key, fmt, kind, values):
            return tag(
                9,
                key,
                struct.pack(">Bi", kind, len(values)) + struct.pack(fmt, *values),
            )

        return b"".join(
            (
                tag(8, "id", struct.pack(">H", len(name)) + name),
                vec("Pos", ">ddd", 6, (x + 0.5, 4.0, z + 0.5)),
                vec("Motion", ">ddd", 6, (0.0, 0.0, 0.0)),
                vec("Rotation", ">ff", 5, (0.0, 0.0)),
                tag(2, "Health", struct.pack(">h", 10 if name == b"Pig" else 20)),
                (
                    tag(1, "powered", bytes([1]))
                    if fuse == "charged-fuse" and name == b"Creeper"
                    else b""
                ),
                tag(2, "Fire", struct.pack(">h", -1)),
                tag(2, "Air", struct.pack(">h", 300)),
                tag(1, "OnGround", bytes([1])),
                bytes(1),
            )
        )

    def array(name, values):
        return tag(7, name, struct.pack(">i", len(values)) + values)

    blocks = bytearray(4096)
    for y, block in enumerate([7, 3, 3, 2]):
        blocks[y * 256 : (y + 1) * 256] = bytes([block]) * 256
    for x in (() if fuse else (2, 6, 10, 14)):
        for z in (2, 6, 10, 14):
            for dx, dz in ((1, 0), (-1, 0), (0, 1), (0, -1)):
                for y in (4, 5):
                    blocks[y * 256 + (z + dz) * 16 + x + dx] = 20
    section = (
        tag(1, "Y", bytes(1))
        + array("Blocks", blocks)
        + array("Data", bytes(2048))
        + array("BlockLight", bytes(2048))
        + array("SkyLight", bytes(512) + bytes([255]) * 1536)
        + bytes(1)
    )
    common = (
        tag(1, "TerrainPopulated", bytes([1]))
        + tag(4, "LastUpdate", bytes(8))
        + array("Biomes", bytes([1]) * 256)
        + tag(
            11, "HeightMap", struct.pack(">i", 256) + struct.pack(">256i", *([4] * 256))
        )
        + tag(9, "Sections", struct.pack(">Bi", 10, 1) + section)
        + tag(9, "TileEntities", struct.pack(">Bi", 10, 0))
    )
    directory = world / "region"
    directory.mkdir(exist_ok=False)
    regions = {}
    columns = [0] if fuse else range(-4, 5)
    for cx in columns:
        for cz in columns:
            herd = [
                flat_mob(
                    16 * cx + x, 16 * cz + z, b"Pig" if (x + z) % 8 == 4 else b"Creeper"
                )
                for x in (2, 6, 10, 14)
                for z in (2, 6, 10, 14)
            ]
            if fuse:
                herd = [flat_mob(2, 2, b"Creeper")]
            entities = tag(
                9, "Entities", struct.pack(">Bi", 10, len(herd)) + b"".join(herd)
            )
            level = (
                tag(3, "xPos", struct.pack(">i", cx))
                + tag(3, "zPos", struct.pack(">i", cz))
                + common
                + entities
                + bytes(1)
            )
            payload = bytes([2]) + zlib.compress(
                tag(10, "", tag(10, "Level", level) + bytes(1))
            )
            region = regions.setdefault((cx // 32, cz // 32), bytearray(8192))
            index = 4 * ((cz % 32) * 32 + cx % 32)
            sectors = (len(payload) + 4 + 4095) // 4096
            region[index : index + 4] = struct.pack(
                ">I", len(region) // 4096 * 256 + sectors
            )
            region.extend(
                (struct.pack(">i", len(payload)) + payload).ljust(
                    sectors * 4096, b"\x00"
                )
            )
    for (rx, rz), region in regions.items():
        (directory / f"r.{rx}.{rz}.mca").write_bytes(region)


def fuse(actor, watcher, string, charged):
    for p in (actor, watcher):
        p.wait(lambda: any(kind == 50 for kind, _, _ in p.mobs.values()))
        print(
            "Creeper before fuse",
            p.entity,
            [(eid, meta) for eid, (kind, pos, meta) in p.mobs.items() if kind == 50],
            flush=True,
        )
        assert any(
            meta.get(17) == (int(charged),)
            for kind, _, meta in p.mobs.values()
            if kind == 50
        )
    actor.send(bytes([3]) + string("/gamemode QA 0"))
    actor.wait(lambda: actor.mode == 0)
    for p in (actor, watcher):
        p.wait(lambda: bool(p.explosions), seconds=12)
        print(
            "Creeper blast",
            p.entity,
            p.explosions[-1][:2],
            "blocks",
            len(p.explosions[-1][2]),
            flush=True,
        )
    assert actor.explosions[-1] == watcher.explosions[-1]
    assert actor.explosions[-1][1] == (6.0 if charged else 3.0)
