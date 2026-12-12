"""Observe a period drinking or splash-potion use from both clients."""

import struct
import time


def use(
    port, actor, string, damage, splash, creative=False, pitch=65.0, separation=2.0
):
    viewer = type(actor)(port, "Watcher")
    try:
        for p in (actor, viewer):
            p.wait(lambda: p.position is not None)
        actor.send(bytes([3]) + string("/tp Watcher QA"))
        viewer.wait(lambda: len(viewer.corrections) > 1)
        x, z = actor.position
        actor.move(x + 0.5, 4.0, z + 0.5)
        viewer.move(x + 0.5, 4.0, z + 0.5 + separation)
        actor.select(373, damage=damage)
        viewer.select(276)
        for p, n in ((actor, "QA"), (viewer, "Watcher")):
            if p is actor and creative:
                continue
            actor.send(bytes([3]) + string("/gamemode " + n + " 0"))
            p.wait(lambda: p.mode == 0)
        actor.send(bytes([12]) + struct.pack(">ffB", 0.0, pitch if splash else 0.0, 1))
        # Let login protection expire before the two clients measure health effects.
        for p in (actor, viewer):
            p.pump(1.8)

        def hit(a, b):
            a.send(bytes([7]) + struct.pack(">iiB", a.entity, b.entity, 1))
            b.pump(0.24)

        if not creative:
            hit(viewer, actor)
        initial = (actor.health, viewer.health)
        t = time.monotonic()
        actor.use((-1, 255, -1), 255, 373, damage=damage)
        while time.monotonic() - t < 5:
            for p in (actor, viewer):
                p.pump(0.09)
            if not splash and actor.slots.get((0, 36)) == (374, 1, 0):
                break
            if splash and any(e[0] == 2002 for e in viewer.effects):
                break
        for p in (actor, viewer):
            p.pump(0.25)
        print(
            "Splash" if splash else "Drink",
            damage,
            "seconds",
            round(time.monotonic() - t, 2),
            "slot",
            actor.slots.get((0, 36)),
            "health",
            actor.health,
            viewer.health,
            flush=True,
        )
        print(
            "Prior health",
            initial,
            "colors",
            actor.potion_colors,
            viewer.potion_colors,
            "use flags",
            viewer.flag_events,
            flush=True,
        )
        hit(actor, viewer)
        print("After melee with held potion or bottle", viewer.health, flush=True)
        print(
            "Actor status effects",
            actor.potion_events,
            "observer",
            viewer.potion_events,
            flush=True,
        )
        print("Splash objects", actor.objects, "impact", viewer.effects, flush=True)
    finally:
        viewer.close()


def course(port, actor, string, trial):
    viewer = type(actor)(port, "Watcher")
    try:
        for p in (actor, viewer):
            p.wait(lambda: p.position is not None)
        actor.send(bytes([3]) + string("/tp Watcher QA"))
        viewer.wait(lambda: len(viewer.corrections) > 1)
        x, z = actor.position
        actor.move(x + 0.5, 4.0, z + 0.5)
        viewer.move(x + 0.5, 4.0, z + 2.5)
        first = {
            "milk": 8194,
            "lava": 8195,
            "cancel": 8194,
            "poison": 8196,
            "regen": 8193,
            "poison-strong": 8228,
            "regen-strong": 8225,
            "strength": 8201,
            "weakness": 8200,
        }[trial]
        if trial == "lava":
            actor.dig((x + 2, 3, z))
            actor.expect({(x + 2, 3, z): (0, 0)})
            actor.select(10)
            actor.use((x + 2, 2, z), 1, 10)
            viewer.wait(lambda: viewer.block((x + 2, 3, z)) in ((10, 0), (11, 0)))
        actor.select(373, damage=first)
        actor.select(373, 37, damage=8195)
        actor.select(335, 38)
        actor.select(276, 39)
        viewer.select(276)
        for p, n in ((actor, "QA"), (viewer, "Watcher")):
            actor.send(bytes([3]) + string("/gamemode " + n + " 0"))
            p.wait(lambda: p.mode == 0)
        for p in (actor, viewer):
            p.pump(1.9)
        if "regen" in trial:
            for _ in range(2):
                viewer.send(
                    bytes([7]) + struct.pack(">iiB", viewer.entity, actor.entity, 1)
                )
                time.sleep(0.6)

        def drink(hotbar, item, damage):
            actor.send(bytes([16]) + struct.pack(">h", hotbar))
            actor.use((-1, 255, -1), 255, item, damage=damage)

        start = time.monotonic()
        drink(0, 373, first)
        if trial == "cancel":
            time.sleep(0.35)
            actor.send(bytes([14]) + struct.pack(">BiBiB", 5, 0, 0, 0, 0))
            for p in (actor, viewer):
                p.pump(1.0)
        else:
            actor.wait(lambda: len(actor.potion_events) > 0)
            if trial == "milk":
                drink(1, 373, 8195)
                actor.wait(lambda: len(actor.potion_events) >= 2)
                actor.pump(0.2)
                viewer.pump(0.2)
                print(
                    "Mixed effect colors",
                    actor.potion_colors,
                    viewer.potion_colors,
                    flush=True,
                )
                drink(2, 335, 0)
                for p in (actor, viewer):
                    p.pump(1.5)
            elif trial == "lava":
                actor.move(x + 2.5, 3.0, z + 0.5)
                for p in (actor, viewer):
                    p.pump(1.3)
                print(
                    "Protected lava health",
                    actor.health,
                    "observer flags",
                    viewer.flags,
                    flush=True,
                )
                drink(2, 335, 0)
                actor.wait(lambda: actor.health and actor.health[0] < 20)
                print("After milk in lava", actor.health, flush=True)
            elif trial in ("strength", "weakness"):
                actor.send(bytes([16]) + struct.pack(">h", 3))
                actor.send(
                    bytes([7]) + struct.pack(">iiB", actor.entity, viewer.entity, 1)
                )
                viewer.pump(0.6)
            else:
                for _ in range(8):
                    actor.pump(0.4)
                    viewer.pump(0.2)
        actor.pump(0.3)
        print(
            trial,
            "vitals",
            [(round(t - start, 2), h) for t, h in actor.health_events],
            "target",
            viewer.health,
            "effects",
            actor.potion_events,
            "color",
            viewer.potion_colors,
            "flags",
            viewer.flag_events,
            "hands",
            [actor.slots.get((0, i)) for i in range(36, 40)],
            flush=True,
        )
    finally:
        viewer.close()


def milk_cow(port, actor, string, kind):
    viewer = type(actor)(port, "Watcher")
    try:
        for p in (actor, viewer):
            p.wait(lambda: p.position is not None)
        actor.send(bytes([3]) + string("/tp Watcher QA"))
        viewer.wait(lambda: len(viewer.corrections) > 1)
        x, z = actor.position
        actor.move(x + 0.5, 4.0, z + 0.5)
        viewer.move(x + 0.5, 4.0, z + 2.5)
        actor.select(383, damage=kind)
        actor.use((x + 1, 3, z), 1, 383, damage=kind)
        actor.wait(lambda: any(k == kind for k, _, _ in actor.mobs.values()))
        eid = next(i for i, m in actor.mobs.items() if m[0] == kind)
        for creative, item, count in (
            (True, 325, 1),
            (True, 325, 3),
            (True, 281, 1),
            (True, 281, 3),
            (False, 325, 1),
            (False, 281, 1),
        ):
            if creative or item == 325:
                actor.select(item, count=count)
                actor.select(281, 37)
            if not creative and item == 325:
                actor.send(bytes([3]) + string("/gamemode QA 0"))
                actor.wait(lambda: actor.mode == 0)
            slot = 1 if not creative and item == 281 else 0
            actor.send(bytes([16]) + struct.pack(">h", slot))
            viewer.wait(
                lambda: viewer.equipment.get((actor.entity, 0), (0,))[0] == item
            )
            loc = actor.mobs[eid][1]
            actor.move(loc[0] / 32 - 1, loc[1] / 32, loc[2] / 32)
            actor.send(bytes([7]) + struct.pack(">iiB", actor.entity, eid, 0))
            viewer.pump(0.45)
            actor.pump(0.3)
            print(
                "Milk or stew",
                kind,
                creative,
                item,
                count,
                "hands",
                [actor.slots.get((0, i)) for i in range(36, 41)],
                "observer held",
                viewer.equipment.get((actor.entity, 0)),
                flush=True,
            )
    finally:
        viewer.close()


def flight(port, actor, string, damage):
    viewer = type(actor)(port, "Watcher")
    try:
        for p in (actor, viewer):
            p.wait(lambda: p.position is not None)
        actor.send(bytes([3]) + string("/tp Watcher QA"))
        viewer.wait(lambda: len(viewer.corrections) > 1)
        x, z = actor.position
        actor.move(x + 0.5, 4.0, z + 0.5)
        viewer.move(x + 0.5, 4.0, z + 2.5)
        actor.select(373, damage=damage)
        actor.send(bytes([3]) + string("/gamemode QA 0"))
        actor.wait(lambda: actor.mode == 0)
        actor.send(bytes([12]) + struct.pack(">ffB", 0.0, -78.0, 1))
        actor.use((-1, 255, -1), 255, 373, damage=damage)
        actor.wait(lambda: any(v[0] == 73 for v in actor.objects.values()))
        viewer.wait(lambda: any(v[0] == 73 for v in viewer.objects.values()))
        print("Airborne splash", actor.objects, viewer.objects, flush=True)
    finally:
        viewer.close()


def resume_flight(port, actor):
    viewer = type(actor)(port, "Watcher")
    try:
        for p in (actor, viewer):
            p.wait(lambda: p.position is not None)
        for p in (actor, viewer):
            p.pump(1.3)
        print(
            "Native potion after restart",
            actor.objects,
            viewer.objects,
            "impacts",
            actor.effects,
            viewer.effects,
            "active",
            actor.potion_events,
            viewer.potion_events,
            flush=True,
        )
    finally:
        viewer.close()


def splash_mob(port, actor, string, kind, damage):
    viewer = type(actor)(port, "Watcher")
    try:
        for p in (actor, viewer):
            p.wait(lambda: p.position is not None)
        actor.send(bytes([3]) + string("/time set 17000"))
        actor.send(bytes([3]) + string("/tp Watcher QA"))
        viewer.wait(lambda: len(viewer.corrections) > 1)
        x, z = actor.position
        viewer.move(x - 0.5, 4, z + 0.5)
        actor.move(x + 0.5, 4, z + 0.5)
        actor.select(383, damage=kind)
        actor.use((x, 3, z + 2), 1, 383, damage=kind)
        actor.wait(
            lambda: any(
                m[0] == kind and abs(m[1][0] / 32 - x) < 2 and abs(m[1][2] / 32 - z) < 4
                for m in actor.mobs.values()
            )
        )
        eid = next(
            i
            for i, m in actor.mobs.items()
            if m[0] == kind and abs(m[1][0] / 32 - x) < 2 and abs(m[1][2] / 32 - z) < 4
        )
        actor.trace_entity = eid
        viewer.trace_entity = eid
        actor.select(373, damage=damage)
        actor.send(bytes([12]) + struct.pack(">ffB", 0.0, 27.0, 1))
        actor.use((-1, 255, -1), 255, 373, damage=damage)
        viewer.wait(lambda: any(v[0] == 2002 for v in viewer.effects))
        for p in (actor, viewer):
            p.pump(0.35)
        print(
            "Splash on species",
            kind,
            "mob",
            eid,
            "native metadata",
            viewer.mobs.get(eid),
            "last status",
            viewer.status.get(eid),
            "effects",
            actor.potion_events,
            viewer.potion_events,
            "colors",
            viewer.potion_colors,
            "motion",
            viewer.hurt_motion,
            "effect position",
            viewer.effects[-1],
            flush=True,
        )
    finally:
        viewer.close()


def hunt(port, actor, string):
    viewer = type(actor)(port, "Watcher")
    try:
        for p in (actor, viewer):
            p.wait(lambda: p.position is not None)
        actor.send(bytes([3]) + string("/tp Watcher QA"))
        viewer.wait(lambda: len(viewer.corrections) > 1)
        x, z = actor.position
        actor.move(x + 0.5, 4.0, z + 0.5)
        viewer.move(x + 6.5, 4.0, z + 0.5)
        actor.select(383, damage=93)
        actor.use((x, 3, z + 2), 1, 383, damage=93)
        actor.wait(
            lambda: any(
                m[0] == 93 and abs(m[1][0] / 32 - x) < 2 and abs(m[1][2] / 32 - z) < 4
                for m in actor.mobs.values()
            )
        )
        eid = next(
            i
            for i, m in actor.mobs.items()
            if m[0] == 93 and abs(m[1][0] / 32 - x) < 2 and abs(m[1][2] / 32 - z) < 4
        )
        actor.select(373, damage=16428)
        actor.send(bytes([3]) + string("/gamemode QA 0"))
        actor.wait(lambda: actor.mode == 0)
        actor.send(bytes([12]) + struct.pack(">ffB", 0.0, 35.0, 1))
        actor.use((-1, 255, -1), 255, 373, damage=16428)
        viewer.wait(lambda: viewer.status.get(eid) == 3)
        actor.move(x - 6.5, 4.0, z + 0.5)
        viewer.wait(lambda: eid in viewer.destroyed)
        for p in (actor, viewer):
            p.pump(0.6)
        print(
            "Splash chicken kill",
            eid,
            "drops",
            viewer.drops,
            "orbs",
            viewer.orbs,
            "effects",
            viewer.effects,
            flush=True,
        )
    finally:
        viewer.close()


def repeat_doses(port, actor, string):
    """Observe a fresh status packet even when the new dose loses."""
    from contextlib import closing

    with closing(type(actor)(port, "Watcher")) as observer:
        for p in actor, observer:
            p.wait(lambda: p.position is not None)
        actor.send(bytes([3]) + string("/tp Watcher QA"))
        observer.wait(lambda: len(observer.corrections) > 1)
        x, z = actor.position
        actor.move(x + 0.5, 4.0, z + 0.5)
        observer.move(x + 0.5, 4.0, z + 1.5)
        # damage, status, amplifier, max duration, observer particle color
        doses = [
            (8258, 1, 0, 9600, 8171462),
            (8194, 1, 0, 9600, 8171462),
            (8226, 1, 1, 1800, 8171462),
            (8194, 1, 1, 1800, 8171462),
            (8266, 2, 0, 4800, 7379119),
            (8202, 2, 0, 4800, 7379119),
        ]
        for i, (d, *_) in enumerate(doses):
            actor.select(373, slot=36 + i, damage=d)
        actor.send(bytes([3]) + string("/gamemode QA 0"))
        actor.wait(lambda: actor.mode == 0)
        for i, (damage, status, amp, limit, color) in enumerate(doses):
            actor.send(bytes([16]) + struct.pack(">h", i))
            actor.use((-1, 255, -1), 255, 373, damage=damage)
            actor.wait(lambda: actor.slots.get((0, 36 + i)) == (374, 1, 0))
            actor.pump(0.2)
            observer.pump(0.2)
            print("Drink", damage, actor.potion_events, observer.potion_colors, flush=True)
            (event,) = actor.potion_events
            assert event[:3] == (actor.entity, status, amp)
            if i % 2 == 0:
                assert event[3] == limit
            else:
                assert limit - 200 < event[3] < limit
            assert observer.potion_colors[actor.entity] == color
            assert not observer.potion_events
            actor.potion_events.clear()
