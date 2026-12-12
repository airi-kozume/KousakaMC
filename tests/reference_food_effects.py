"""Observe food values, status effects and colors on two Survival clients."""

from concurrent.futures import ThreadPoolExecutor
from contextlib import closing
import gzip, math, struct

cases = {
    "eyes": (375, 1),
    "apples": (322, 1),
    "full": (322, 1),
    "flesh": (367, 5),
    "chicken": (365, 9),
    "pork": (319, 1),
    "hunger": (367, 1),
}


def stage(world, visitors, mode):
    item, count = cases[mode]
    kit = [(i, item, 0, 0) for i in range(count)]
    visitors(
        world,
        (1032, 4, 1032),
        offsets=(0.5, 2.5),
        equipment=kit,
        target_equipment=kit,
        starving=mode != "full",
    )

    # Leave enough room to measure saturation without the food cap.
    if mode in ("eyes", "apples", "pork", "hunger"):
        for name in ("QA", "Watcher"):
            path = world / "players" / (name + ".dat")
            raw = gzip.decompress(path.read_bytes())
            field = b"\x03\x00\x09foodLevel"
            assert raw.count(field + bytes(4)) == 1
            path.write_bytes(gzip.compress(raw.replace(field + bytes(4), field + struct.pack(">i", 9))))


def saved(world, mode):
    for name in ("QA", "Watcher"):
        raw = gzip.decompress((world / "players" / (name + ".dat")).read_bytes())

        def read(key, kind="f"):
            return struct.unpack_from(">" + kind, raw, raw.index(key) + len(key))[0]

        if mode == "full":
            assert math.isclose(read(b"foodSaturationLevel"), 14.6, abs_tol=0.001)
        elif b"Duration" in raw:
            elapsed = 600 - read(b"Duration", "i")
            exhaustion = read(b"foodExhaustionLevel")
            print("Hunger elapsed", elapsed, "exhaustion", exhaustion, flush=True)
            assert math.isclose(exhaustion, 0.025 * elapsed, abs_tol=0.001)


def trial(port, actor, string, mode):
    with closing(type(actor)(port, "Watcher")) as watcher, ThreadPoolExecutor(max_workers=2) as pool:
        peers = actor, watcher

        def both(sec):
            list(pool.map(lambda p: p.pump(sec), peers))

        for p in peers:
            p.wait(lambda: p.position is not None)
            x, z = p.position
            p.move(x + 0.5, 4.0, z + 0.5)
        both(0.25)
        print(
            "Initial", [(p.position, p.health, p.mode, p.slots.get((0, 36))) for p in peers], flush=True
        )
        for p, name in zip(peers, ("QA", "Watcher")):
            if p.mode != 0:
                actor.send(bytes([3]) + string("/gamemode " + name + " 0"))
                p.wait(lambda: p.mode == 0)
        item, count = cases[mode]
        for i in range(count):
            for p in peers:
                p.send(bytes([16]) + struct.pack(">h", i))
                p.use((-1, 255, -1), 255, item)

            def eaten(p):
                p.wait(lambda: p.slots.get((0, 36 + i)) is None)

            list(pool.map(eaten, peers))
            both(0.4)
            for p, other in zip(peers, peers[::-1]):
                print(
                    "Eat",
                    p.entity,
                    item,
                    i,
                    p.health,
                    p.slots.get((0, 36 + i)),
                    p.potion_events,
                    other.potion_colors.get(p.entity),
                    flush=True,
                )
                if mode == "full":
                    assert p.health == (20, 20, 5.0)
                if i == 0 and mode != "full":
                    gain, sat = {
                        322: (4, 9.6),
                        375: (2, 3.2),
                        319: (3, 1.8),
                        367: (4, 0.8),
                        365: (2, 1.2),
                    }[item]
                    initial = 0 if mode in ("flesh", "chicken") else 9
                    assert p.health[1] == initial + gain and math.isclose(
                        p.health[2], sat, abs_tol=0.001
                    )
                if item in (322, 375) or p.potion_events:
                    status, duration, color = {
                        322: (10, 100, 13458603),
                        375: (19, 100, 5149489),
                        367: (17, 600, 5797459),
                        365: (17, 600, 5797459),
                    }[item]
                    assert p.potion_events == [(p.entity, status, 0, duration)]
                    assert other.potion_colors[p.entity] == color
                p.potion_events.clear()
        if count == 1:
            both(5.0)
            for p in peers:
                print("Later", p.health, p.potion_events, p.health_events, flush=True)
