"""Check thin collision boxes by late-spawn and moving-player packets."""

from contextlib import closing


def run(port, player):
    player.wait(lambda: player.position is not None)
    player.pump(1.8)
    with closing(type(player)(port, "Watcher")) as witness:
        witness.wait(lambda: witness.position is not None)
        witness.pump(0.6)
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
