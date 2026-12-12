"""Observe motion of mounted and parked vehicles near a stationary actuator."""

from contextlib import closing
from concurrent.futures import ThreadPoolExecutor
import struct
from reference_gameplay import string


def survey(port, a):
    with closing(type(a)(port, "Watcher")) as b, ThreadPoolExecutor(2) as pool:
        for player in (a, b):
            player.wait(lambda: len(player.objects) >= 4)

        def both(seconds):
            list(pool.map(lambda p: p.pump(seconds), (a, b)))

        def click():
            b.send(bytes([7]) + struct.pack(">iiB", b.entity, vehicle, 0))

        a.select(280)
        both(0.3)
        print("start", a.objects, flush=True)
        expected = {}
        for z in (2, 6, 10, 14):
            vehicle = next(
                i
                for i, (_, _, coords, _) in a.objects.items()
                if coords[2] == 32 * z + 16
            )
            a.move(12.5, 4, z + 1.5)
            a.trace_entity = vehicle
            a.movement_samples.clear()
            b.move(15.5, 4, z - 2.5)
            both(0.15)
            if z < 8:
                click()
                b.wait(lambda: (b.entity, vehicle) in b.mounts)
                b.vehicle_input = True
                both(0.2)
            lever = (14, 4, z + int(z < 8))
            print("before", z, a.entity_positions[vehicle], a.block(lever), flush=True)
            x = {2: 532, 6: 540}.get(z, 496)
            y = 137 if z % 8 == 6 else 139
            expected[vehicle] = (x, y, 32 * z + 16)
            original = [p.entity_positions[vehicle][1] for p in (a, b)]
            for n in range(2):
                count = len(a.block_actions)
                a.use(lever, 1, 280)
                a.wait(lambda: len(a.block_actions) > count)
                both(1.0)
                print(
                    "push",
                    z,
                    n,
                    a.entity_positions[vehicle],
                    b.entity_positions[vehicle],
                    a.entity_positions[b.entity],
                    a.movement_samples,
                    flush=True,
                )
                for peer, start in zip((a, b), original):
                    px, py, pz = peer.entity_positions[vehicle]
                    assert px == x and pz == z * 32 + 16
                    # Early viewers can keep an offset after the initial
                    # landing. Compare their relative vertical change.
                    lifted = 32 if n == 0 and z >= 8 else 0
                    assert abs(py - start - lifted) < 4
                if z < 8:
                    assert a.entity_positions[b.entity][0] == x + (12 if z == 6 else 0)
            if z < 8:
                click()
                b.wait(lambda: (b.entity, -1) in b.mounts)
                b.vehicle_input = False
                b.move(11.5, 4, z + 0.5)
                both(0.2)
        with closing(type(a)(port, "Chief")) as c:
            c.wait(lambda: c.position is not None)
            a.send(b"\x03" + string("/tp Chief QA"))
            c.wait(lambda: len(c.objects) >= 4)
            print("late", c.objects, flush=True)
            assert {i: o[2] for i, o in c.objects.items()} == expected
