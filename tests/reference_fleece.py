"""Two original-server players dye and shear sheep over protocol 29."""
import struct
from contextlib import closing


def resume(port, actor):
    with closing(type(actor)(port, "Watcher")) as watcher:
        def matching(peer, field, young):
            return [eid for eid, (kind, _, meta) in peer.mobs.items()
                    if kind == 91 and meta[16][0] == field and (meta[12][0] < 0) == young]

        for peer in (actor, watcher):
            peer.wait(lambda: matching(peer, 30, False) and matching(peer, 13, True))
        adult, = matching(actor, 30, False)
        lamb, = matching(actor, 13, True)
        assert matching(watcher, 30, False) == [adult] and matching(watcher, 13, True) == [lamb]
        actor.select(359)
        watcher.pump(.2)
        for eid in (adult, lamb):
            px, py, pz = actor.mobs[eid][1]
            actor.move(px / 32 - 2., py / 32, pz / 32)
            actor.send(bytes([7]) + struct.pack(">iiB", actor.entity, eid, 0))
        actor.select(351, 37, 3, 1)
        actor.send(bytes([16]) + struct.pack(">h", 1))
        actor.send(bytes([7]) + struct.pack(">iiB", actor.entity, lamb, 0))
        for peer in (actor, watcher):
            peer.wait(lambda: peer.mobs[lamb][2][16][0] == 14)
            assert peer.mobs[adult][2][16][0] == 30
            assert all(stack[0] != 35 for stack, _, _ in peer.drops.values())
        actor.wait(lambda: actor.slots.get((0,37)) == (351,2,1))
        assert actor.slots[0,36] == (359,1,0), actor.slots[0,36]
        print("Two original players reopened a shorn red adult and a green lamb. "
              "Dye recolored the lamb and neither sheep yielded wool.")


def run(port, actor, string, mode):
    with closing(type(actor)(port, "Watcher")) as watcher:
        for peer in (actor, watcher):
            peer.wait(lambda: peer.position is not None)
        actor.send(bytes([3]) + string("/tp Watcher QA"))
        watcher.wait(lambda: len(watcher.corrections) > 1)
        x, z = actor.position
        actor.move(x + .5, 4., z + .5)
        watcher.move(x + .5, 4., z + 3.5)
        actor.select(383, damage=91)
        actor.use((x + 2, 3, z), 1, 383, damage=91)
        actor.wait(lambda: any(m[0] == 91 for m in actor.mobs.values()))
        sheep = next(i for i, m in actor.mobs.items() if m[0] == 91)
        watcher.wait(lambda: sheep in watcher.mobs)
        color = actor.mobs[sheep][2][16][0] & 15
        dye = 1 if color != 14 else 4
        actor.select(351, 36, 3, dye)
        actor.select(359, 37)
        actor.select(351, 38, 3, 2)
        if mode == "survival":
            actor.send(bytes([3]) + string("/gamemode QA 0"))
            actor.wait(lambda: actor.mode == 0)
        for slot in (0, 0, 1, 1, 2):
            actor.send(bytes([16]) + struct.pack(">h", slot))
            actor.pump(.18)
            px, py, pz = actor.mobs[sheep][1]
            actor.move(px / 32 - 2., py / 32, pz / 32)
            actor.send(bytes([7]) + struct.pack(">iiB", actor.entity, sheep, 0))
            for peer in (actor, watcher):
                peer.pump(.22)
            fields = [peer.mobs[sheep][2][16][0] for peer in (actor, watcher)]
            wool = [s for s, _, _ in watcher.drops.values() if s[0] == 35]
            print(mode, "slot",slot,"initial",color,"dye",dye,"fleece",fields,
                  "inventory", [actor.slots.get((0,i)) for i in range(36,39)], "wool",wool,flush=True)
            assert fields == [15 - dye + (16 if slot in (1, 2) else 0)] * 2
            assert actor.slots[0,36] == (351,2,dye)
            if slot == 1:
                print("Sheep fixed position",actor.mobs[sheep][1],"wool launches",list(watcher.drops.values()),flush=True)
                assert actor.slots[0,37] == (359,1,1)
                assert 1 <= len(wool) <= 3 and all(row == (35,1,15-dye) for row in wool)
            if slot == 2:
                assert actor.slots[0,38] == (351,3,2)
