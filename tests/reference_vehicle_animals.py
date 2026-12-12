"""Mob contact with boats and rail vehicles on a clean protocol-29 server."""

from collections import Counter
from concurrent.futures import ThreadPoolExecutor
from contextlib import closing


def traffic(port, driver, boat):
    with closing(type(driver)(port, "Watcher")) as witness, ThreadPoolExecutor(
        2
    ) as pool:
        list(pool.map(lambda p: p.pump(1.6), (driver, witness)))
        with closing(type(driver)(port, "Chief")) as late:
            late.pump(0.6)
            positions = sorted(
                (z // 64, x) for _, _, (x, _, z), _ in late.objects.values()
            )
            print("Livestock", positions, flush=True)
            for peer in driver, witness, late:
                assert (
                    peer.objects.keys() - peer.destroyed.keys() == late.objects.keys()
                )
                assert Counter(m[0] for m in peer.mobs.values()) == {
                    90: 4,
                    91: 1,
                    92: 1,
                }
                assert all(not (m[2][0][0] & 4) for m in peer.mobs.values())
                assert not peer.mounts
                if boat:
                    assert Counter(v[0] for v in peer.drops.values()) == {
                        (5, 1, 0): 9,
                        (280, 1, 0): 6,
                    }
            if boat:
                assert [i for i, _ in positions] == [0, 1, 2, 3, 7]
                assert positions[-1][1] >= 244
            else:
                assert len(positions) == 8
                for row, x in positions:
                    if row == 1:
                        assert x == 224
                    elif row == 7:
                        assert x >= 360
                    else:
                        assert x < 224


def seats(port, driver, rejoin):
    import struct

    def click(target, attack=False):
        driver.send(
            bytes([7]) + struct.pack(">iiB", driver.entity, target, int(attack))
        )

    with closing(type(driver)(port, "Watcher")) as witness, ThreadPoolExecutor(
        2
    ) as pool:

        def observe(p):
            expected = 7 if rejoin else 8
            p.wait(lambda: len(p.objects) == expected and len(p.mobs) == expected)
            p.pump(0.4)

        list(pool.map(observe, (driver, witness)))
        if not rejoin:
            list(pool.map(lambda p: p.pump(1.8), (driver, witness)))
        with closing(type(driver)(port, "Chief")) as late:
            observe(late)
            print(
                "Seats",
                [
                    (i, kind, pos, fields[0][0])
                    for i, (kind, pos, fields) in late.mobs.items()
                ],
                flush=True,
            )
            if rejoin:
                for p in (driver, witness, late):
                    assert not p.mounts
                    assert all(
                        not m[2][0][0] & 4
                        for m in p.mobs.values()
                        if m[0] in (91, 92, 93)
                    )
                return
            carts = {v[2][2] // 64: i for i, v in late.objects.items()}
            riders = {pos[2] // 64: i for i, (_, pos, _) in late.mob_spawns.items()}
            for row in (0, 1, 2, 4, 5, 6, 7):
                rider = riders[row]
                for p in (driver, witness, late):
                    assert p.mobs[rider][2][0][0] & 4
                    assert not p.mounts
                if row != 4:
                    assert late.mob_spawns[rider][1] == (229, 134, 16 + 64 * row)
            assert late.mob_spawns[riders[4]][1][0] >= 512
            assert late.objects[carts[4]][2][0] >= 512
            assert sum(not (v[2][0][0] & 4) for v in late.mobs.values()) == 1
            click(carts[0])
            driver.wait(lambda: (driver.entity, carts[0]) in driver.mounts)
            for p in witness, late:
                p.wait(lambda: not p.mobs[riders[0]][2][0][0] & 4)
            click(carts[0])
            driver.wait(lambda: (driver.entity, -1) in driver.mounts)
            driver.move(5.5, 4.0, 2.5)
            driver.select(276)
            click(riders[1], True)
            witness.wait(lambda: witness.status.get(riders[1]) == 2)
            witness.pump(0.7)
            assert witness.mobs[riders[1]][2][0][0] & 4
            click(riders[1], True)
            witness.wait(lambda: riders[1] in witness.destroyed)
            click(carts[1])
            driver.wait(lambda: (driver.entity, carts[1]) in driver.mounts)
            for _ in range(6):
                click(carts[2], True)
            for p in witness, late:
                p.wait(
                    lambda: carts[2] in p.destroyed
                    and not p.mobs[riders[2]][2][0][0] & 4
                )
            print(
                "Takeover, passenger death, remount and release",
                driver.mounts,
                flush=True,
            )
