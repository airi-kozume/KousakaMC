"""Paired protocol observations of the historical fishing float and rod."""

from contextlib import closing
from concurrent.futures import ThreadPoolExecutor
import struct
import time


def stage(world, visitors, mode):
    world.mkdir(exist_ok=True)
    if mode in ("water", "catch"):
        from reference_plots import write_fields

        plots = []
        for cz in (64, 65):
            blocks = bytearray(4096)
            for y, bid in enumerate((7, 3, 3, 2)):
                blocks[256 * y : 256 * y + 256] = bytes([bid]) * 256
            for z in range(16):
                if 1033 <= 16 * cz + z <= 1052:
                    for y in (2, 3):
                        for x in range(1, 15):
                            blocks[256 * y + 16 * z + x] = 9
            plots.append((64, cz, blocks, bytes(2048), [4] * 256))
        write_fields(world, plots)
    gear = [(i, item, 0, 0) for i, item in enumerate([280, 280, 280, 287, 287] * 2, 9)]
    visitors(world, (1032, 4, 1032), offsets=(0.5, 2.5), equipment=gear)


def trial(port, a, string, mode):
    with closing(type(a)(port, "Watcher")) as b:
        peers = a, b
        for peer in peers:
            peer.wait(lambda: peer.position is not None)
        x, z = a.position
        a.send(b"\x03" + string("/tp Watcher QA"))
        b.wait(lambda: len(b.corrections) >= 2)
        b.move(x + 2.5, 4, z + 0.5)
        a.move(x + 0.5, 4, z + 0.5)

        def both(seconds):
            with ThreadPoolExecutor(max_workers=2) as pool:
                list(pool.map(lambda p: p.pump(seconds), peers))

        both(0.5)
        a.select(58)
        bench = (x - 3, 4, z - 2)
        a.use((x - 3, 3, z - 2), 1, 58)
        b.expect({bench: (58, 0)})
        a.send(b"\x03" + string("/gamemode QA 0"))
        a.wait(lambda: a.mode == 0)
        both(0.45)
        a.send(b"\x10" + struct.pack(">h", 8))
        a.use(bench, 1, -1)
        a.wait(lambda: a.window is not None)
        w = a.window[0]
        seq = 0
        slot = 10

        def click(s, prediction):
            nonlocal seq
            seq += 1
            a.click(w, s, seq, prediction)

        for hand, cells in enumerate(((3, 5, 7, 6, 9), (1, 5, 9, 4, 7))):
            for cell, item in zip(cells, (280, 280, 280, 287, 287)):
                click(slot, (item, 1, 0))
                slot += 1
                click(cell, None)
            click(0, (346, 1, 0))
            click(45 - hand, None)
        a.send(bytes([0x65, w]))
        b.wait(lambda: b.equipment.get((a.entity, 0)) == (346, 0))
        print("Both recipes accepted", flush=True)

        def use():
            a.use((-1, 255, -1), 255, 346)

        casts = (
            [(0, 0, 2, "reel"), (90, 30, 0.5, "reel"), (-90, 80, 0.7, "switch"), (180, -50, 0.18, "reel")]
            if mode == "cast"
            else [(0, 0, 5, "reel"), (0, 25, 5, "reel"), (0, 65, 4, "reel")]
        )
        if mode == "catch":
            casts = [(0, 0, 2, "reel"), (0, 25, 2, "reel")] * 2
        catches = 0
        for index, (yaw, pitch, delay, finish) in enumerate(casts):
            before = set(a.drops)
            a.send(b"\x0c" + struct.pack(">ffB", yaw, pitch, 1))
            prev = set(a.objects)
            use()
            a.wait(lambda: any(i not in prev for i in a.objects))
            eid = next(i for i in a.objects if i not in prev)
            b.wait(lambda: eid in b.objects)
            assert a.objects[eid] == b.objects[eid]
            kind, data, spawn, velocity = a.objects[eid]
            assert kind == 90 and data == 0 and velocity is None
            print(
                "Cast",
                index,
                a.entity,
                (x, z),
                yaw,
                pitch,
                eid,
                a.objects[eid],
                b.objects[eid],
                flush=True,
            )
            for peer in peers:
                peer.trace_entity = eid
                peer.movement_samples = []
                peer.hurt_motion = []
            both(delay)
            if mode == "catch":
                a.hurt_motion = []
                start = time.monotonic()
                while time.monotonic() - start < 32:
                    a.pump(0.065)
                    if (
                        any(k == "velocity" and v[1] < -350 for k, v in a.hurt_motion)
                        or a.entity_positions[eid][1] < 116
                    ):
                        break
                    b.pump(0.055)
                print("Reaction", round(time.monotonic() - start, 3), a.hurt_motion[-3:], flush=True)
            assert a.object_velocities[eid] == b.object_velocities[eid]
            print(
                "Flight",
                a.object_velocities.get(eid),
                a.entity_positions[eid],
                [(round(t - a.object_times[eid], 3), kind, pos) for t, kind, pos in a.movement_samples],
                a.hurt_motion,
                flush=True,
            )
            if finish == "switch":
                a.send(b"\x10" + struct.pack(">h", 1))
            else:
                use()
            both(0.5)
            assert eid in a.destroyed and eid in b.destroyed
            if mode == "catch":
                both(0.85)
                for drop in a.drops.keys() - before:
                    if a.drops[drop][0][0] == 349:
                        assert a.drops[drop] == b.drops[drop]
                        assert a.drops[drop][0] == (349, 1, 0)
                        catches += 1
                        print(
                            "Raw fish",
                            drop,
                            a.drops[drop],
                            a.object_velocities.get(drop),
                            a.taken.get(drop),
                            a.orbs,
                            flush=True,
                        )
                print("Rod", a.slots.get((0, 44)), flush=True)
                if catches:
                    assert a.slots[0, 44] == (346, 1, catches)
                    break
            if mode == "cast":
                assert a.slots[0, 44] == (346, 1, min(2 + index * 2, 4))
            print(
                "After",
                finish,
                eid in a.destroyed,
                eid in b.destroyed,
                a.slots.get((0, 44)),
                b.equipment.get((a.entity, 0)),
                a.animations,
                b.animations,
                flush=True,
            )
            if finish == "switch":
                a.send(b"\x10" + struct.pack(">h", 8))
        if mode == "catch":
            assert catches, "No bite in sampled casts, inspect the motion log"
        if mode == "cast":
            a.send(b"\x0c" + struct.pack(">ffB", 0, 0, 1))
            prev = set(a.objects)
            use()
            a.wait(lambda: any(i not in prev for i in a.objects))
            eid = next(i for i in a.objects if i not in prev)
            b.wait(lambda: eid in b.objects)
            both(1.25)
            a.send(b"\x10" + struct.pack(">h", 7))
            both(0.55)
            assert eid not in a.destroyed and eid not in b.destroyed
            print("Another rod", eid in a.destroyed, eid in b.destroyed, flush=True)
            with closing(type(a)(port, "Later")) as late:
                late.wait(lambda: late.position is not None)
                a.send(b"\x03" + string("/tp Later QA"))
                late.pump(1)
                assert late.objects[eid][:2] == (90, 0)
                print("Late observer", late.objects.get(eid), flush=True)
                a.close()
                b.pump(0.9)
                late.pump(0.4)
                assert eid in b.destroyed and eid in late.destroyed
                print("Disconnect", eid in b.destroyed, eid in late.destroyed, flush=True)
