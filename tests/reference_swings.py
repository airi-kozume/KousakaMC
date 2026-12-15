"""Two Survival players compare explicit arm swings and harvesting alone."""

from concurrent.futures import ThreadPoolExecutor
import struct
import time


def animation(player, action=1):
    return struct.pack(">BiB", 0x12, player.entity, action)


def pulse(pool, a, b):
    def listen(player, other):
        observed = []
        until = time.monotonic() + 3
        while time.monotonic() < until:
            player.packet()
            if player.animations:
                assert player.animations == [(other.entity, 1)]
                observed.append(time.monotonic())
                player.animations.clear()
        return observed

    seeing_b = pool.submit(listen, a, b)
    seeing_a = pool.submit(listen, b, a)
    for _ in range(44):
        for player in (a, b):
            player.send(animation(player))
        time.sleep(.05)
    for label, observations in (("QA", seeing_a), ("Watcher", seeing_b)):
        times = observations.result()
        gaps = [round((end - start) * 1000) for start, end in zip(times, times[1:])]
        print(label, "pulse gaps (ms)", gaps, flush=True)
        assert 1 < len(times) < 44


def trial(a, b, effects):
    for player, other in ((a, b), (b, a)):
        player.wait(lambda: other.entity in player.players.values())
        assert player.mode == 0
    x, z = a.position
    with ThreadPoolExecutor(2) as pool:
        def read(label, actor=0, observer=0, duration=.45):
            list(pool.map(lambda p: p.pump(duration), (a, b)))
            print(label, "actor", a.animations, "observer", b.animations, flush=True)
            assert a.animations == [(b.entity, 1)] * actor
            if observer is None:
                assert len(b.animations) in (1, 2)
                observer = len(b.animations)
            assert b.animations == [(a.entity, 1)] * observer
            for player in a, b:
                player.animations.clear()

        read("ready")
        if effects:
            for player, effect in ((a, 3), (b, 4)):
                print("effects", player.entity, player.potion_events, flush=True)
                assert any(event[:3] == (player.entity, effect, 0) for event in player.potion_events)
            return pulse(pool, a, b)

        a.send(animation(a))
        read("single", observer=1)
        a.send(animation(a) * 6)
        read("burst", observer=1)
        a.send(b"".join(animation(a, i) for i in [0, 2, 3, 6, 7]))
        read("other actions")
        a.send(animation(a))
        b.send(animation(b))
        read("both", actor=1, observer=1)
        for lag in (.05, .1, .15, .2, .25, .3, .35):
            a.send(animation(a))
            time.sleep(lag)
            a.send(animation(a))
            read(lag, observer=None)
        pulse(pool, a, b)

        ground = (x + 1, 3, z + 1)
        for player in (a, b):
            assert player.block(ground) == (2, 0)
        a.dig(ground)
        read("start digging", duration=1.2)
        a.send(struct.pack(">BBiBiB", 0x0e, 2, *ground, 1))
        read("finish digging")
        for player in (a, b):
            assert player.block(ground) == (0, 0)

        fern = (x, 4, z)
        for swing in (0, 1):
            a.send(struct.pack(">Bh", 0x10, 2 + swing))
            a.use((x, 3, z), 1, 31, 2)
            read("plant")
            for player in (a, b):
                assert player.block(fern) == (31, 2)
            a.send(struct.pack(">Bh", 0x10, 1) + animation(a) * swing)
            a.dig(fern)
            read("swing and shear" if swing else "shear", observer=swing, duration=.8)
            for player in (a, b):
                assert player.block(fern) == (0, 0)
                assert sum(stack == (31, 1, 2) for stack, _, _ in player.drops.values()) == 1 + swing
            assert a.slots[0, 37] == (359, 1, 1 + swing)
