"""Two synthetic peers observe hand-thrown projectiles at three blocks."""

import struct
from collections import Counter


def trial(actor, watcher, string, scenario):
    if scenario in ("snow-resume", "xp-resume"):
        kind = 61 if scenario == "snow-resume" else 75
        for p in (actor, watcher):
            p.wait(lambda: any(o[0] == kind for o in p.objects.values()))
            eid = next(i for i, o in p.objects.items() if o[0] == kind)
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
    if scenario.startswith("xp-"):
        item, kind = 384, 75
        if scenario != "xp-flight":
            return bottles(
                actor,
                watcher,
                string,
                scenario != "xp-survival",
                scenario == "xp-rewards",
            )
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


def bottles(a, b, string, creative, survey):
    a.select(384, count=16)
    if not creative:
        a.send(bytes([3]) + string("/gamemode QA 0"))
        a.wait(lambda: a.mode == 0)
    pitches = [90.0] * 96 if survey else (0.0, 65.0, 90.0, 45.0, 75.0)
    awards = Counter()
    for count, pitch in enumerate(pitches, 1):
        old = set(b.orbs)
        shots = set(b.objects)
        a.send(bytes([12]) + struct.pack(">ffB", 0.0, pitch, 1))
        a.use((-1, 255, -1), 255, 384)
        b.wait(lambda: any(i not in shots and o[0] == 75 for i, o in b.objects.items()))
        shot = next(i for i, o in b.objects.items() if o[0] == 75 and i not in shots)
        b.wait(lambda: shot in b.destroyed)
        b.pump(0.1 if survey else 0.3)
        a.pump(0.1 if survey else 0.25)
        orbs = {i: p for i, p in b.orbs.items() if i not in old}
        assert a.slots[0, 36] == (384, 16 if creative else 16 - count, 0)
        assert a.objects[shot] == b.objects[shot] == (75, 0, (298, 176, 272), None)
        assert a.object_velocities[shot] == b.object_velocities[shot]
        assert (
            a.effects[-1] == b.effects[-1]
            and a.effects[-1][0] == 2002
            and a.effects[-1][-1] == 0
        )
        total = sum(n for _, n in orbs.values())
        assert 3 <= total <= 11
        awards[total] += 1
        assert all(a.orbs[i][1] == n for i, (_, n) in orbs.items())
        print(
            "XP",
            creative,
            pitch,
            "stack",
            a.slots.get((0, 36)),
            b.objects[shot],
            b.object_velocities.get(shot),
            "fx",
            b.effects[-1:],
            "orbs",
            orbs,
            "value",
            sum(v for pos, v in orbs.values()),
            flush=True,
        )
    print("Awards", awards, flush=True)
    b.pump(2)
    a.pump(0.2)
    print(
        "Experience",
        a.experience[-1:],
        b.experience[-1:],
        len(a.orbs),
        len(b.orbs),
        flush=True,
    )
