"""Villager and zombie door choices at night."""

from reference_plots import write_fields
from reference_snowman import creature
import time


def stage(world, scene):

    blocks = bytearray(4096)
    metadata = bytearray(2048)
    for y, block in enumerate((7, 3, 3, 2)):
        blocks[y * 256 : (y + 1) * 256] = bytes([block]) * 256

    def set_at(x, y, z, bid, meta=0):
        pos = 256 * y + 16 * z + x
        blocks[pos] = bid
        metadata[pos // 2] |= meta << (4 * (pos % 2))

    if scene.startswith("rooms"):
        pen = []
        door = 71 if scene.endswith("-iron") else 64
        lower = 5 if scene.endswith(("-open", "-power")) else 1
        for x in range(1, 14, 2):
            for z in range(7):
                for y in (4, 5):
                    for dx in (-1, 1):
                        set_at(x + dx, y, z, 1)
                    if z == 0:
                        set_at(x, y, z, 1)
                if z < 6:
                    set_at(x, 6, z, 1)
            set_at(x, 4, 6, door, lower)
            set_at(x, 5, 6, door, 8)
            if scene.endswith("-power"):
                set_at(x - 1, 4, 6, 69, 13)
            pen.append(creature(1024.5 + x, 1028.5, b"Villager", 20))
        write_fields(world, [(64, 64, blocks, metadata, [4] * 256)], {(64, 64): pen})
        return

    for z in range(3, 16):
        for x in (6, 8):
            for y in (4, 5, 6):
                set_at(x, y, z, 1)
        set_at(7, 6, z, 1)
        if z == 3:
            set_at(7, 4, z, 1)
            set_at(7, 5, z, 1)
    if scene in ("shut-player", "wood", "iron", "open", "wood-player", "iron-player"):
        door = 71 if "iron" in scene else 64
        set_at(7, 4, 6, door, 5 if scene in ("open", "shut-player") else 1)
        set_at(7, 5, 6, door, 8)
    hp = int(scene[2:]) if scene.startswith("hp") else 20
    pen = (
        [] if scene.endswith("-player") else [creature(1031.5, 1028.5, b"Villager", hp)]
    )
    write_fields(world, [(64, 64, blocks, metadata, [4] * 256)], {(64, 64): pen})


def trial(actor, watcher, string, scene):

    for p in (actor, watcher):
        p.status_events = []
        p.effects = []
    if scene.startswith("rooms"):
        actor.move(1031.5, 4, 1038.5)
        watcher.move(1033.5, 4, 1038.5)
        start = time.monotonic()
        print("villagers", watcher.births, flush=True)
        while time.monotonic() - start < 20:
            seen = len(watcher.effects)
            watcher.packet()
            for kind, x, y, z, _ in watcher.effects[seen:]:
                print(
                    "door",
                    round(time.monotonic() - start, 2),
                    kind,
                    (x, y, z),
                    watcher.block((x, 4, z)),
                    [
                        (i, tuple(round(n / 32, 2) for n in pos))
                        for i, pos in watcher.entity_positions.items()
                        if i in watcher.births and abs(pos[0] / 32 - x - 0.5) < 1
                    ],
                    flush=True,
                )
        actor.pump(0.2)
        for p in (actor, watcher):
            print("result", p.entity, p.effects, p.entity_positions, flush=True)
        return

    actor.move(1033.5, 4, 1033.5)
    watcher.move(
        1031.5,
        4,
        (
            1028.5
            if scene.endswith("-player")
            else 1043.5 if scene == "both-far" else 1038.5
        ),
    )
    if scene.endswith("-player") or scene.startswith("both"):
        actor.send(bytes([3]) + string("/gamemode Watcher 0"))
        watcher.wait(lambda: (3, 0) in watcher.reasons)
    actor.pump(0.2)
    print(
        "setup", actor.births, watcher.births, actor.block((1031, 4, 1030)), flush=True
    )
    actor.select(383, damage=54)
    start = time.monotonic()
    actor.use((1031, 3, 1035), 1, 383, 54)
    watcher.wait(lambda: any(k == 54 for k, _ in watcher.births.values()))
    zombie = next(i for i, (k, _) in watcher.births.items() if k == 54)
    watcher.trace_entity = zombie
    villager = next((i for i, (k, _) in watcher.births.items() if k == 120), None)
    actor.trace_entity = villager
    if scene == "shut-player":
        watcher.pump(0.8)
        actor.select(1)
        actor.use((1031, 4, 1030), 1, 1)
    end = time.monotonic() + (17 if scene.endswith("-player") else 10)
    while time.monotonic() < end:
        seen = len(watcher.effects)
        watcher.packet()
        for event in watcher.effects[seen:]:
            print("effect", round(time.monotonic() - start, 2), event, flush=True)
    actor.pump(0.2)
    print(
        "enemy path",
        [(round(t - start, 2), pos) for t, _, pos in watcher.movement_samples][:35],
        flush=True,
    )
    print("victim path", [pos for t, _, pos in actor.movement_samples][:24], flush=True)
    print("victim motion", actor.hurt_motion[:30], flush=True)
    for p in (actor, watcher):
        print(
            "result",
            p.entity,
            [(round(t - start, 2), i, s) for t, i, s in p.status_events],
            p.effects,
            p.block((1031, 4, 1030)),
            p.block((1031, 5, 1030)),
            p.health_events,
            p.drops,
            flush=True,
        )
