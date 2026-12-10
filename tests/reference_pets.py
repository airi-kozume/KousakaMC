"""Observe wolf ownership, sitting and bone consumption on the original server."""
from concurrent.futures import ThreadPoolExecutor
from contextlib import closing
import json
import struct


def wolf(port, actor, string, creative):
    with closing(type(actor)(port, "Watcher")) as watcher:
        for peer in (actor, watcher):
            peer.wait(lambda: peer.position is not None)
        actor.send(bytes([3])+string("/tp Watcher QA"))
        watcher.wait(lambda: len(watcher.corrections) > 1)
        x,z=actor.position
        actor.move(x+.5,4.,z+.5)
        watcher.move(x+.5,4.,z+3.5)
        actor.select(383,damage=95)
        actor.use((x+2,3,z),1,383,damage=95)
        for peer in (actor,watcher):
            peer.wait(lambda: any(m[0] == 95 for m in peer.mobs.values()))
        eid=next(e for e,m in actor.mobs.items() if m[0] == 95)
        print("Wild wolf",json.dumps(actor.mobs[eid]),flush=True)
        actor.select(352,count=64)
        actor.wait(lambda: actor.slots.get((0,36)) == (352,64,0))
        if not creative:
            actor.send(bytes([3])+string("/gamemode QA 0"))
            actor.wait(lambda: actor.mode == 0)

        def use(peer):
            peer.send(bytes([7])+struct.pack(">iiB",peer.entity,eid,0))

        for attempts in range(1,65):
            px,py,pz=actor.mobs[eid][1]
            actor.move(px/32-1.5,py/32,pz/32)
            actor.status.pop(eid,None)
            watcher.status.pop(eid,None)
            use(actor)
            with ThreadPoolExecutor(max_workers=2) as pool:
                list(pool.map(lambda p:p.wait(lambda:eid in p.status),[actor,watcher]))
            print("Bone attempt",attempts,actor.status[eid],watcher.status[eid],flush=True)
            assert actor.status[eid] == watcher.status[eid]
            if actor.status[eid] == 7:
                break
            assert actor.status[eid] == 6
        else:
            raise AssertionError("No tame wolf after 64 bone attempts")
        for peer in (actor,watcher):
            peer.wait(lambda:peer.mobs[eid][2].get(17) == "QA")
            peer.pump(.2)
        print("Tamed",json.dumps(dict(attempts=attempts,inventory=actor.slots.get((0,36)),
                                        actor=actor.mobs[eid],observer=watcher.mobs[eid])),flush=True)
        expected=64 if creative else 64-attempts
        assert actor.slots.get((0,36)) == ((352,expected,0) if expected else None)
        actor.send(bytes([16])+struct.pack(">h",1))
        px,py,pz=watcher.mobs[eid][1]
        watcher.move(px/32,py/32,pz/32+1.5)
        before=actor.mobs[eid][2][16][0]
        use(watcher)
        with ThreadPoolExecutor(max_workers=2) as pool:
            list(pool.map(lambda p:p.pump(.5),[actor,watcher]))
        print("Stranger use",before,actor.mobs[eid][2][16][0],watcher.mobs[eid][2][16][0],flush=True)
        assert all(p.mobs[eid][2][16][0] == before for p in (actor,watcher))
        for _ in range(2):
            use(actor)
            for peer in (actor,watcher):
                peer.wait(lambda:peer.mobs[eid][2][16][0] != before)
            before=actor.mobs[eid][2][16][0]
            print("Owner toggle",before,watcher.mobs[eid][2][16][0],flush=True)
            assert watcher.mobs[eid][2][16][0] == before
