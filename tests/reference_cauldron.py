"""Compare cauldron water levels, equipment and inventories in both modes."""

from contextlib import closing
import time


def trial(port, a, string):
    with closing(type(a)(port, "Watcher")) as b:
        for peer in a, b:
            peer.wait(lambda: peer.position is not None)
        a.send(b"\x03" + string("/tp Watcher QA"))
        b.wait(lambda: len(b.corrections) > 1)
        x, z = a.position
        at = x + 2, 4, z

        levels = iter([0, 3, 3, 2, 2, 3, 3, 3, 2, 1, 0, 0])

        def use(slot, item, target=at):
            a.send(bytes([16, 0, slot]))
            a.use(target, 1, item)
            a.pump(0.35)
            b.pump(0.15)
            print(
                "Use",
                item,
                a.block(at),
                b.block(at),
                [a.slots.get((0, n)) for n in range(36, 45)],
                b.equipment.get((a.entity, 0)),
                flush=True,
            )
            assert a.block(at) == b.block(at) == (118, next(levels))

        a.select(380)
        use(0, 380, (x + 2, 3, z))
        a.select(326, slot=37)
        a.select(374, slot=38, count=4)
        a.select(325, slot=39)
        a.select(373, slot=40)
        a.select(326, slot=41)
        use(1, 326)
        use(3, 325)
        use(2, 374)
        use(4, 373)
        a.close()
        time.sleep(1)
        with closing(type(a)(port, "QA")) as a:
            a.wait(lambda: (0, 44) in a.slots and a.block(at) is not None)
            assert a.slots[0, 37] == (326, 1, 0) and a.slots[0, 38] == (374, 3, 0)
            assert a.slots[0, 42] == (373, 1, 0)
            print(
                "Creative",
                a.block(at),
                [a.slots.get((0, n)) for n in range(36, 45)],
                flush=True,
            )
            a.send(b"\x03" + string("/gamemode QA 0"))
            a.wait(lambda: a.mode == 0)
            use(1, 326)
            use(5, 326)
            use(1, 325)
            for _ in range(3):
                use(2, 374)
            use(4, 373)
        a.close()
        time.sleep(1)
        with closing(type(a)(port, "QA")) as late:
            late.wait(lambda: (0, 44) in late.slots and late.block(at) is not None)
            assert late.block(at) == (118, 0)
            assert late.slots[0, 37] == (325, 1, 0) and late.slots[0, 41] == (326, 1, 0)
            assert late.slots[0, 38] is None
            print("Backpack", late.slots.get((0, 9)), flush=True)
            assert all(late.slots[0, i] == (373, 1, 0) for i in [42, 43, 44, 9])
            print(
                "Relog",
                late.block(at),
                [late.slots.get((0, n)) for n in range(36, 45)],
                flush=True,
            )
