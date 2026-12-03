"""Black-box record insertion, ejection and native jukebox save trials."""
import struct

RECORDS = range(2256, 2267)


def jukebox(port, actor, string, trial, p):
    if trial == "recipe":
        from reference_enchanting import recipes
        recipes(port, actor, [((84, 1, 0), [(5, [1, 2, 3, 4, 6, 7, 8, 9]), (264, [5])])])
        return
    observer = type(actor)(port, "Watcher")
    try:
        if trial == "distance":
            observer.wait(lambda: observer.position is not None)
            actor.wait(lambda: actor.block(p) is not None)
            actor.select(84)
            actor.use((p[0],p[1]-1,p[2]),1,84)
            actor.expect({p:(84,0)})
            actor.select(2256)
            actor.use(p,1,2256)
            actor.expect({p:(84,1)})
            observer.pump(.6)
            print("Stationary listener",observer.corrections[-1],"jukebox",p,
                  "heard",observer.effects,flush=True)
            return
        for peer in (actor, observer):
            peer.wait(lambda: peer.block(p) is not None)
        if trial != "reopen":
            actor.select(84)
            actor.use((p[0], p[1]-1, p[2]), 1, 84)
            for peer in (actor, observer):
                peer.expect({p: (84, 0)})
            table = (p[0]-1,p[1],p[2])
            actor.select(58)
            actor.use((table[0],table[1]-1,table[2]),1,58)
            actor.expect({table:(58,0)})
            actor.select(2256, count=1)
            if trial == "survival":
                actor.send(bytes([3])+string("/gamemode QA 0"))
                actor.wait(lambda: actor.mode == 0)
            actor.use(p, 1, 2256)
            for peer in (actor, observer):
                peer.wait(lambda: peer.block(p)[1] != 0)
                peer.pump(.16)
            print("Inserted", actor.block(p), "held", actor.slots.get((0,36)),
                  "effects", actor.effects, observer.effects, flush=True)
            actor.use(table,1,2256)
            actor.wait(lambda: actor.window is not None)
            w = actor.window[0]
            actor.wait(lambda: (w,37) in actor.slots)
            print("After insertion, bench hotbar",actor.slots[w,37],flush=True)
            actor.send(bytes([101,w]))
            actor.window = None
            if trial == "late":
                later = type(actor)(port,"Late")
                try:
                    actor.send(bytes([3])+string("/tp Late QA"))
                    later.wait(lambda:later.block(p)==(84,1))
                    later.pump(.45)
                    print("Late subscriber",later.block(p),"sounds",later.effects,flush=True)
                finally:
                    later.close()
            if trial == "keep":
                return
        else:
            print("Reopened", actor.block(p), "effects on entering", actor.effects, observer.effects, flush=True)
            assert actor.block(p)[0] == 84 and actor.block(p)[1] != 0
        if trial == "break":
            observer.select(1)
            actor.dig(p)
            for peer in (actor, observer):
                peer.expect({p:(0,0)})
        else:
            observer.select(2266)
            observer.use(p,1,2266)
            for peer in (actor, observer):
                peer.expect({p:(84,0)})
        for peer in (actor, observer):
            peer.wait(lambda: any(row[0][0] in RECORDS for row in peer.drops.values()))
            peer.pump(.2)
        dropped = [{e:d for e,d in peer.drops.items() if d[0][0] in RECORDS}
                   for peer in (actor, observer)]
        print("Released", dropped, "effects", actor.effects, observer.effects,
              "spectator hand", observer.slots.get((0,36)), flush=True)
        assert dropped[0] == dropped[1] and len(dropped[0]) == 1
        if trial == "all":
            for record in RECORDS[1:]:
                old = set(observer.drops)
                actor.select(record)
                actor.use(p,1,record)
                for peer in (actor, observer):
                    peer.wait(lambda: peer.block(p)[1] != 0)
                    peer.pump(.12)
                print("Record", record, "metadata", actor.block(p)[1],
                      "sounds", actor.effects[-1:], observer.effects[-1:], flush=True)
                observer.use(p,1,2266)
                for peer in (actor, observer):
                    peer.expect({p:(84,0)})
                observer.wait(lambda: any(e not in old and a[0][0]==record for e,a in observer.drops.items()))
                print("Ejected",record,[a for e,a in observer.drops.items() if e not in old and a[0][0]==record],flush=True)
    finally:
        observer.close()


def hunt(port, actor, string, control):
    watcher = type(actor)(port, "Watcher")
    try:
        for peer in (actor, watcher):
            peer.wait(lambda: {50, 51} <= {r[0] for r in peer.mobs.values()})
        target = next(i for i,r in actor.mobs.items() if r[0] == 50)
        skeleton = next(i for i,r in actor.mobs.items() if r[0] == 51)
        old = set(watcher.drops)
        if control:
            actor.move(8.5,4.,10.5)
            actor.send(bytes([7])+struct.pack(">iiB",actor.entity,target,1))
        else:
            actor.send(bytes([3])+string("/gamemode QA 0"))
            actor.wait(lambda: actor.mode == 0)
            for peer in (actor, watcher):
                peer.wait(lambda: any(o[0] == 60 and o[1] == skeleton for o in peer.objects.values()),seconds=20)
        for peer in (actor, watcher):
            peer.wait(lambda:peer.status.get(target)==3,seconds=24)
            peer.pump(.45)
        discs = [{e:v for e,v in p.drops.items() if e not in old and v[0][0] in RECORDS}
                 for p in (actor, watcher)]
        print("Kill", "player" if control else "skeleton", "skeleton", skeleton,
              "creeper",target,"record entities",discs,flush=True)
        assert discs[0] == discs[1] and len(discs[0]) == (0 if control else 1)
    finally:
        watcher.close()
