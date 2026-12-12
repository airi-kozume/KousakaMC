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


def freight(port, a, cage, rail, sticky):
    assert rail in (27, 28, 66)
    with closing(type(a)(port, "Watcher")) as b, ThreadPoolExecutor(2) as pool:
        for p in a, b:
            p.wait(lambda: p.position is not None)

        def pump(t):
            list(pool.map(lambda p: p.pump(t), (a, b)))

        x, y, z = cage
        a.move(x + 0.5, y, z - 2.5)
        b.move(x + 1.5, y, z + 2.5)
        a.send(bytes([12]) + struct.pack(">ffB", 90.0, 0.0, 1))

        def place(dx, dz, id):
            a.select(id)
            a.use((x + dx, y - 1, z + dz), 1, id)
            b.wait(
                lambda: b.block((x + dx, y, z + dz))
                and b.block((x + dx, y, z + dz))[0] == id
            )

        place(0, 0, 29 if sticky else 33)
        place(1, 0, rail)
        place(0, 1, 69)
        a.select(342)
        a.use((x + 1, y, z), 1, 342)
        for p in a, b:
            p.wait(lambda: any(obj[0] == 11 for obj in p.objects.values()))
        cart = next(i for i, obj in a.objects.items() if obj[0] == 11)
        b.trace_entity = cart
        for p in a, b:
            if p == a:
                p.select(35, slot=37, count=45, damage=11)
            p.send(bytes([7]) + struct.pack(">iiB", p.entity, cart, 0))
            p.wait(lambda: p.window is not None)
        w, v = a.window[0], b.window[0]
        a.wait(lambda: a.slots.get((w, 55)) == (35, 45, 11))
        a.click(w, 55, 1, (35, 45, 11))
        a.click(w, 26, 2, None)
        b.wait(lambda: b.slots.get((v, 26)) == (35, 45, 11))
        a.send(bytes([101, w]))

        def report():
            print(
                "loaded",
                b.entity_positions[cart],
                b.slots.get((v, 26)),
                v in b.closed_windows,
                [b.block((x + i, y, z)) for i in range(3)],
                b.movement_samples,
                flush=True,
            )

        report()
        a.select(280)
        for i in range(2):
            a.use((x, y, z + 1), 1, 280)
            pump(2.25 if rail == 28 else 0.8)
            report()
            returned = sticky and i == 1
            expected = (
                (x + 2) * 32 + 16,
                y * 32 + (11 if returned else 16),
                z * 32 + 16,
            )
            assert v not in b.closed_windows and b.slots[v, 26] == (35, 45, 11)
            for peer in a, b:
                assert all(
                    abs(one - two) < 4
                    for one, two in zip(peer.entity_positions[cart], expected)
                )
            with closing(type(a)(port, "Chief" if i == 0 else "Foreman")) as c:
                c.wait(lambda: c.position is not None)
                a.send(
                    b"\x03"
                    + string("/tp " + ("Chief" if i == 0 else "Foreman") + " QA")
                )
                c.wait(lambda: cart in c.objects)
                print("late", c.objects[cart][2], flush=True)
                c.wait(lambda: c.block((x + 2, y, z)) is not None)
                base, near, far = [c.block((x + j, y, z)) for j in range(3)]
                print("fresh track", base, near, far, flush=True)
                assert c.objects[cart][2] == expected
                assert base == (29 if sticky else 33, 13 if i == 0 else 5)
                if returned:
                    # Both detector states occurred after the rail left the cart.
                    assert near[0] == rail and near[1] in (
                        (0, 8) if rail == 28 else (0,)
                    )
                    assert far == (0, 0)
                else:
                    assert near == ((34, 13 if sticky else 5) if i == 0 else (0, 0))
                    assert far == (rail, 8 if rail == 28 else 0)
                c.send(bytes([7]) + struct.pack(">iiB", c.entity, cart, 0))
                c.wait(
                    lambda: c.window is not None
                    and c.slots.get((c.window[0], 26)) == (35, 45, 11)
                )
        b.click(v, 26, 1, (35, 45, 11))
        b.click(v, 26, 2, None)
        b.wait(lambda: b.slots.get((v, 26)) == (35, 45, 11))
