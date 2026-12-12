"""Check thin collision boxes by late-spawn and moving-player packets."""

from contextlib import closing


def run(port, player):
    player.wait(lambda: player.position is not None)
    player.pump(1.8)
    if player.block((2, 4, 2))[0] == 30:
        web_fall(port, player)
        return
    if player.block((2, 4, 4))[0] == 30:
        webs(port, player)
        return
    with closing(type(player)(port, "Watcher")) as witness:
        witness.wait(lambda: witness.position is not None)
        witness.pump(0.6)
        if 34 in (witness.block((2, 4, 2))[0], witness.block((2, 6, 2))[0]):
            from reference_piston_surfaces import run as heads
            heads(player, witness)
            return
        if witness.block((2, 4, 2))[0] == 92:
            cake(player, witness)
            return
        if witness.block((2, 4, 2))[0] in (64, 71):
            faces = {}
            for (kind, _, _), (x, y, z), _ in witness.drops.values():
                i = (int(x) - 2) // 3 + ((int(z) - 2) // 3) * 4
                faces.setdefault(i, {})[kind - 263] = int(y * 32)
            print("faces", sorted(faces.items()), flush=True)
            edges = [0, 1, 2, 3, 1, 2, 3, 0, 0, 1, 2, 3, 3, 0, 1, 2]
            for i, edge in enumerate(edges):
                assert faces[i] == {
                    side: 196 if side == edge else 132 for side in range(4)
                }
            if witness.block((2, 4, 2))[0] == 64:
                pair(player, witness)
            return
        heights = {}
        for stack, pos, _ in witness.drops.values():
            x, y, z = pos
            i = (int(x) - 2) // 3 + ((int(z) - 2) // 3) * 5
            heights[i] = int(y * 32)
        print("heights", sorted(heights.items()), flush=True)
        block = witness.block((2, 4, 2))[0]
        expected = {
            53: [148, 164] * 4 + [164] * 4 + [148, 164] * 2 + [164] * 4,
            44: [148] * 6 + [164] * 14,
            107: [180] * 4 + [132] * 4 + [132, 180] * 4 + [180] * 4,
            118: [142] * 8 + [164, 142] * 4 + [142] * 4,
            96: [138] * 4 + [132] * 4 + [164, 132] * 4 + [138] * 4,
        }
        if block in expected:
            assert [heights[i] for i in range(20)] == expected[block]
        if block in (44, 53):
            return

        def step(pos, rejected):
            count = len(player.corrections)
            player.move(*pos)
            player.pump(0.25)
            witness.pump(0.15)
            print(
                "step",
                pos,
                len(player.corrections),
                player.corrections[-1],
                witness.entity_positions.get(player.entity),
                flush=True,
            )
            assert len(player.corrections) == count + int(rejected)

        if block in (85, 113):
            expected = [
                180, 132, 180, 132, 132, 180, 180, 180,
                180, 132, 132, 132, 180, 180, 180, 180, 132, 180,
                132, 132, 132, 132, 132, 132, 132,
            ]
            expected[10 if block == 85 else 11] = 180
            assert [heights[i] for i in range(25)] == expected
            step((2.5, 4., 1.5), False)
            step((2.5, 4., 2.1374), False)
            step((2.5, 4., 2.1376), True)
            step((2.5, 5., 2.5), True)
            step((2.5, 5.5, 2.5), False)
            step((2.5, 5.4376, 2.5), False)
            step((2.5, 5.4374, 2.5), True)
            return

        if block == 88:
            expected = [
                160, 158, 164, 164, 164, 150, 164, 136, 158, 132,
                132, 132, 132, 148, 148, 148, 148, 148, 164, 164,
                164, 132, 164, 158, 164,
            ]
            assert [heights[i] for i in range(25)] == expected
            assert [witness.block((2 + i % 5 * 3, 4, 2 + i // 5 * 3)) for i in range(10,18)] == [
                (78, m) for m in range(8)
            ]
            for i in [0, 1, 2, 3, 9, 7, 6, 5, 10, 12, 13, 17]:
                x, z = 2.5 + (i % 5) * 3, 2.5 + (i // 5) * 3
                y = (heights[i] - 4) / 32 if i != 9 else 4 + 1 / 64
                step((x, y, z), False)
                step((x, y - .0624, z), False)
                step((x, y - .0626, z), True)
                if i == 2:
                    for dx, dz in [(.0749, .5), (.5, .0749)]:
                        step((8 + dx, 4.8125, 2 + dz), False)
                        step((8 + dx + .0002, 4.8125, 2 + dz + .0002), True)
            return
        if block in (116, 117):
            stand = [136] * 7 + [160] * 7 + [136] * 3 + [160, 160, 136]
            assert [heights[i] for i in range(20)] == ([156] * 20 if block == 116 else stand)
            top = 4.75 if block == 116 else 4.875
            step((2.5, 4., 1.5), False)
            step((2.5, 4., 2.5), True)
            step((2.5, top, 2.5), False)
            assert witness.entity_positions[player.entity] == (80, int(top * 32), 80)
            step((2.5, top - .0624, 2.5), False)
            step((2.5, top - .0626, 2.5), True)
            if block == 117:
                step((2., 4.125, 2.5), False)
                assert witness.entity_positions[player.entity] == (64, 132, 80)
                step((2., 4.0626, 2.5), False)
                step((2., 4.0624, 2.5), True)
                step((2.1999, 4.125, 2.5), False)
                step((2.2001, 4.125, 2.5), True)
            return
        if block in (101, 102):
            assert [heights[i] for i in range(25)] == [
                132, 132, 164, 132, 164, 132, 164, 132,
                132, 164, 164, 132, 164, 132, 164, 132, 132, 164, 132, 164,
                132, 164, 132, 132, 164,
            ]
            step((2.15, 4., 1.5), False)
            step((2.15, 4., 2.1999), False)
            step((2.15, 4., 2.2001), True)
            step((2.5, 5., 2.5), False)
            return

        if not heights:
            boats = sorted(o[2] for o in witness.objects.values() if o[0] == 1)
            print("tread landings", boats, flush=True)
            assert boats == [(471, 153, 144), (472, 169, 400)]
            for pos in [
                (6.5, 4.0, 3.5),
                (9.5, 4.0, 6.5),
                (13.5, 4.0, 8.5),
                (14.5, 4.5, 8.5),
                (15.2, 4.5, 8.5),
                (15.2624, 4.5, 8.5),
            ]:
                step(pos, False)
            step((15.2626, 4.5, 8.5), True)
            for pos in [
                (15.5, 5.0, 8.5),
                (16.5, 5.0, 8.5),
                (17.2, 5.0, 8.5),
                (17.8, 4.5, 8.5),
                (18.5, 4.5, 8.5),
                (19.5, 4.0, 8.5),
            ]:
                step(pos, False)
            assert witness.entity_positions[player.entity] == (624, 128, 272)
            for pos in [
                (16.5, 5.0, 8.5),
                (12.5, 4.0, 9.5),
                (8.5, 4.0, 9.5),
                (5.5, 3.5, 9.5),
            ]:
                step(pos, False)
            step((4.5, 3.5, 9.5), True)
            step((4.2, 3.5, 9.5), False)
            assert witness.entity_positions[player.entity] == (134, 112, 304)
            return
        top = 5.5 if block == 107 else 4.1875
        step((2.5, 4.0, 1.5), False)
        if block == 118:
            step((2.5, 5.0, 2.5), False)
            assert witness.entity_positions[player.entity] == (80, 160, 80)
            step((2.5, 4.3125, 2.5), False)
            assert witness.entity_positions[player.entity] == (80, 138, 80)
            step((2.5, 4.2501, 2.5), False)
            step((2.5, 4.2499, 2.5), True)
            step((2.3626, 4.3125, 2.5), False)
            step((2.3624, 4.3125, 2.5), True)
            step((2.125, 4.3125, 2.5), True)
            step((2.125, 5.0, 2.5), False)
            return
        if block == 107:
            step((2.5, 4.0, 2.1374), False)
            step((2.5, 4.0, 2.1376), True)
        step((2.5, 4.0, 2.5), True)
        step((2.5, top, 2.5), False)
        assert witness.entity_positions[player.entity] == (80, int(top * 32), 80)
        step((2.5, top - 0.0624, 2.5), False)
        step((2.5, top - 0.0626, 2.5), True)


def pair(a, b):
    def step(x, z, rejected=False):
        count = len(a.corrections)
        a.move(x, 4.0, z)
        a.pump(0.2)
        b.pump(0.12)
        assert len(a.corrections) == count + int(rejected)
        print(
            "walk",
            x,
            z,
            len(a.corrections),
            b.entity_positions.get(a.entity),
            flush=True,
        )

    for x, z in [
        (6.5, 0.5),
        (10.5, 0.5),
        (14.5, 0.5),
        (14.5, 4.5),
        (14.5, 8.5),
        (15.5, 12.5),
    ]:
        step(x, z)
    a.select(324)
    for x in 16, 15:
        a.use((x, 3, 14), 1, 324)
        b.wait(lambda: b.block((x, 4, 14))[0] == 64)
        b.wait(lambda: b.block((x, 5, 14))[0] == 64)
        assert b.block((x, 5, 14)) == (64, 24 - x)
        assert b.block((x, 4, 14)) == (64, 1)
        print("pair", x, b.block((x, 4, 14)), b.block((x, 5, 14)), flush=True)
    step(15.5, 13.5)
    step(15.5, 14.125, True)
    for x, y in [(15, 5), (16, 4)]:
        a.use((x, y, 14), 2, 324)
        b.pump(0.25)
        assert b.block((x, 4, 14)) == (64, 5)
        print("open", x, b.block((x, 4, 14)), b.block((x, 5, 14)), flush=True)
    for x, z in [
        (16.0, 14.125),
        (16.0, 14.5),
        (15.4251, 14.5),
        (15.4249, 14.5),
        (16.0, 15.5),
    ]:
        step(x, z, x == 15.4249)


def cake(a, b):
    heights = {}
    for (kind, _, _), (x, y, _), _ in b.drops.values():
        i = int((x + 0.5) // 2) - 1
        heights.setdefault(i, {})[kind] = int(y * 32)
    for i in range(6):
        print(i, sorted(heights[i].items()), flush=True)
        assert heights[i] == {
            260: 132,
            262: 146,
            263: 132,
            264: 146,
            265: 132,
            266: 146,
            318: 132,
            331: 146,
        }

    def walk(x, y, z, rejected=False):
        count = len(a.corrections)
        a.move(x, y, z)
        a.pump(0.12)
        b.pump(0.1)
        print(
            "foot",
            x,
            y,
            z,
            len(a.corrections) - count,
            b.entity_positions[a.entity],
            flush=True,
        )
        assert len(a.corrections) == count + int(rejected)

    for i in range(6):
        base = 2.0 + i * 2
        x = base + i / 8.0 - 0.175
        walk(x - 0.0001, 4.0, 2.5)
        walk(x + 0.0001, 4.0, 2.5, True)
        walk(base + 0.8125, 4.4375, 2.5)
        assert b.entity_positions[a.entity] == (int((base + 0.8125) * 32), 142, 80)
        walk(base + 0.8125, 4.3751, 2.5)
        walk(base + 0.8125, 4.3749, 2.5, True)
        walk(base + 0.8125, 4.0, 1.5)


def webs(port, a):
    def snapshot(cut=False):
        with closing(type(a)(port, "Watcher")) as b:
            b.wait(lambda: b.position is not None)
            b.pump(0.35)
            pos = {
                item[0]: tuple(round(q * 32) for q in loc)
                for item, loc, _ in b.drops.values()
            }
            print("tick", b.time, "web drops", pos, flush=True)
            if cut:
                a.dig((2, 4, 4))
                for peer in a, b:
                    peer.expect({(2, 4, 4): (0, 0)})
            return pos

    first = snapshot()
    assert first[263][1] == first[318][1] == 132
    assert first[264][1] == first[331][1]
    assert 151 <= first[264][1] <= 157
    assert first[265][0] == 161 and first[266][2] == 129
    assert first[260][0] == 84
    assert first[265][1] == first[266][1]
    assert 6 <= first[264][1] - first[265][1] <= 7
    a.pump(3.7)
    second = snapshot(cut=True)
    for kind in (260, 264, 265, 266, 287, 331):
        assert first[kind][1] - second[kind][1] in range(4, 10)
    a.pump(1.4)
    released = snapshot()
    assert released[264][1] == 132 < released[331][1] < second[331][1]


def web_fall(port, a):
    import struct
    import time
    from reference_gameplay import string

    with closing(type(a)(port, "Watcher")) as b:
        b.wait(lambda: b.position is not None)
        for height, ax, bx in [(10.0, 1.7015, 4.7005), (13.6, 1.7005, 4.7015)]:
            a.move(ax, height, 2.5)
            b.move(bx, height, 2.5)
            if height == 10.0:
                a.pump(1.6)
                b.pump(1.6)
                for peer, name in [(a, "QA"), (b, "Watcher")]:
                    a.send(b"\x03" + string(f"/gamemode {name} 0"))
                    peer.wait(lambda: peer.mode == 0)
            else:
                a.pump(0.2)
                b.pump(0.2)
            print("above", height, a.entity_positions[b.entity], b.entity_positions[a.entity], flush=True)
            for peer, other in [(a, b), (b, a)]:
                assert peer.entity_positions[other.entity][1] == int(height * 32)
            safe, hurt, target = (a, b, 17) if height == 10.0 else (b, a, 14)
            start = safe.health[0]
            before = len(safe.health_events)
            y, speed = height, 0.0
            while y > 4.0:
                speed = (speed - 0.08) * 0.98
                if y < 5.0:
                    y = max(4.0, y + speed * 0.05)
                    speed = 0.0
                else:
                    y = max(4.0, y + speed)
                for peer, x in [(a, ax), (b, bx)]:
                    peer.grounded = y == 4.0
                    peer.send(b"\x0b" + struct.pack(">ddddB", x, y, y + 1.62, 2.5, peer.grounded))
                time.sleep(0.05)
            for peer, other in [(a, b), (b, a)]:
                peer.pump(0.3)
                print("landing", height, peer.health_events, peer.entity_positions[other.entity], flush=True)
                assert 128 <= peer.entity_positions[other.entity][1] <= 131
            assert all(value >= start for _, value in safe.health_events[before:])
            assert target in [value for _, value in hurt.health_events]
