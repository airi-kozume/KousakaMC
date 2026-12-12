"""Two-player water lily placement and harvesting on a flat course."""

import struct

from reference_gameplay import string


def run(port, player):
    player.wait(lambda: player.position is not None)
    x, z = player.position
    source = (x + 1, 4, z)
    pad = (x + 1, 5, z)
    air = (-1, 255, -1)

    def aim(pitch):
        pose = (x + 0.5, 4.0, 5.62, z + 0.5, -90.0, pitch, 1)
        player.send(bytes([13]) + struct.pack(">ddddffB", *pose))

    def phase(label, expected_pad=0, drops=0):
        for p in player, watcher:
            p.pump(0.25)
            print(
                label,
                p.block(source),
                p.block(pad),
                p.slots.get((0, 36)),
                p.drops,
                flush=True,
            )
            assert p.block(pad) == (expected_pad, 0)
            assert p.block((x + 2, 5, z)) == (0, 0)
            if label == "dirt":
                assert p.block(source) == (0, 0)
            elif label == "replace":
                assert p.block(source) == (1, 0)
            else:
                assert p.block(source) in ((8, 0), (9, 0))
            assert [v[0] for v in p.drops.values()] == [(111, 1, 0)] * drops

    watcher = type(player)(port, "Watcher")
    try:
        watcher.wait(lambda: watcher.position is not None)
        player.send(bytes([3]) + string("/tp Watcher QA"))
        watcher.wait(lambda: len(watcher.corrections) >= 2)
        watcher.move(x - 0.5, 4.0, z + 2.5)
        player.select(111)
        aim(55.0)
        player.use((x + 1, 3, z), 1, 111)
        player.use(air, 255, 111)
        phase("dirt")
        player.select(326)
        player.use(air, 255, 326)
        phase("bucket")
        sx, _, sz = player.spawn
        if max(abs(x + 1 - sx), abs(z - sz)) <= 16:
            watcher.move(x + 0.5, 4.0, z + 0.5)
            watcher.select(111)
            watcher.wait(lambda: watcher.slots.get((0, 36)) == (111, 1, 0))
            watcher.use(source, 1, 111)
            watcher.pump(0.25)
            assert watcher.block(pad) == (0, 0)
            for op in (False, True):
                if op:
                    player.send(bytes([3]) + string("/op Watcher"))
                    player.pump(0.25)
                watcher.send(
                    bytes([13])
                    + struct.pack(
                        ">ddddffB", x + 0.5, 4.0, 5.62, z + 0.5, -90.0, 32.0, 1
                    )
                )
                watcher.use(air, 255, 111)
                watcher.pump(0.4)
                player.pump(0.25)
                print(
                    "protected", op, watcher.block(pad), player.block(pad), flush=True
                )
                assert watcher.block(pad) == player.block(pad) == (111 if op else 0, 0)
            player.dig(pad)
            watcher.wait(lambda: watcher.block(pad) == (0, 0))
            watcher.move(x - 0.5, 4.0, z + 2.5)
            player.send(bytes([3]) + string("/deop Watcher"))
        player.select(111)
        watcher.wait(lambda: watcher.block((x + 2, 4, z)) in ((8, 1), (9, 1)))
        aim(18.0)
        player.use(air, 255, 111)
        phase("flowing")
        player.select(79)
        player.use((x + 1, 3, z - 1), 1, 79)
        player.select(111)
        player.use((x + 1, 4, z - 1), 1, 111)
        watcher.wait(lambda: watcher.block((x + 1, 4, z - 1)) == (79, 0))
        watcher.pump(0.25)
        assert watcher.block((x + 1, 5, z - 1)) == (0, 0)
        watcher.wait(lambda: watcher.block(source) == (9, 0))
        player.use(source, 1, 111)
        phase("block", 111)
        player.dig(pad)
        aim(18.0)
        player.use(air, 255, 111)
        phase("flowing")
        aim(32.0)
        player.use(air, 255, 111)
        phase("creative", 111)
        player.use(air, 255, 111)
        player.select(325)
        player.use(air, 255, 325)
        phase("scoop", 111)
        player.select(1)
        player.use((x + 1, 3, z), 1, 1)
        phase("replace", drops=1)
        player.dig(source)
        player.select(326)
        aim(55.0)
        player.use(air, 255, 326)
        player.select(111, count=3)
        player.send(bytes([3]) + string("/gamemode QA 0"))
        player.wait(lambda: player.mode == 0)
        aim(32.0)
        player.use(air, 255, 111)
        phase("survival", 111, 1)
        assert player.slots[(0, 36)] == (111, 2, 0)
        player.dig(pad)
        phase("dig", drops=2)
        # A synthetic block click can target water which a normal item ray misses.
        player.send(bytes([3]) + string("/gamemode QA 1"))
        player.wait(lambda: player.mode == 1)
        player.select(111)
        below = (x + 2, 4, z)
        shallow = (x + 2, 5, z)
        watcher.wait(lambda: watcher.block(below) == (9, 1))
        player.use(below, 1, 111)
        for peer in player, watcher:
            peer.wait(lambda: peer.block(shallow) == (111, 0))
        player.select(1)
        player.use(shallow, 1, 1)
        for peer in player, watcher:
            peer.wait(
                lambda: peer.block(shallow) == (0, 0)
                and peer.block((x + 2, 6, z)) == (1, 0)
            )
            peer.wait(lambda: len(peer.drops) == 3)
            assert all(v[0] == (111, 1, 0) for v in peer.drops.values())
            print(
                "shallow",
                peer.block(below),
                peer.block(shallow),
                peer.drops,
                flush=True,
            )
    finally:
        watcher.close()
