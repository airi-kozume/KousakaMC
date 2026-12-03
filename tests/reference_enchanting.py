"""Use a protocol-29 enchanting table with a second, independent player."""

import gzip
import struct
import time


def trial(port, actor, string, item, shelves, choice, samples=1, blocked=False):
    other = type(actor)(port, "Watcher")
    try:
        for p in (actor, other):
            p.wait(lambda: p.position is not None)
        actor.send(bytes([3]) + string("/op Watcher"))
        actor.send(bytes([3]) + string("/tp Watcher QA"))
        other.wait(lambda: len(other.corrections) > 1)
        x, z = actor.position
        table = (x, 4, z + 1)
        actor.move(x + 0.5, 4, z - 0.5)
        other.move(x + 1.5, 4, z + 0.5)
        actor.select(116)
        actor.use((x, 3, z + 1), 1, 116)
        actor.expect({table: (116, 0)})
        rim = [
            (dx, dz)
            for dx in range(-2, 3)
            for dz in range(-2, 3)
            if max(abs(dx), abs(dz)) == 2 and (dx, dz) != (0, -2)
        ]
        actor.select(47)
        for i in range(shelves):
            dx, dz = rim[i % len(rim)]
            py = 4 + i // len(rim)
            actor.use((x + dx, py - 1, z + 1 + dz), 1, 47)
            actor.expect({(x + dx, py, z + 1 + dz): (47, 0)})
        if blocked:
            other.move(x + 0.5, 4.0, z - 2.5)
            actor.move(x + 0.5, 6.0, z - 0.5)
            actor.select(1)
            for dx in range(-1, 2):
                for dz in range(-1, 2):
                    if dx or dz:
                        actor.use((x + dx, 3, z + 1 + dz), 1, 1)
                        actor.expect({(x + dx, 4, z + 1 + dz): (1, 0)})
        actor.select(item)
        actor.send(bytes([3]) + string("/gamemode QA 0"))
        actor.wait(lambda: actor.mode == 0)
        actor.wait(lambda: actor.experience and actor.experience[-1][1] == 60)
        for p in (actor, other):
            p.use(table, 1, item if p is actor else -1)
            p.wait(lambda: p.window is not None)
            print("Enchanting window", p.window, flush=True)
        w = actor.window[0]
        v = other.window[0]
        actor.wait(
            lambda: any(
                k[0] == w and value == (item, 1, 0) for k, value in actor.slots.items()
            )
        )
        slot = next(
            k[1]
            for k, value in actor.slots.items()
            if k[0] == w and value == (item, 1, 0)
        )
        actor.click(w, slot, 1, (item, 1, 0))
        actor.click(w, 0, 2, None)
        seq = 2
        for sample in range(samples):
            until = time.monotonic() + 1.2
            while time.monotonic() < until and not all(
                actor.properties.get((w, i), 0) > 0 for i in range(3)
            ):
                actor.packet()
            offers = [actor.properties.get((w, i), 0) for i in range(3)]
            if sample == 0:
                other.pump(0.2)
            print(
                "Offers",
                item,
                shelves,
                offers,
                "private observer",
                other.slots.get((v, 0)),
                [other.properties.get((v, i)) for i in range(3)],
                "XP",
                actor.experience,
                flush=True,
            )
            if not all(offers):
                return
            if sample + 1 < samples:
                seq += 1
                actor.click(w, 0, seq, (item, 1, 0))
                actor.wait(
                    lambda: all(actor.properties.get((w, i), 0) == 0 for i in range(3))
                )
                seq += 1
                actor.click(w, 0, seq, None)
        actor.send(bytes([108, w, choice]))
        actor.wait(lambda: actor.slot_tags.get((w, 0)) is not None)
        actor.pump(0.2)
        tag = gzip.decompress(actor.slot_tags[w, 0])
        print(
            "Enchanted",
            actor.slots[w, 0],
            tag.hex(),
            "XP",
            actor.experience,
            flush=True,
        )
        actor.click(w, 0, seq + 1, (item, 1, 0))
        actor.click(w, slot, seq + 2, None)
        actor.send(bytes([101, w]))
    finally:
        other.close()
