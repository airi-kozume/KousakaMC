"""Punched and unwounded zombie pigmen in isolated cells."""

from reference_plots import write_fields
from reference_snowman import creature
import re, zlib, struct
from collections import defaultdict


def layout():
    return [
        (0, 0),
        (10, 0),
        (15, 0),
        (22, 0),
        (30, 0),
        (31, 4),
        (32, 8),
        (33, 12),
        (34, 16),
        (40, 0),
        (32, 32),
        (30, 28),
        (0, 33),
        (5, 32),
        (22, 33),
    ]


def high_cells():
    return [(1026 + i * 3, 36 + i, 1026) for i in range(4)]


def stage(world, scenario):
    entities = defaultdict(list)
    plots = {}
    for cx in range(64, 68):
        for cz in range(64, 68):
            b = bytearray(4096)
            for y, bid in enumerate((7, 3, 3, 2)):
                b[256 * y : 256 * (y + 1)] = bytes([bid]) * 256
            plots[cx, cz] = b
    if scenario == "pigman-import":
        member = creature(1031.5, 1031.5, b"PigZombie", 20)
        entities[64, 64].append(member[:-1] + b"\x02\x00\x05Anger\x00\x05\x00")
        write_fields(
            world,
            [(x, z, b, bytes(2048), [4] * 256) for (x, z), b in plots.items()],
            entities,
        )
        return
    if scenario == "pigman-rally":
        entities[64, 64].append(creature(1029.5, 1028.5, b"PigZombie", 20))
    for dx, dz in layout():
        x, z = 1031 + dx, 1031 + dz
        entities[x // 16, z // 16].append(
            creature(
                x + 0.5,
                z + 0.5,
                b"PigZombie",
                1 if not dx and not dz and scenario == "pigman-lethal" else 20,
            )
        )
        for i in range(x - 1, x + 2):
            for j in range(z - 1, z + 2):
                if i != x or j != z:
                    for y in (4, 5):
                        if not dx and not dz and i == x - 1 and j == z and y == 5:
                            continue
                        plots[i // 16, j // 16][256 * y + 16 * (j % 16) + i % 16] = 1
                plots[i // 16, j // 16][256 * 6 + 16 * (j % 16) + i % 16] = 1
    upper = bytearray(4096)
    for x, y, z in high_cells():
        entities[64, 64].append(creature(x + 0.5, z + 0.5, b"PigZombie", 20, y))
        for i in range(x - 1, x + 2):
            for j in range(z - 1, z + 2):
                for h in range(y - 1, y + 3):
                    if not (i == x and j == z and h in (y, y + 1)):
                        upper[(h % 16) * 256 + (j % 16) * 16 + i % 16] = 1
    write_fields(
        world,
        [(cx, cz, b, bytes(2048), [4] * 256) for (cx, cz), b in plots.items()],
        entities,
        upper={(64, 64): (2, upper)},
    )


def samples(world, scenario):
    region = (world / "region/r.2.2.mca").read_bytes()
    for cx in range(64, 68):
        for cz in range(64, 68):
            pos = 4 * ((cx % 32) + 32 * (cz % 32))
            i = int.from_bytes(region[pos : pos + 3], "big") * 4096
            size = int.from_bytes(region[i : i + 4], "big")
            data = zlib.decompress(region[i + 5 : i + 4 + size])
            coords = [
                struct.unpack(">ddd", c)
                for c in re.findall(
                    b"\x09\x00\x03Pos\x06\x00\x00\x00\x03(.{24})", data, re.S
                )
            ]
            anger = [
                int.from_bytes(c, "big")
                for c in re.findall(b"\x02\x00\x05Anger(..)", data, re.S)
            ]
            if scenario == "pigman-import":
                for ticks in anger:
                    yield (cx, 0, cz), ticks
                continue
            # Random animals in other cells may also have Pos fields.
            coords = [
                (x, y, z)
                for x, y, z in coords
                if (int(x), int(y), int(z)) in high_cells()
                or (int(y) == 4 and (int(x) - 1031, int(z) - 1031) in layout())
            ]
            if scenario == "pigman-lethal" and cx == cz == 64:
                continue
            assert len(coords) == len(anger), (coords, anger)
            for (x, y, z), ticks in zip(coords, anger):
                yield (int(x) - 1031, int(y) - 4, int(z) - 1031), ticks


def trial(actor, watcher, scenario, string):
    if scenario == "pigman-import":
        for p in (actor, watcher):
            p.wait(lambda: any(k == 57 for k, _ in p.births.values()))
            p.status_events = []
        actor.send(bytes([3]) + string("/gamemode QA 0"))
        actor.wait(lambda: (3, 0) in actor.reasons)
        actor.pump(5.4)
        watcher.pump(0.2)
        damage = {1: 3, 2: 5, 3: 7}[actor.difficulty]
        print(
            "Native anger",
            actor.difficulty,
            actor.health_events,
            watcher.status_events,
            flush=True,
        )
        assert any(v == 20 - damage for _, v in actor.health_events)
        assert any(i == actor.entity and s == 2 for _, i, s in watcher.status_events)
        return
    for p in (actor, watcher):
        p.wait(
            lambda: any(
                k == 57 and pos == (1031, 4, 1031) for k, pos in p.births.values()
            )
        )
        p.status_events = []
    primary = next(
        i for i, (k, pos) in actor.births.items() if k == 57 and pos == (1031, 4, 1031)
    )
    if scenario == "pigman-rally":
        ally = next(
            i
            for i, (k, pos) in actor.births.items()
            if k == 57 and pos[0] < 1031 and pos[1] == 4
        )
        actor.send(bytes([3]) + string("/gamemode QA 0"))
        actor.send(bytes([3]) + string("/gamemode Watcher 0"))
        actor.wait(lambda: (3, 0) in actor.reasons)
        watcher.wait(lambda: (3, 0) in watcher.reasons)
        actor.pump(3.2)
        x, _, z = actor.mobs[ally][1]
        watcher.move(x / 32 - 1, 4, z / 32)
        print("Ally at", x / 32, z / 32, flush=True)
        actor.trace_entity = ally
    actor.move(1029.5, 4, 1031.5)
    actor.pump(0.35)
    if scenario == "pigman-snowball":
        actor.select(332)
        actor.send(bytes([12]) + struct.pack(">ffB", -90.0, 0.0, 1))
        actor.use((-1, 255, -1), 255, 332)
    elif scenario != "pigman-idle":
        if scenario == "pigman-lethal":
            actor.select(276)
        actor.send(bytes([7]) + struct.pack(">iiB", actor.entity, primary, 1))
    actor.pump(3.2 if scenario == "pigman-rally" else 0.25)
    watcher.pump(0.2)
    for p in (actor, watcher):
        print(p.entity, "hits", p.status_events, flush=True)
        assert any(i == primary and s == 2 for _, i, s in p.status_events) == (
            scenario != "pigman-idle"
        )

    if scenario == "pigman-rally":
        print("Ally path", actor.movement_samples, flush=True)
        assert any(i == actor.entity and s == 2 for _, i, s in watcher.status_events)
        assert watcher.health[0] == 20


def verify(world, scenario):
    if scenario == "pigman-rally":
        return
    values = dict(samples(world, scenario))
    print("Final anger", values, flush=True)
    if scenario == "pigman-import":
        assert list(values.values()) == [5]
        return
    for x, z in layout():
        if scenario == "pigman-lethal" and (x, z) == (0, 0):
            continue
        assert (values[x, 0, z] > 0) == (max(x, z) <= 32 and scenario != "pigman-idle")
    # Lethal hits can add Item records with Pos fields to the victim's chunk.
    if scenario != "pigman-lethal":
        for x, y, z in high_cells():
            assert (values[x - 1031, y - 4, z - 1031] > 0) == (
                y - 4 <= 33 and scenario != "pigman-idle"
            )
