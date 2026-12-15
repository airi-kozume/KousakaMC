"""Brew three bottles while another player watches the original stand."""

import time


def run(port, player, string, matrix=None):
    observer = type(player)(port, "Watcher")
    try:
        for p in (player, observer):
            p.wait(lambda: p.position is not None)
        player.send(bytes([3]) + string("/op Watcher"))
        player.send(bytes([3]) + string("/tp Watcher QA"))
        observer.wait(lambda: len(observer.corrections) > 1)
        x, z = player.position
        stand = (x + 1, 4, z)
        observer.move(x + 0.5, 4.0, z + 1.5)
        player.move(x + 0.5, 4.0, z + 0.5)
        player.select(379)
        player.use((x + 1, 3, z), 1, 379)
        player.expect({stand: (117, 0)})
        ingredient, *bottles = matrix or (372, 0, 0, 0)
        for i, damage in enumerate(bottles):
            player.select(373, 36 + i, 1, damage)
        player.select(ingredient, 39, 2)
        player.select(382, 40, 1)
        player.send(bytes([3]) + string("/gamemode QA 0"))
        player.wait(lambda: player.mode == 0)
        for p in (player, observer):
            p.use(stand, 1, 373 if p is player else -1)
            p.wait(lambda: p.window is not None)
            print("Window", p.window, flush=True)
        w = player.window[0]
        ow = observer.window[0]
        player.wait(lambda: player.slots.get((w, 35)) == (382, 1, 0))
        seq = 0

        def click(slot, predicted):
            nonlocal seq
            seq += 1
            player.click(w, slot, seq, predicted)
            player.wait(lambda: (w, seq) in player.acks)
            assert player.acks[w, seq], (slot, predicted)

        for i in range(3):
            click(31 + i, (373, 1, bottles[i]))
            click(i, None)
            observer.wait(lambda: observer.slots.get((ow, i)) == (373, 1, bottles[i]))
            observer.wait(lambda: observer.block(stand) == (117, (1 << (i + 1)) - 1))
        click(34, (ingredient, 2, 0))
        click(3, None)
        start = time.monotonic()
        if matrix:
            until = time.monotonic() + 25
            started = False
            while time.monotonic() < until:
                for p in (player, observer):
                    p.pump(0.12)
                started |= player.properties.get((w, 0), 0) > 0
                if started and observer.slots.get((ow, 3)) == (ingredient, 1, 0):
                    break
                if not started and time.monotonic() - start > 2:
                    break
            print(
                "MIX",
                ingredient,
                bottles,
                [observer.slots[ow, i][2] for i in range(3)],
                "brewed",
                started,
                "stand",
                stand,
                flush=True,
            )
            return
        player.wait(lambda: player.properties.get((w, 0), 0) > 0)
        print("Initial brewing countdown", player.properties[w, 0], flush=True)

        def brewed(check):
            until = time.monotonic() + 27
            while time.monotonic() < until:
                for p in (player, observer):
                    p.pump(0.12)
                if all(
                    check(p.slots.get((win, i)))
                    for p, win in ((player, w), (observer, ow))
                    for i in range(3)
                ):
                    return
            raise AssertionError("Both windows failed to reach the brewed result")

        brewed(lambda item: item == (373, 1, 16))
        observer.wait(lambda: observer.slots.get((ow, 3)) == (372, 1, 0))
        print(
            "Awkward potions",
            round(time.monotonic() - start, 2),
            [observer.slots[ow, i] for i in range(4)],
            flush=True,
        )
        click(3, (372, 1, 0))
        click(34, None)
        click(35, (382, 1, 0))
        click(3, None)
        brewed(lambda item: item is not None and item[2] not in (0, 16))
        observer.wait(lambda: observer.slots.get((ow, 3)) is None)
        print("Healing potions", [observer.slots[ow, i] for i in range(4)], flush=True)
    finally:
        observer.close()


def resume(port, player, string):
    other = type(player)(port, "Watcher")
    try:
        player.send(bytes([3]) + string("/op Watcher"))
        for p in (player, other):
            p.wait(lambda: p.position is not None and p.block((9, 4, 7)) == (117, 7))
            p.use((9, 4, 7), 1, -1)
            p.wait(lambda: p.window is not None)
            assert p.window[1:] == (5, "container.brewing", 4)
        start = time.monotonic()
        times = []
        while time.monotonic() - start < 27:
            for p in (player, other):
                p.pump(0.1)
            times.append(player.properties.get((player.window[0], 0), 0))
            if all(
                p.slots.get((p.window[0], i)) == (373, 1, 16)
                for p in (player, other)
                for i in range(3)
            ):
                break
        else:
            raise AssertionError("Original did not finish the Kousaka batch")
        for p in (player, other):
            assert p.slots[p.window[0], 3] == (372, 1, 0), "expected one wart left"
        print(
            "Imported stand completed in",
            round(time.monotonic() - start, 2),
            "seconds; maximum observed countdown",
            max(times),
            "contents",
            [other.slots[other.window[0], i] for i in range(4)],
            flush=True,
        )
    finally:
        other.close()


def bottles(port, player, string):
    import struct

    other = type(player)(port, "Watcher")
    try:
        for p in (player, other):
            p.wait(lambda: p.position is not None)
        x, z = player.position
        player.send(bytes([3]) + string("/tp Watcher QA"))
        other.wait(lambda: len(other.corrections) > 1)
        stand = (x - 1, 4, z)
        player.select(379)
        player.use((x - 1, 3, z), 1, 379)
        player.expect({stand: (117, 0)})

        def aim(pitch):
            player.send(
                bytes([13])
                + struct.pack(">ddddffB", x + 0.5, 4.0, 5.62, z + 0.5, -90.0, pitch, 1)
            )

        player.select(326)
        aim(55.0)
        player.use((-1, 255, -1), 255, 326)
        player.wait(lambda: player.block((x + 1, 4, z)) in ((8, 0), (9, 0)))
        for creative, count in ((True, 3), (True, 1), (False, 3)):
            if not creative:
                player.select(374, count=count)
                player.send(bytes([3]) + string("/gamemode QA 0"))
                player.wait(lambda: player.mode == 0)
            else:
                player.select(374, count=count)
            aim(40.0)
            player.use((-1, 255, -1), 255, 374)
            player.pump(0.6)
            player.window = None
            player.use(stand, 1, 374)
            player.wait(lambda: player.window is not None)
            w = player.window[0]
            player.wait(lambda: (w, 39) in player.slots)
            print(
                "Authoritative fill",
                creative,
                count,
                [
                    (i, player.slots.get((w, i)))
                    for i in range(4, 40)
                    if player.slots.get((w, i))
                ],
                flush=True,
            )
            player.send(bytes([0x65, w]))
        print("Water after both fills", player.block((x + 1, 4, z)), flush=True)
    finally:
        other.close()


def shift(port, player, string):
    """Reopen the inventory after every transfer group to read authoritative slots."""
    from contextlib import closing
    import struct

    with closing(type(player)(port, "Watcher")) as observer:
        for p in player, observer:
            p.wait(lambda: p.position is not None)
        player.send(bytes([3]) + string("/op Watcher"))
        player.send(bytes([3]) + string("/tp Watcher QA"))
        observer.wait(lambda: len(observer.corrections) > 1)
        x, z = player.position
        stand = (x + 1, 4, z)
        player.select(379)
        player.use((x + 1, 3, z), 1, 379)
        player.expect({stand: (117, 0)})
        items = ((374, 3, 0), (373, 1, 16), (372, 2, 0), (376, 1, 0), (1, 1, 0), (373, 1, 16384))
        for i, (item, count, damage) in enumerate(items):
            player.select(item, 37 + i, count, damage)
        player.send(bytes([3]) + string("/gamemode QA 0"))
        player.wait(lambda: player.mode == 0)

        def open_stand(p):
            p.use(stand, 1, 379 if p is player else -1)
            p.wait(lambda: p.window is not None)
            w = p.window[0]
            p.wait(lambda: (w, 39) in p.slots)
            return w

        w = open_stand(player)
        ow = open_stand(observer)

        def shift_click(w, slot, seq, stack):
            player.send(bytes([102]) + struct.pack(">BhBhBhbh", w, slot, 0, seq, 1, *stack))
            player.wait(lambda: (w, seq) in player.acks)
            assert player.acks[w, seq]

        for source, target in [(32, 4), (4, 32)]:
            for i, stack in enumerate(items):
                assert player.slots[w, source + i] == stack, (w, i, player.slots[w, source + i])
                shift_click(w, source + i, i + 1, stack)
            player.send(bytes([101, w]))
            player.window = None
            w = open_stand(player)
            observer.pump(0.35)
            assert all(observer.slots[ow, i] is None for i in range(4))
            assert observer.block(stand) == (117, 0)
            assert all(player.slots[w, source + i] is None for i in range(len(items)))
            print("Shifted", items, source, target, flush=True)
            assert tuple(player.slots[w, target + i] for i in range(len(items))) == items
        for seq, (slot, expected) in enumerate(
            ((33, items[1]), (0, None), (34, items[2]), (3, None)), 1
        ):
            player.click(w, slot, seq, expected)
        observer.wait(lambda: observer.slots[ow, 3] == items[2])
        for seq, (slot, stack) in enumerate(((0, items[1]), (3, items[2])), 5):
            shift_click(w, slot, seq, stack)
        player.send(bytes([101, w]))
        player.window = None
        w = open_stand(player)
        observer.pump(0.35)
        assert player.slots[w, 39] == items[1] and player.slots[w, 38] == items[2]
        assert all(observer.slots[ow, i] is None for i in range(4))
        assert observer.block(stand) == (117, 0)
        print("Shifted out of stand", player.slots[w, 39], player.slots[w, 38], flush=True)
