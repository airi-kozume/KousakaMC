"""Two synthetic peers observe hand-thrown projectiles at three blocks."""

import struct
from collections import Counter


def trial(actor, watcher, string, scenario):
    if scenario == "snow-resume":
        for p in (actor, watcher):
            p.wait(lambda: any(o[0] == 61 for o in p.objects.values()))
            eid = next(i for i, o in p.objects.items() if o[0] == 61)
            p.wait(lambda: eid in p.destroyed, seconds=10)
            print(
                "After restart",
                p.entity,
                p.objects[eid],
                p.object_velocities[eid],
                flush=True,
            )
        return
    item, kind = (344, 62) if scenario.startswith("egg-") else (332, 61)
    if scenario == "egg-brood":
        actor.select(344, count=16)
        actor.send(bytes([12]) + struct.pack(">ffB", 0.0, 65.0, 1))
        counts = Counter()
        previous = 0
        for i in range(256):
            actor.use((-1, 255, -1), 255, 344)
            watcher.wait(
                lambda: sum(
                    obj[0] == 62 and eid in watcher.destroyed
                    for eid, obj in watcher.objects.items()
                )
                == i + 1
            )
            if i % 8 == 7:
                actor.pump(0.05)
            births = Counter(k for k, _ in watcher.births.values())[93]
            counts[births - previous] += 1
            if births - previous >= 4:
                print("Large hatch", i + 1, births - previous, flush=True)
            previous = births
        print("Hatch sizes at removal", counts, flush=True)
        assert set(counts).issubset({0, 1, 4})
        watcher.pump(1)
        for p in (actor, watcher):
            p.pump(0.25)
            eggs = [eid for eid, o in p.objects.items() if o[0] == 62]
            chicks = [
                (eid, pos, p.mobs[eid][2].get(12))
                for eid, (k, pos) in p.births.items()
                if k == 93
            ]
            print("Brood", p.entity, len(eggs), len(chicks), chicks[:4], flush=True)
            assert len(eggs) == 256
            assert chicks and all(age and age[0] < 0 for _, _, age in chicks)
        assert {i for i, (k, _) in actor.births.items() if k == 93} == {
            i for i, (k, _) in watcher.births.items() if k == 93
        }
        return
    player = scenario.endswith("-player")
    creative = scenario.endswith("-creative")
    actor.select(item, count=16)
    if scenario.endswith("-flight"):
        actor.send(bytes([3]) + string("/gamemode QA 0"))
        actor.wait(lambda: actor.mode == 0)
        actor.send(bytes([12]) + struct.pack(">ffB", 0.0, -78.0, 1))
        actor.use((-1, 255, -1), 255, item)
        watcher.wait(lambda: any(o[0] == kind for o in watcher.objects.values()))
        actor.wait(lambda: actor.slots.get((0, 36)) == (item, 15, 0))
        print("High throw", watcher.objects, flush=True)
        return
    if player:
        watcher.move(9.5, 4, 11.5)
        actor.send(bytes([3]) + string("/gamemode Watcher 0"))
        watcher.wait(lambda: watcher.mode == 0)
    else:
        actor.select(383, damage=92)
        actor.use((9, 3, 11), 1, 383, 92)
        watcher.wait(lambda: any(k == 92 for k, _ in watcher.births.values()))
        actor.select(item, count=16)
    if not creative:
        actor.send(bytes([3]) + string("/gamemode QA 0"))
        actor.wait(lambda: actor.mode == 0)
    watcher.pump(0.35)
    actor.status_events = []
    watcher.status_events = []
    watcher.trace_entity = watcher.entity
    actor.send(bytes([12]) + struct.pack(">ffB", 0.0, 0.0 if player else 10.0, 1))
    for _ in range(3):
        actor.use((-1, 255, -1), 255, item)
        watcher.pump(0.72)
        actor.pump(0.1)
    for p in (actor, watcher):
        print(
            "Throws",
            scenario,
            p.entity,
            "slot",
            p.slots.get((0, 36)),
            "hp",
            p.health,
            "shots",
            [
                (o, p.object_velocities.get(i))
                for i, o in p.objects.items()
                if o[0] == kind
            ],
            "hurt",
            p.status_events,
            "motion",
            p.hurt_motion[-6:],
            flush=True,
        )

        throws = [i for i, o in p.objects.items() if o[0] == kind]
        assert len(throws) == 3
        assert all(
            p.objects[i][1:] == (0, (298, 176, 272), None) and i in p.object_velocities
            for i in throws
        )
        if player:
            assert p.health[0] == 20 and not p.status_events and not p.hurt_motion
        else:
            assert any(
                status == 2
                for _, i, status in p.status_events
                if p.births.get(i, (None,))[0] == 92
            )
    assert actor.slots[0, 36] == (item, 16 if creative else 13, 0)
