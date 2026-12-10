"""Observe mooshroom shearing over protocol 29 without inspecting game code."""
from contextlib import closing
import struct


def mooshroom(port, actor, string, mode):
    with closing(type(actor)(port, "Watcher")) as watcher:
        for peer in (actor, watcher):
            peer.wait(lambda: peer.position is not None)
        actor.send(bytes([3]) + string("/tp Watcher QA"))
        watcher.wait(lambda: len(watcher.corrections) > 1)
        if actor.mode != 1:
            actor.send(bytes([3]) + string("/gamemode QA 1"))
            actor.wait(lambda: actor.mode == 1)
        if mode in ("young", "young-dairy"):
            return young(actor, watcher, string, dairy=mode == "young-dairy")
        if mode == "resume":
            return resume(actor, watcher, string)
        x, z = actor.position
        actor.move(x+.5, 4., z+.5)
        watcher.move(x+.5, 4., z+3.5)
        if mode != "cooldown":
            actor.select(383, damage=96)
            actor.use((x+2, 3, z), 1, 383, damage=96)
        eligible = lambda m: m[0] == 96 and (mode != "cooldown" or m[2][12][0] > 0)
        actor.wait(lambda: any(eligible(m) for m in actor.mobs.values()))
        old = next(eid for eid, m in actor.mobs.items() if eligible(m))
        print("Before shearing", old, actor.mobs[old], flush=True)
        px, py, pz = actor.mobs[old][1]
        actor.move(px/32-1.5, py/32, pz/32)
        if mode != "creative":
            actor.send(bytes([3]) + string("/gamemode QA 0"))
            actor.wait(lambda: actor.mode == 0)
        actor.send(bytes([7]) + struct.pack(">iiB", actor.entity, old, 1))
        for peer in (actor, watcher):
            peer.wait(lambda: peer.status.get(old) == 2)
        if mode != "creative":
            actor.send(bytes([3]) + string("/gamemode QA 1"))
            actor.wait(lambda: actor.mode == 1)
        actor.select(359)
        actor.wait(lambda: actor.slots.get((0, 36)) == (359, 1, 0))
        if mode != "creative":
            actor.send(bytes([3]) + string("/gamemode QA 0"))
            actor.wait(lambda: actor.mode == 0)
        px, py, pz = actor.mobs[old][1]
        actor.move(px/32-1.5, py/32, pz/32)
        actor.send(bytes([7]) + struct.pack(">iiB", actor.entity, old, 0))
        for peer in (actor, watcher):
            peer.wait(lambda: any(m[0] == 92 for m in peer.mobs.values()) and old in peer.destroyed)
            peer.pump(.3)
        cow = next(eid for eid, m in actor.mobs.items() if m[0] == 92)
        assert cow in watcher.mobs and cow != old
        mushrooms = [[stack for stack, _, _ in p.drops.values() if stack[0] == 40]
                     for p in (actor, watcher)]
        print(mode, "old entity", old, "cow", cow, actor.mobs[cow], "mushrooms", mushrooms,
              "shears", actor.slots[0, 36], "effects", actor.effects, flush=True)
        print("Mushroom launches", [v for v in watcher.drops.values() if v[0][0] == 40], flush=True)
        print("Cow spawn", watcher.mob_spawns[cow], flush=True)
        assert mushrooms == [[(40, 1, 0)] * 5] * 2
        assert actor.slots[0, 36] == (359, 1, 0)
        with closing(type(actor)(port, "Visitor")) as visitor:
            actor.send(bytes([3]) + string("/tp Visitor QA"))
            visitor.wait(lambda: cow in visitor.mobs)
            assert old not in visitor.mobs
            print("Late visitor sees the replacement cow", cow, flush=True)


def young(actor, watcher, string, dairy=False):
    actor.wait(lambda: any(m[0] == 96 and m[2][12][0] < 0 for m in actor.mobs.values()))
    calf = next(eid for eid, m in actor.mobs.items() if m[0] == 96 and m[2][12][0] < 0)
    watcher.wait(lambda: calf in watcher.mobs)
    actor.select(359)
    actor.wait(lambda: actor.slots.get((0, 36)) == (359, 1, 0))
    actor.send(bytes([3]) + string("/gamemode QA 0"))
    actor.wait(lambda: actor.mode == 0)
    x, y, z = actor.mobs[calf][1]
    actor.move(x/32-1.5, y/32, z/32)
    actor.send(bytes([7]) + struct.pack(">iiB", actor.entity, calf, 0))
    for peer in (actor, watcher):
        peer.pump(.5)
        assert calf not in peer.destroyed and peer.mobs[calf][2][12][0] < 0
        assert not any(m[0] == 92 for m in peer.mobs.values())
        assert not any(stack[0] == 40 for stack, _, _ in peer.drops.values())
    assert actor.slots[0, 36] == (359, 1, 0)
    print("Both original observers still see the mooshroom calf; no cow or mushroom drops; shears", actor.slots[0, 36], flush=True)
    if dairy:
        actor.send(bytes([3]) + string("/gamemode QA 1"))
        actor.wait(lambda: actor.mode == 1)
        actor.select(325, 37)
        actor.select(281, 38, 2)
        actor.wait(lambda: actor.slots.get((0,38)) == (281,2,0))
        actor.send(bytes([3]) + string("/gamemode QA 0"))
        actor.wait(lambda: actor.mode == 0)
        for slot in (1,2):
            actor.send(bytes([16]) + struct.pack(">h",slot))
            x,y,z = actor.mobs[calf][1]
            actor.move(x/32-1.5,y/32,z/32)
            actor.send(bytes([7]) + struct.pack(">iiB",actor.entity,calf,0))
            for peer in (actor,watcher): peer.pump(.25)
            print("Calf dairy slot",slot,"bucket",actor.slots.get((0,37)),
                  "bowls",actor.slots.get((0,38)),
                  "stew",[v for (w,s),v in actor.slots.items() if w==0 and v and v[0]==282],flush=True)
        assert actor.slots[0,37] == (335,1,0)
        assert actor.slots[0,38] == (281,2,0)
        assert not any(v and v[0] == 282 for (w,s),v in actor.slots.items() if w == 0)


def resume(actor, watcher, string):
    for peer in (actor, watcher):
        peer.wait(lambda: any(m[0] == 92 for m in peer.mobs.values()) and
                  any(m[0] == 96 and m[2][12][0] < 0 for m in peer.mobs.values()))
        peer.wait(lambda: len([v for v in peer.drops.values() if v[0][0] == 40]) == 5)
    cow = next(eid for eid, m in actor.mobs.items() if m[0] == 92)
    calf = next(eid for eid, m in actor.mobs.items() if m[0] == 96)
    assert cow in watcher.mobs and calf in watcher.mobs
    assert actor.mobs[cow][2][12][0] == 0
    actor.select(325)
    actor.wait(lambda: actor.slots.get((0,36)) == (325,1,0))
    actor.send(bytes([3]) + string("/gamemode QA 0"))
    actor.wait(lambda: actor.mode == 0)
    x,y,z = actor.mobs[cow][1]
    actor.move(x/32-1.5,y/32,z/32)
    actor.send(bytes([7]) + struct.pack(">iiB",actor.entity,cow,0))
    actor.wait(lambda: actor.slots.get((0,36)) == (335,1,0))
    print("Both original players reopened the cow, mooshroom calf and five mushrooms; cow supplied milk", flush=True)
