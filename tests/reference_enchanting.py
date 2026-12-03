"""Use a protocol-29 enchanting table with a second, independent player."""

import gzip
import struct
import time


def trial(port, actor, string, item, shelves, choice, options):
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
        if options.enchant_blocked:
            other.move(x + 0.5, 4.0, z - 2.5)
            actor.move(x + 0.5, 6.0, z - 0.5)
            actor.select(1)
            for dx in range(-1, 2):
                for dz in range(-1, 2):
                    if dx or dz:
                        actor.use((x + dx, 3, z + 1 + dz), 1, 1)
                        actor.expect({(x + dx, 4, z + 1 + dz): (1, 0)})
        if options.enchant_slot_check:
            item = 1
        for i in range(options.enchant_rounds):
            actor.select(item, 36 + i, count=12 if options.enchant_slot_check else 1)
        if not options.enchant_creative:
            actor.send(bytes([3]) + string("/gamemode QA 0"))
            actor.wait(lambda: actor.mode == 0)
        actor.wait(
            lambda: actor.experience
            and actor.experience[-1][1] == options.enchant_level
        )
        for p in (actor, other):
            p.use(table, 1, item if p is actor else -1)
            p.wait(lambda: p.window is not None)
            print("Enchanting window", p.window, flush=True)
        w = actor.window[0]
        v = other.window[0]
        seq = 0

        def click(slot, predicted):
            nonlocal seq
            seq += 1
            actor.click(w, slot, seq, predicted)

        if options.enchant_shift:
            actor.wait(lambda: actor.slots.get((w, 28)) == (item, 1, 0))
            actor.send(bytes([102]) + struct.pack(">BhBhBhbhh", w, 28, 0, 1, 1, item, 1, 0, -1))
            actor.wait(lambda: (w, 1) in actor.acks)
            if not actor.acks[w, 1]:
                actor.send(bytes([106]) + struct.pack(">BhB", w, 1, 1))
            actor.pump(.4)
            print("Shift click", actor.acks[w, 1], "input", actor.slots.get((w, 0)), "source", actor.slots.get((w, 28)), "offers", actor.properties, flush=True)
            return
        if options.enchant_slot_check:
            actor.wait(lambda: actor.slots.get((w, 28)) == (1, 12, 0))
            click(28, (1, 12, 0))
            click(0, None)
            actor.send(bytes([101, w]))
            other.wait(lambda: any(value[0][0] == 1 for value in other.drops.values()))
            other.wait(lambda: len(other.drops) >= 2)
            print("Input stack and cursor dropped on close", other.drops, flush=True)
            return
        for batch in range(options.enchant_rounds):
            slot = 28 + batch
            actor.wait(lambda: actor.slots.get((w, slot)) == (item, 1, 0))
            click(slot, (item, 1, 0))
            click(0, None)
            for sample in range(options.enchant_samples):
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
                    actor.experience[-1],
                    flush=True,
                )
                if not all(offers):
                    return
                if sample + 1 < options.enchant_samples:
                    click(0, (item, 1, 0))
                    actor.wait(
                        lambda: all(
                            actor.properties.get((w, i), 0) == 0 for i in range(3)
                        )
                    )
                    click(0, None)
            if options.enchant_close:
                actor.send(bytes([101, w]))
                other.wait(
                    lambda: any(
                        value[0] == (item, 1, 0) for value in other.drops.values()
                    )
                )
                print("Closing returned a dropped item", other.drops, flush=True)
                return
            before = actor.experience[-1]
            actor.send(bytes([108, w, choice]))
            actor.pump(0.4)
            if not actor.slot_tags.get((w, 0)):
                print(
                    "Unchanged",
                    actor.slots.get((w, 0)),
                    "XP",
                    before,
                    actor.experience[-1],
                    flush=True,
                )
                return
            tag = gzip.decompress(actor.slot_tags[w, 0])
            print(
                "Enchanted",
                actor.slots[w, 0],
                "cost",
                offers[choice],
                "tag",
                tag.hex(),
                "XP",
                before,
                actor.experience[-1],
                flush=True,
            )
            click(0, (item, 1, 0))
            click(slot, None)
            actor.wait(
                lambda: all(actor.properties.get((w, i), 0) == 0 for i in range(3))
            )
        actor.send(bytes([101, w]))
    finally:
        other.close()

def recipes(port, actor, examples=None):
    other = type(actor)(port, "Watcher")
    try:
        for peer in (actor, other):
            peer.wait(lambda: peer.position is not None)
        x, z = actor.position
        table = (x, 4, z + 1)
        actor.select(58)
        actor.use((x, 3, z + 1), 1, 58)
        for peer in (actor, other):
            peer.expect({table: (58, 0)})
        for output, ingredients in examples or [
            ((339, 3, 0), [(338, [4, 5, 6])]),
            ((340, 1, 0), [(339, [2, 5, 8])]),
            ((47, 1, 0), [(5, [1, 2, 3, 7, 8, 9]), (340, [4, 5, 6])]),
            ((116, 1, 0), [(340, [2]), (264, [4, 6]), (49, [5, 7, 8, 9])]),
        ]:
            for j, (item, cells) in enumerate(ingredients):
                actor.select(item, 36 + j, count=len(cells))
            actor.window = None
            actor.use(table, 1, ingredients[0][0])
            actor.wait(lambda: actor.window is not None)
            w, seq = actor.window[0], 0
            for j, (item, cells) in enumerate(ingredients):
                slot, expected = 37 + j, (item, len(cells), 0)
                actor.wait(lambda: actor.slots.get((w, slot)) == expected)
                seq += 1
                actor.click(w, slot, seq, expected)
                for cell in cells:
                    seq += 1
                    actor.click(w, cell, seq, None, True)
            actor.click(w, 0, seq + 1, output)
            actor.click(w, 37, seq + 2, None)
            actor.send(bytes([101, w]))
            print("Original crafting bench returned", output, "from", ingredients, flush=True)
    finally:
        other.close()

def inspect_chest(port, actor, string):
    other = type(actor)(port, "Watcher")
    try:
        actor.send(bytes([3]) + string("/op Watcher"))
        for peer in (actor, other):
            peer.wait(lambda: peer.position is not None)
            peer.wait(lambda: peer.block((9, 4, 7)) == (116, 0))
            peer.use((11, 4, 8), 1, -1)
            peer.wait(lambda: peer.window is not None)
            w = peer.window[0]
            peer.wait(lambda: peer.slot_tags.get((w, 0)))
            print("Original read Kousaka chest sword", peer.slots[w, 0],
                  gzip.decompress(peer.slot_tags[w, 0]).hex(), flush=True)
    finally:
        other.close()


def mining(port, actor, string):
    other = type(actor)(port, "Watcher")
    try:
        for peer in (actor, other):
            peer.wait(lambda: peer.position is not None)
        x, z = actor.position
        blocks = [(116, 278, 1.2), (47, 279, .5), (49, 278, 10.0), (116, 280, 26.2)]
        for index, (block, _, _) in enumerate(blocks):
            pos = (x + index % 2, 4, z + 1 + index // 2)
            actor.select(block)
            actor.use((pos[0], 3, pos[2]), 1, block)
            other.expect({pos: (block, 0)})
        for i, item in enumerate([278,279,280]):
            actor.select(item, 36 + i)
        actor.send(bytes([3]) + string("/gamemode QA 0"))
        actor.wait(lambda: actor.mode == 0)
        for index, (block, tool, seconds) in enumerate(blocks):
            pos = (x + index % 2, 4, z + 1 + index // 2)
            actor.send(bytes([16]) + struct.pack(">h",[278,279,280].index(tool)))
            old = set(other.drops)
            actor.dig(pos)
            time.sleep(seconds)
            actor.send(bytes([14]) + struct.pack(">BiBiB", 2, *pos, 1))
            other.expect({pos: (0, 0)})
            other.pump(.35)
            print("Mined", block, "with", tool, "after", seconds,
                  "observer saw drops", [v[0] for i,v in other.drops.items() if i not in old], flush=True)
    finally:
        other.close()
