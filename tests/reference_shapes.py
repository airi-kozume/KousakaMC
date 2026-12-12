"""Check thin collision boxes by late-spawn and moving-player packets."""

from contextlib import closing


def run(port, player):
    player.wait(lambda: player.position is not None)
    player.pump(1.8)
    with closing(type(player)(port, "Watcher")) as witness:
        witness.wait(lambda: witness.position is not None)
        witness.pump(0.6)
        heights = {}
        for stack, pos, _ in witness.drops.values():
            x, y, z = pos
            i = (int(x) - 2) // 3 + ((int(z) - 2) // 3) * 5
            heights[i] = int(y * 32)
        print("heights", sorted(heights.items()), flush=True)
        block = witness.block((2, 4, 2))[0]
        expected = {
            107: [180] * 4 + [132] * 4 + [132, 180] * 4 + [180] * 4,
            118: [142] * 8 + [164, 142] * 4 + [142] * 4,
            96: [138] * 4 + [132] * 4 + [164, 132] * 4 + [138] * 4,
        }
        assert [heights[i] for i in range(20)] == expected[block]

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
