"""Brew three bottles while another player watches the original stand."""

import time


def run(port, player, string):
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
        for slot, (item, count) in enumerate(
            [(373, 1), (373, 1), (373, 1), (372, 2), (382, 1)], 36
        ):
            player.select(item, slot, count)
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
            click(31 + i, (373, 1, 0))
            click(i, None)
            observer.wait(lambda: observer.slots.get((ow, i)) == (373, 1, 0))
            observer.wait(lambda: observer.block(stand) == (117, (1 << (i + 1)) - 1))
        click(34, (372, 2, 0))
        click(3, None)
        start = time.monotonic()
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
