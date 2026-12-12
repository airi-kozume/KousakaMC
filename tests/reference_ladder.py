"""Independent Survival ladder contact and adjacent free-fall course."""

from contextlib import closing
import struct
import time


def run(port, a, string):
    a.wait(lambda: a.position is not None)
    a.send(b"\x03" + string("/gamemode QA 0"))
    a.wait(lambda: a.mode == 0)
    a.pump(1.7)
    with closing(type(a)(port, "Watcher")) as b:
        b.wait(lambda: b.position is not None)
        a.send(b"\x03" + string("/gamemode Watcher 0"))
        b.wait(lambda: b.mode == 0)
        b.pump(0.4)
        heights = {}
        for _, (x, y, z), _ in b.drops.values():
            i = (int(x) - 2) // 3 + 4 * ((int(z) - 6) // 3)
            heights[i] = int(y * 32)
        print("ladder", sorted(heights.items()), flush=True)
        assert [heights[i] for i in range(16)] == [164, 132, 132, 132] * 4
        for z in [2.5, 3.5, 3.6374, 3.6376, 3.5]:
            count = len(a.corrections)
            a.move(2.5, 4.0, z)
            a.pump(0.17)
            b.pump(0.1)
            assert len(a.corrections) == count + int(z == 3.6376)
            print(
                "edge",
                z,
                len(a.corrections),
                b.entity_positions.get(a.entity),
                flush=True,
            )
        b.move(5.5, 4.0, 3.5)

        def step(player, x, y, ground=False):
            player.grounded = ground
            player.send(b"\x0b" + struct.pack(">ddddB", x, y, y + 1.62, 3.5, ground))

        def status():
            a.pump(0.23)
            b.pump(0.23)
            print(
                "walk",
                a.health,
                b.health,
                len(a.corrections),
                len(b.corrections),
                a.entity_positions.get(b.entity),
                b.entity_positions.get(a.entity),
                flush=True,
            )

        status()
        for i in range(1, 31):
            step(a, 2.5, 4.0 + i * 0.2)
            step(b, 5.5, 4.0 + i * 0.2)
            time.sleep(0.05)
        status()
        assert b.entity_positions[a.entity] == (80, 320, 112)
        assert a.entity_positions[b.entity] == (176, 320, 112)
        step(b, 6.5, 10.0)
        y, v = 10.0, 0.0
        for i in range(1, 41):
            step(a, 2.5, 10.0 - i * 0.15, i == 40)
            if y > 4.0:
                v = (v - 0.08) * 0.98
                y = max(4.0, y + v)
                step(b, 6.5, y, y == 4.0)
            time.sleep(0.05)
        status()
        assert b.entity_positions[a.entity] == (80, 128, 112)
        assert a.entity_positions[b.entity] == (208, 128, 112)
        assert a.health[0] == 20
        assert 17 in [health for _, health in b.health_events]
        assert a.block((8, 4, 3)) == (106, 1)
        a.move(8.5, 4.0, 3.5)
        for i in range(1, 31):
            step(a, 8.5, 4.0 + i * 0.2)
            time.sleep(0.05)
        status()
        assert b.entity_positions[a.entity] == (272, 320, 112)
        for i in range(1, 41):
            step(a, 8.5, 10.0 - i * 0.15, i == 40)
            time.sleep(0.05)
        status()
        assert b.entity_positions[a.entity] == (272, 128, 112)
        assert all(health == 20 for _, health in a.health_events)
