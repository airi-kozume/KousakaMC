"""Observe a period drinking or splash-potion use from both clients."""

import struct
import time


def use(port, actor, string, damage, splash):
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
        for p, n in ((actor, "QA"), (viewer, "Watcher")):
            actor.send(bytes([3]) + string("/gamemode " + n + " 0"))
            p.wait(lambda: p.mode == 0)
        actor.send(bytes([12]) + struct.pack(">ffB", 0.0, 65.0 if splash else 0.0, 1))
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
            "Actor status effects",
            actor.potion_events,
            "observer",
            viewer.potion_events,
            flush=True,
        )
        print("Splash objects", actor.objects, "impact", viewer.effects, flush=True)
    finally:
        viewer.close()
