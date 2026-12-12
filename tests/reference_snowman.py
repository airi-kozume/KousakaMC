"""Two visitors build a snow golem in each of 23 independent climate pens."""


def pens():
    for biome in sorted(
        range(23), key=lambda i: (i // 5, i if i // 5 % 2 == 0 else -i)
    ):
        yield biome, 1 + (biome % 5) * 3, 1 + (biome // 5) * 3


def stage(world):
    from reference_plots import write_fields

    blocks = bytearray(4096)
    biomes = bytearray(256)
    for y, block in enumerate((7, 3, 3, 2)):
        blocks[y * 256 : (y + 1) * 256] = bytes([block]) * 256
    for biome, x, z in pens():
        for dz in range(-1, 2):
            for dx in range(-1, 2):
                cell = (z + dz) * 16 + x + dx
                biomes[cell] = biome
                if abs(dx) + abs(dz) == 1:
                    for y in (4, 5):
                        blocks[y * 256 + cell] = 20
    write_fields(world, [(64, 64, blocks, bytes(2048), [4] * 256)], biomes=biomes)


def trial(actor, watcher):
    actor.status_events = []
    watcher.status_events = []
    cells = []
    for biome, dx, dz in pens():
        x, z = 1024 + dx, 1024 + dz
        actor.move(x + 1.5, 4, z + 1.5)
        actor.select(80)
        for h in (4, 5):
            actor.use((x, h - 1, z), 1, 80)
            actor.expect({(x, h, z): (80, 0)})
        actor.select(86)
        actor.use((x, 5, z), 1, 86)
        watcher.wait(
            lambda: any(
                k == 97 and p[0] == x and p[2] == z for k, p in watcher.births.values()
            )
        )
        eid = next(
            i
            for i, (kind, p) in watcher.births.items()
            if kind == 97 and p[0] == x and p[2] == z
        )
        cells.append((biome, eid, (x, 4, z)))
    watcher.pump(3)
    actor.pump(0.3)
    for biome, eid, pos in cells:
        for peer in (actor, watcher):
            statuses = [s for _, i, s in peer.status_events if i == eid]
            print(
                "Biome",
                biome,
                "peer",
                peer.entity,
                "surface",
                peer.block(pos),
                "statuses",
                statuses,
                flush=True,
            )

            assert peer.block(pos) == (
                (78, 0)
                if biome in (0, 3, 4, 5, 7, 9, 10, 11, 12, 13, 18, 19, 20)
                else (0, 0)
            )
            assert statuses == ([2, 2, 2, 2, 3] if biome in (2, 8, 17, 21, 22) else [])

    _, _, snow = next(row for row in cells if row[0] == 20)
    actor.move(snow[0] + 1.5, 4, snow[2] + 1.5)
    actor.dig(snow)
    for peer in (actor, watcher):
        peer.expect({snow: (0, 0)})
        peer.expect({snow: (78, 0)})
        print("Snow renewed", peer.entity, snow)


def creature(x, z, name=b"SnowMan", hp=4, y=4.0):
    import struct

    def tag(kind, name, data):
        return struct.pack(">BH", kind, len(name)) + name.encode() + data

    def vec(name, xyz):
        return tag(9, name, struct.pack(">Biddd", 6, 3, *xyz))

    return (
        tag(8, "id", struct.pack(">H", len(name)) + name)
        + vec("Pos", (x, y, z))
        + vec("Motion", (0.0, 0.0, 0.0))
        + tag(9, "Rotation", struct.pack(">Biff", 5, 2, 0.0, 0.0))
        + tag(2, "Health", struct.pack(">h", hp))
        + tag(2, "Fire", struct.pack(">h", -1))
        + tag(2, "Air", struct.pack(">h", 300))
        + tag(1, "OnGround", bytes([1]))
        + bytes(1)
    )


def offsets():
    for n, delta in enumerate((0.0, 0.1, 0.19, 0.21, 0.24, 0.26, 0.29, 0.31)):
        yield 2 + n % 4 * 4, 2 + n // 4 * 4, delta, 2
    for n, support in enumerate((20, 79, 18, 89, 44, 5, 1, 46)):
        yield 2 + n % 4 * 4, 10 + n // 4 * 4, 0.0, support


def stage_offsets(world):
    from reference_plots import write_fields

    blocks = bytearray(4096)
    entities = []
    for y, block in enumerate((7, 3, 3, 2)):
        blocks[y * 256 : (y + 1) * 256] = bytes([block]) * 256
    for x, z, delta, support in offsets():
        for dz in range(-2, 2):
            for dx in range(-2, 2):
                cell = (z + dz) * 16 + x + dx
                if dx in (-1, 0) and dz in (-1, 0):
                    blocks[3 * 256 + cell] = support
                else:
                    for y in (4, 5):
                        blocks[y * 256 + cell] = 20
        entities.append(creature(1024 + x + delta, 1024 + z))
    write_fields(
        world,
        [(64, 64, blocks, bytes(2048), [4] * 256)],
        entities={(64, 64): entities},
        biomes=bytes([4]) * 256,
    )


def offset_trial(actor, watcher):
    for peer in (actor, watcher):
        peer.wait(lambda: len([k for k, _ in peer.births.values() if k == 97]) >= 16)
        peer.pump(0.1)
        for x, z, delta, support in offsets():
            cells = [
                (1024 + x + dx, 4, 1024 + z + dz) for dx in (-1, 0) for dz in (-1, 0)
            ]
            print(
                "Footprint",
                peer.entity,
                delta,
                support,
                [peer.block(c)[0] for c in cells],
                flush=True,
            )

            if z >= 10:
                expected = 0 if support in (20, 79, 44) else 78
                assert all(peer.block(c) == (expected, 0) for c in cells)


def stage_duel(world, target, distance, open_field=False, defender="snow"):
    if defender in ("iron-built", "iron-provoked"):
        import reference_iron

        reference_iron.stage_punch(world, defender == "iron-built")
        return
    from reference_plots import write_fields

    blocks = bytearray(4096)
    for y, block in enumerate((7, 3, 3, 2)):
        blocks[y * 256 : (y + 1) * 256] = bytes([block]) * 256
    # Window at head height. Shade the target from daylight.
    for z, forward in (
        ((13, -1), (13 - distance, 1))
        if not open_field and target in (51, 54, 57, 61)
        else ()
    ):
        for dz in range(-1, 2):
            for dx in range(-1, 2):
                cell = (z + dz) * 16 + 7 + dx
                if dx or dz:
                    blocks[4 * 256 + cell] = 20
                    if dx or dz != forward:
                        blocks[5 * 256 + cell] = 20
                blocks[6 * 256 + cell] = 1
    write_fields(
        world,
        [(64, 64, blocks, bytes(2048), [4] * 256)],
        {
            (64, 64): [
                (
                    creature(1031.5, 1037.5, b"VillagerGolem", 100)
                    if defender == "iron"
                    else creature(1031.5, 1037.5)
                )
            ]
        },
    )


def duel(actor, watcher, target, distance, seconds, defender="snow"):
    import time

    species = 99 if defender == "iron" else 97

    for p in (actor, watcher):
        p.status_events = []
        p.wait(lambda: any(k == species for k, _ in p.births.values()))
    actor.select(383, damage=target)
    start = time.monotonic()
    actor.use((1031, 3, 1037 - distance), 1, 383, target)
    watcher.wait(lambda: any(k == target for k, _ in watcher.births.values()))
    mob = next(i for i, (k, _) in watcher.births.items() if k == target)
    actor.trace_entity = mob
    watcher.trace_entity = next(
        i for i, (k, _) in watcher.births.items() if k == species
    )
    watcher.pump(seconds or (7 if target in (51, 54, 57, 61) else 3.1))
    actor.pump(0.15)
    print(
        "Defender motion",
        [(round(t - start, 3), pos) for t, _, pos in watcher.movement_samples],
        flush=True,
    )
    print("Target path", [pos for _, _, pos in actor.movement_samples], flush=True)
    if species == 99:
        print(
            "Velocity",
            [v for kind, v in actor.hurt_motion if kind == "velocity"],
            flush=True,
        )
    for p in (actor, watcher):
        print(
            "Duel",
            target,
            "peer",
            p.entity,
            "pos",
            p.mobs.get(mob),
            "shots",
            [
                (
                    round(p.object_times[i] - start, 3),
                    kind,
                    owner,
                    origin,
                    p.object_velocities.get(i, velocity),
                )
                for i, (kind, owner, origin, velocity) in p.objects.items()
                if kind in (60, 61, 64)
            ],
            "status",
            [(round(t - start, 3), i, s) for t, i, s in p.status_events],
            flush=True,
        )

        shots = [(eid, data) for eid, data in p.objects.items() if data[0] == 61]
        if species == 99 or distance != 6:
            continue
        if target in (51, 52, 54, 57, 58, 59, 60, 61):
            assert shots and all(data[1] == 0 and data[3] is None for _, data in shots)
            assert shots[0][0] in p.object_velocities
        else:
            assert not shots


def stage_blazes(world):
    from reference_plots import write_fields

    blocks = bytearray(4096)
    for y, block in enumerate((7, 3, 3, 2)):
        blocks[y * 256 : (y + 1) * 256] = bytes([block]) * 256
    targets = []
    for x, hp in ((1, 3), (14, 4)):
        for dx, dz in ((1, 0), (-1, 0), (0, -1), (0, 1)):
            blocks[4 * 256 + (7 + dz) * 16 + x + dx] = 20
        blocks[6 * 256 + 7 * 16 + x] = 1
        targets.append(creature(1024 + x + 0.5, 1031.5, b"Blaze", hp))
    write_fields(world, [(64, 64, blocks, bytes(2048), [4] * 256)], {(64, 64): targets})


def blazes(actor, watcher):
    for p in (actor, watcher):
        p.status_events = []
        p.wait(lambda: len([k for k, pos in p.births.values() if k == 61]) == 2)
    targets = {x: e for e, (k, (x, y, z)) in actor.births.items() if k == 61}
    for p, x in ((actor, 1025), (watcher, 1038)):
        p.select(80)
        for h in (4, 5):
            p.use((x, h - 1, 1034), 1, 80)
            p.expect({(x, h, 1034): (80, 0)})
        p.select(86)
        p.use((x, 5, 1034), 1, 86)
    watcher.pump(7)
    actor.pump(0.15)
    for p in (actor, watcher):
        events = [
            [s for _, i, s in p.status_events if i == targets[x]] for x in (1025, 1038)
        ]
        print(
            "Paired blazes",
            p.entity,
            "statuses",
            events,
            "orbs",
            p.orbs,
            "drops",
            [s for s, _, _ in p.drops.values()],
            flush=True,
        )
        print("Fresh launches", [pos for k, _, pos, _ in p.objects.values() if k == 61])
        # Four HP survives the first hit. A blaze can kill its attacker before
        # the second snowball lands, so a later second hit is optional.
        assert events[0] == [2, 3] and events[1] in (
            [2],
            [2, 2, 3],
        ), "repeat if the first volley missed"
        assert not p.orbs and all(s[0] != 369 for s, _, _ in p.drops.values())
