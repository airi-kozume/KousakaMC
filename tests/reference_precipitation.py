"""Compare Fire Aspect exposure and farmland moisture at original-server weather sites."""
import math
import struct
import time


def duel(actor, watcher, string, roof, slab):
    x, z = watcher.position
    actor.trace_entity = watcher.entity
    watcher.trace_entity = watcher.entity
    if slab:
        actor.send(bytes([3]) + string("/op Watcher"))
        actor.pump(.3)
        watcher.select(44)
        watcher.use((x,3,z+1),1,44)
        watcher.expect({(x,4,z+1):(44,0)})
        watcher.move(x+.5,4.6,z+.5)
        time.sleep(.1)
        watcher.move(x+.5,4.5,z+1.5)
        watcher.pump(.3)
    if roof:
        # Raise a support beside the target then extend the canopy over the target.
        watcher.select(roof)
        for y in range(3, 7):
            watcher.use((x, y, z + 1), 1, roof)
            watcher.expect({(x, y + 1, z + 1): (roof, 0)})
        watcher.use((x, 7, z+1), 2, roof)
        watcher.expect({(x,7,z): (roof,0)})
    actor.send(bytes([3]) + string("/gamemode Watcher 0"))
    watcher.wait(lambda: watcher.mode == 0)
    watcher.pump(3.2)
    watcher.health_events.clear()
    actor.send(bytes([7]) + struct.pack(">iiB", actor.entity, watcher.entity, 1))
    watcher.wait(lambda: bool(watcher.health_events))
    watcher.pump(2.5)
    actor.pump(.15)
    expected_fire = bool(roof or slab or (1, 0) not in watcher.reasons)
    print("Exposure", roof, "slab", slab, "reasons", watcher.reasons, "hp", watcher.health_events,
          "wearer flags", watcher.flag_events, "observer flags", actor.flag_events, flush=True)
    if expected_fire:
        assert len(watcher.health_events) >= 2 and watcher.health_events[0][1] == 14
    if roof:
        watcher.move(x + .5, 4., z - .5)
        watcher.pump(1.2)
        actor.pump(.15)
        print("Stepped outside", watcher.health, watcher.flag_events, actor.flag_events, flush=True)
        assert watcher.flags[watcher.entity] & 1 == 0 and actor.flags[watcher.entity] & 1 == 0


def walk(player, x, z):
    sx, sz = getattr(player, "weather_position", (player.position[0]+.5, player.position[1]+.5))
    steps = max(1, math.ceil(math.hypot(x-sx, z-sz) / .8))
    for i in range(1, steps+1):
        player.move(sx+(x-sx)*i/steps, 4., sz+(z-sz)*i/steps)
        time.sleep(.11)
    player.weather_position = (x,z)


def farm(actor, watcher, string):
    # Each field has crops to keep dry tilled soil in place. No water is installed.
    groups = ((4, "open"), (11, "glass"), (20, "snow"), (36, "desert"))
    plots = {name: [] for _, name in groups}
    actor.send(bytes([3]) + string("/op Watcher"))
    for x, name in groups:
        walk(actor,x + .5,6.5)
        actor.pump(.18)
        for cx in range(x,x+4):
            for z in range(7,11):
                ground, top = (cx,3,z), (cx,4,z)
                if actor.block(top) and actor.block(top)[0] == 78:
                    actor.dig(top)
                    actor.expect({top:(0,0)})
                actor.select(292)
                actor.use(ground,1,292)
                actor.wait(lambda: actor.block(ground)[0] == 60)
                actor.select(295)
                actor.use(ground,1,295)
                actor.wait(lambda: actor.block(top)[0] == 59)
                plots[name].append(ground)
    walk(actor,18.5,8.5)
    walk(watcher,18.5,9.5)
    actor.wait(lambda:any(actor.block(p)==(60,7) for p in plots["open"]),seconds=80)
    actor.pump(7)
    for peer in (actor,watcher):
        peer.wait(lambda:any(peer.block(p)==(60,7) for p in plots["open"]),seconds=16)
        peer.wait(lambda: all(peer.block((x,y+1,z)) and peer.block((x,y+1,z))[0] == 59
                              for field in plots.values() for x,y,z in field),seconds=15)
        observed = {name: [peer.block(p) for p in field] for name, field in plots.items()}
        print("Fields", peer.entity, observed, flush=True)
        assert (60, 7) in observed["open"]
        assert all(tile == (60, 0) for name in ("glass", "snow", "desert") for tile in observed[name])


def sunburn(actor, watcher, string):
    actor.select(383,damage=54)
    ids = []
    for x in (6, 13, 22, 38):
        walk(actor,x+.5,14.5)
        actor.pump(.2)
        old = set(actor.births)
        actor.use((x,3,12),1,383,54)
        actor.wait(lambda:any(i not in old and kind==54 for i,(kind,_) in actor.births.items()))
        ids.append(next(i for i,(kind,_) in actor.births.items() if i not in old and kind==54))
    walk(actor,18.5,8.5)
    walk(watcher,18.5,9.5)
    actor.pump(12)
    watcher.pump(.3)
    for p in (actor,watcher):
        print("Noon zombies", p.entity, ids, [(i,p.flags.get(i)) for i in ids],
              [e for e in p.flag_events if e[0] in ids], flush=True)
