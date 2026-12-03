"""Observe natural lightning from two players on a stormy 1.2.5 world."""

import time
from concurrent.futures import ThreadPoolExecutor


def watch(actor, watcher, herd=False, injury=False, fire=False):
    def sample(peer):
        end = time.monotonic() + (160 if herd or fire else 70)
        seen = 0
        if injury:
            peer.status_events = []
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
                    "time",
                    round(time.monotonic(), 3),
                    flush=True,
                )
            seen = len(peer.lightning)
        if fire:
            for when, cell, value in peer.block_events:
                print(
                    "Strike block", peer.entity, round(when, 3), cell, value, flush=True
                )
        if injury:
            for when, eid, status in peer.status_events:
                if status in (2, 3) and eid in peer.births:
                    kind, cell = peer.births[eid]
                    print(
                        "Mob status",
                        peer.entity,
                        round(when, 3),
                        kind,
                        cell,
                        status,
                        flush=True,
                    )
        if herd and not injury:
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


def stage_herd(world, fuse=None, injury=False, canopy=False):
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
                tag(
                    2,
                    "Health",
                    struct.pack(
                        ">h",
                        {b"Pig": 10, b"Cow": 10, b"Sheep": 8, b"Creeper": 20}[name],
                    ),
                ),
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
    if canopy:
        blocks[6 * 256 : 7 * 256] = bytes([20]) * 256
    for x in (() if fuse or canopy else (2, 6, 10, 14)):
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
    columns = (
        [0]
        if fuse
        else range(-8, 9) if canopy else range(-6, 7) if injury else range(-4, 5)
    )
    species = (b"Cow", b"Sheep") if injury else (b"Pig", b"Creeper")
    for cx in columns:
        for cz in columns:
            herd = [
                flat_mob(
                    16 * cx + x,
                    16 * cz + z,
                    species[0] if (x + z) % 8 == 4 else species[1],
                )
                for x in (2, 6, 10, 14)
                for z in (2, 6, 10, 14)
            ]
            if canopy:
                herd = []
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


def rescue(port, keeper, survivor, string, directory, offset, canopy=False):
    """Use the period operator teleport to move a Survival player to a fresh flash."""
    import math
    from reference_gameplay import stage_visitors

    keeper.send(bytes([3]) + string("/gamemode Watcher 0"))
    survivor.wait(lambda: survivor.mode == 0)
    survivor.pump(3.5)
    survivor.trace_entity = survivor.entity
    paired = any(
        len(e) == 4 and e[:2] == (survivor.entity, 12) for e in survivor.potion_events
    )
    if paired:
        keeper.send(bytes([3]) + string("/gamemode QA 0"))
        keeper.wait(lambda: keeper.mode == 0)
        keeper.trace_entity = keeper.entity
        keeper.pump(3.5)
    end = time.monotonic() + 160
    seen = len(keeper.lightning)
    trials = 0
    while time.monotonic() < end and trials < 7:
        keeper.packet()
        if seen == len(keeper.lightning):
            continue
        seen = len(keeper.lightning)
        eid, _, x, y, z = keeper.lightning[-1]
        cell = (x // 32, y // 32, z // 32)
        if canopy and cell[1] != 7:
            continue
        name = f"Lookout{trials}"
        trials += 1
        stage_visitors(
            directory,
            (cell[0], 4 if canopy else cell[1], cell[2]),
            offsets=(offset,),
            names=(name,),
        )
        began = time.monotonic()
        relay = type(keeper)(port, name)
        try:
            relay.wait(lambda: relay.position is not None)
            keeper.send(bytes([3]) + string("/tp Watcher " + name))
            if paired:
                keeper.send(bytes([3]) + string("/tp QA " + name))
            previous = len(survivor.health_events)
            control_start = len(keeper.health_events)
            survivor.watched_blocks.update(
                (cell[0] + dx, cell[1], cell[2] + dz)
                for dx in range(-1, 2)
                for dz in range(-1, 2)
            )
            survivor.hurt_motion.clear()
            survivor.wait(
                lambda: survivor.position == (math.floor(cell[0] + offset), cell[2])
            )
            paid = time.monotonic() - began
            survivor.pump(9.0 if canopy else 2.0)
            keeper.pump(0.2)
            relay.pump(0.2)
            print(
                "Standing at strike",
                eid,
                cell,
                "arrived after",
                round(paid, 3),
                "health",
                survivor.health_events[previous:],
                "fire",
                survivor.flag_events[-6:],
                "arrival pose",
                survivor.corrections[-1],
                "blocks at strike",
                [survivor.block((cell[0], cell[1] + dy, cell[2])) for dy in (-1, 0, 1)],
                "blocks at player",
                [
                    survivor.block(
                        (math.floor(cell[0] + offset), cell[1] + dy, cell[2])
                    )
                    for dy in (-1, 0, 1)
                ],
                "gear",
                {s: survivor.slots.get((0, s)) for s in (5, 6, 7, 8)},
                "new blocks",
                survivor.block_events[-16:],
                "unprotected control",
                keeper.health_events[control_start:] if paired else None,
                "motion",
                survivor.hurt_motion[-12:],
                "effects",
                survivor.potion_events,
                "observer flags",
                [(e, b) for e, b in relay.flag_events if e == survivor.entity],
                "seen by keeper",
                keeper.status.get(survivor.entity),
                flush=True,
            )
            if survivor.health[0] < 20 or (paired and keeper.health[0] < 20):
                break
        finally:
            relay.close()
