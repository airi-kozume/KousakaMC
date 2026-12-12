"""Observe wolf ownership, sitting and bone consumption on the original server."""
from concurrent.futures import ThreadPoolExecutor
from contextlib import closing
import json
import struct
import time


def resume_family(port, actor):
    with closing(type(actor)(port, "Watcher")) as watcher:
        peers = (actor, watcher)
        for peer in peers:
            peer.wait(lambda: peer.position is not None)
            peer.pump(.5)
        wolves = {eid: m for eid, m in actor.mobs.items() if m[0] == 95}
        assert len(wolves) in (2, 3)
        parents = {eid for eid, m in wolves.items() if m[2][12][0] >= 0}
        assert len(parents) == 2
        if len(wolves) == 2:
            actor.send(bytes([16]) + struct.pack(">h", 1))
            for eid in parents:
                px, py, pz = actor.mobs[eid][1]
                actor.move(px/32-1.5, py/32, pz/32)
                actor.send(bytes([7]) + struct.pack(">iiB", actor.entity, eid, 0))
        for peer in peers:
            peer.wait(lambda: any(m[0] == 95 and m[2][12][0] < 0 for m in peer.mobs.values()), seconds=15)
            print("Resumed wolf births", peer.mobs, flush=True)
            pup_id = next(eid for eid,m in peer.mobs.items() if m[0] == 95 and m[2][12][0] < 0)
            peer.wait(lambda: peer.mobs[pup_id][2][18][0] == 8 and peer.mobs[pup_id][2][16][0] == 4)
            family = {eid: m for eid, m in peer.mobs.items() if m[0] == 95}
            assert len(family) == 3
            assert all(m[2][17] == "Keeper" for m in family.values())
            pup, = [m for m in family.values() if m[2][12][0] < 0]
            assert pup[2][18][0] == 8 and pup[2][16][0] == 4
            for eid in parents:
                peer.wait(lambda: peer.mobs[eid][2][12][0] > 0)
        print("Both original players resumed the Kousaka wolf family; initial wolves", len(wolves), flush=True)


def breed(port, actor, string, trial):
    """Tame and feed two wolves through player packets, then inspect both views."""
    with closing(type(actor)(port, "Watcher")) as watcher:
        peers = (actor, watcher)
        for peer in peers:
            peer.wait(lambda: peer.position is not None)
        actor.send(bytes([3]) + string("/tp Watcher QA"))
        watcher.wait(lambda: len(watcher.corrections) > 1)
        x, z = actor.position
        actor.move(x+.5, 4., z+.5)
        watcher.move(x+.5, 4., z+3.5)
        parents = []
        owners = []

        def use(peer, eid):
            px, py, pz = peer.mobs[eid][1]
            peer.move(px/32-1.5, py/32, pz/32)
            peer.send(bytes([7]) + struct.pack(">iiB", peer.entity, eid, 0))

        for index in range(2):
            old = set(actor.mobs)
            actor.select(383, damage=95)
            actor.use((x+2+2*index, 3, z), 1, 383, damage=95)
            actor.wait(lambda: any(e not in old and m[0] == 95 for e, m in actor.mobs.items()))
            eid = next(e for e, m in actor.mobs.items() if e not in old and m[0] == 95)
            watcher.wait(lambda: eid in watcher.mobs)
            owner = watcher if index == 1 and trial == "different-owners" else actor
            owners.append(owner)
            owner.select(352, count=64)
            for attempt in range(64):
                for peer in peers:
                    peer.status.pop(eid, None)
                use(owner, eid)
                for peer in peers:
                    peer.wait(lambda: eid in peer.status)
                assert actor.status[eid] == watcher.status[eid]
                if owner.status[eid] == 7:
                    break
            else:
                raise AssertionError("No tame wolf after 64 bone attempts")
            for peer in peers:
                peer.wait(lambda: peer.mobs[eid][2][17] != "")
            parents.append(eid)

        # Empty-hand commands leave the selected controls sitting.
        for index, (eid, owner) in enumerate(zip(parents, owners)):
            if trial == "both-sitting" or trial == "one-sitting" and index == 1:
                continue
            owner.send(bytes([16]) + struct.pack(">h", 1))
            use(owner, eid)
            for peer in peers:
                peer.wait(lambda: peer.mobs[eid][2][16][0] == 4)
        actor.select(319, count=5)
        actor.send(bytes([16]) + struct.pack(">h", 0))
        actor.wait(lambda: actor.slots.get((0, 36)) == (319, 5, 0))
        actor.send(bytes([3]) + string("/gamemode QA 0"))
        actor.wait(lambda: actor.mode == 0)
        began = time.monotonic()
        for eid in parents:
            use(actor, eid)
        actor.wait(lambda: actor.slots.get((0, 36)) == (319, 3, 0))
        actor.send(bytes([16]) + struct.pack(">h", 1))
        with ThreadPoolExecutor(max_workers=2) as pool:
            list(pool.map(lambda peer: peer.pump(8), peers))
        views = [{eid: m for eid, m in peer.mobs.items() if m[0] == 95} for peer in peers]
        print("WOLF FAMILY", json.dumps(dict(trial=trial, elapsed=time.monotonic()-began,
              parents=parents, views=views, meat=actor.slots.get((0, 36)))), flush=True)
        assert views[0].keys() == views[1].keys()
        blocked = trial in ("one-sitting", "both-sitting")
        assert len(views[0]) == (2 if blocked else 3)
        for eid in views[0]:
            assert views[0][eid][2][17] == views[1][eid][2][17]
            for view in views:
                fields = view[eid][2]
                if eid in parents:
                    assert fields[12][0] == 0 if blocked else 5700 < fields[12][0] <= 6000
                else:
                    assert -24000 <= fields[12][0] < -23700
                    assert fields[16][0] == 4 and fields[18][0] == 8
                    assert fields[17] in {view[p][2][17] for p in parents}


def resume(port, actor):
    with closing(type(actor)(port,"Watcher")) as watcher:
        for peer in (actor,watcher):
            peer.wait(lambda:peer.position is not None)
            peer.wait(lambda:any(m[0]==95 and m[2].get(17)=="Keeper" for m in peer.mobs.values()))
        eid=next(e for e,m in actor.mobs.items() if m[0]==95 and m[2].get(17)=="Keeper")
        print("Imported wolf spawn",actor.mobs[eid],watcher.mobs[eid],flush=True)
        for peer in (actor,watcher):
            peer.wait(lambda:peer.mobs[eid][2][16][0]==5 and peer.mobs[eid][2][18][0]==20)
        assert all(p.mobs[eid][2][16][0]==5 and p.mobs[eid][2][18][0]==20 for p in (actor,watcher))
        watcher.send(bytes([7])+struct.pack(">iiB",watcher.entity,eid,0))
        with ThreadPoolExecutor(max_workers=2) as pool:
            list(pool.map(lambda p:p.pump(.3),[actor,watcher]))
        assert all(p.mobs[eid][2][16][0]==5 for p in (actor,watcher))
        for flags in (4,5):
            actor.send(bytes([7])+struct.pack(">iiB",actor.entity,eid,0))
            for peer in (actor,watcher):peer.wait(lambda:peer.mobs[eid][2][16][0]==flags)
        print("Both original players reopened the Kousaka wolf and only its owner could toggle sitting",flush=True)


def sample(port, actor, count):
    with closing(type(actor)(port, "Watcher")) as watcher:
        for peer in (actor,watcher):
            peer.wait(lambda:peer.position is not None)
        x,z=actor.position
        trials=[]
        for index in range(count):
            row,col=divmod(index,10)
            col=9-col if row%2 else col
            px,pz=x+col*3,z+row*3
            actor.move(px+.5,4.,pz+.5)
            old=set(actor.mobs)
            actor.select(383,damage=95)
            actor.use((px+2,3,pz),1,383,damage=95)
            actor.wait(lambda:any(e not in old and m[0] == 95 for e,m in actor.mobs.items()))
            eid=next(e for e,m in actor.mobs.items() if e not in old and m[0] == 95)
            watcher.wait(lambda:eid in watcher.mobs)
            actor.select(352,count=64)
            for attempt in range(1,65):
                for peer in (actor,watcher):peer.status.pop(eid,None)
                actor.send(bytes([7])+struct.pack(">iiB",actor.entity,eid,0))
                for peer in (actor,watcher):peer.wait(lambda:eid in peer.status)
                assert actor.status[eid] == watcher.status[eid]
                if actor.status[eid] == 7:break
                assert actor.status[eid] == 6
            else:raise AssertionError("64 failed bones in one trial")
            trials.append(attempt)
            print("Sample",index+1,attempt,flush=True)
        print("TAMING",json.dumps(dict(attempts=trials,total=sum(trials),successes=count,rate=count/sum(trials))),flush=True)


def follow_owner(actor, watcher, eid, use, follow, gap):
    px, py, pz = watcher.mobs[eid][1]
    peers = actor, watcher
    wx, wz = px//32, pz//32
    actor.move(wx-1.5, 4., wz+.5)
    if follow == "wall":
        actor.select(1, slot=37, count=64)
        actor.wait(lambda: actor.slots.get((0,37)) == (1,64,0))
        for dz in (-1,0,1):
            for y in (3,4):
                actor.use((wx-3,y,wz+dz),1,1)
                actor.wait(lambda: actor.changes.get((wx-3,y+1,wz+dz)) == (1,0))
    if follow == "obstructed":
        # Cover the first landing cell before the pet is told to stand.
        actor.select(1, slot=37, count=64)
        actor.wait(lambda: actor.slots.get((0,37)) == (1,64,0))
        for d in range(4,int(gap)+1,4):
            actor.move(wx-d+.5,4.,wz+.5)
        actor.move(px/32-gap,4.,pz/32)
        tile = (int((px/32-gap)//1)-2,3,wz-2)
        actor.use(tile,1,1)
        actor.wait(lambda: actor.changes.get((tile[0],4,tile[2])) == (1,0))
        for d in reversed(range(4,int(gap)+1,4)):
            actor.move(wx-d+.5,4.,wz+.5)
        actor.move(wx-1.5,4.,wz+.5)
    if follow in ("blocked","obstructed"):
        actor.select(1, slot=37, count=64)
        actor.wait(lambda: actor.slots.get((0,37)) == (1,64,0))
        # The fish approach can leave a cat straddling two block cells.
        xs = range((px-10)//32-wx, (px+10)//32-wx+1)
        zs = range((pz-10)//32-wz, (pz+10)//32-wz+1)
        actor.move(wx+xs.start-1.5,4.,wz+.5)
        walls = [(dx,dz) for dx in xs for dz in (zs.start-1,zs.stop)]
        walls += [(dx,dz) for dx in (xs.stop,xs.start-1) for dz in zs]
        for dx,dz in walls:
            for y in (3,4):
                actor.use((wx+dx,y,wz+dz),1,1)
                actor.wait(lambda: actor.changes.get((wx+dx,y+1,wz+dz)) == (1,0))
    actor.send(bytes([16])+struct.pack(">h",2))
    if follow != "seated":
        use(actor)
        for peer in peers:
            peer.wait(lambda: peer.mobs[eid][2][16][0] == 4)
    for peer in peers:
        peer.trace_entity = eid
        peer.movement_samples.clear()
    start = time.monotonic()
    if follow == "wall":
        actor.move(wx-1.5,4.,wz+3.5)
        actor.move(wx-4.5,4.,wz+3.5)
    for d in range(5,int(gap),4):
        actor.move(px/32-d,4.,pz/32)
    actor.move(px/32-gap,4.,pz/32)
    with ThreadPoolExecutor(max_workers=2) as pool:
        list(pool.map(lambda p:p.pump(5 if follow == "wall" else 3), peers))
    for peer in peers:
        trace = [(round(t-start,2),op,((xx-px)/32,(yy-py)/32,(zz-pz)/32)) for t,op,(xx,yy,zz) in peer.movement_samples]
        print("Follow", follow, gap, (px,py,pz), peer.mobs[eid][1], trace, flush=True)
        jumps = [pos for _,op,pos in peer.movement_samples if op == 34]
        if follow == "wall":
            assert not jumps and peer.mobs[eid][1][0] < (wx-3)*32
            crossing = [z for _,_,(x,_,z) in peer.movement_samples if (wx-3)*32 <= x < (wx-2)*32]
            assert crossing and all(z < (wz-1)*32 or z >= (wz+2)*32 for z in crossing), crossing
        elif follow == "seated" or (follow != "open" and gap < 12):
            assert not jumps
        elif follow != "open" or gap > 16:
            first_x = int((px/32-gap)//1)-2
            first_z = wz-2 + int(follow == "obstructed")
            assert jumps and jumps[0][1] == 128 and abs(jumps[0][0] - (first_x*32+16)) <= 1 and abs(jumps[0][2] - (first_z*32+16)) <= 1, jumps
        else:
            assert not jumps and peer.mobs[eid][1][0] < px-32


def wolf(port, actor, string, creative, healing=False, angry=False, food=None, feeder="owner", defense=None, follow=None, gap=14.):
    with closing(type(actor)(port, "Watcher")) as watcher:
        for peer in (actor, watcher):
            peer.wait(lambda: peer.position is not None)
        actor.send(bytes([3])+string("/tp Watcher QA"))
        watcher.wait(lambda: len(watcher.corrections) > 1)
        x,z=actor.position
        actor.move(x+.5,4.,z+.5)
        watcher.move(x+.5,4.,z+(1.5 if defense and defense.endswith("pig") else 3.5))
        if defense and defense.endswith("pig"):
            actor.select(1,count=64)
            for dx in range(-1,6):
                for dz in range(-2,3):
                    if dx in (-1,5) or abs(dz) == 2:
                        actor.move(x+min(max(dx,0),4)+.5,4.,z+.5)
                        for y in (3,4):
                            actor.use((x+dx,y,z+dz),1,1)
            actor.wait(lambda: actor.changes.get((x+5,5,z+2)) == (1,0))
            actor.move(x+.5,4.,z+.5)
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

        if angry:
            for peer in (actor,watcher):
                peer.wait(lambda:peer.mobs[eid][2][18] == (8,))
            print("Both peers saw the wild wolf health update to 8", flush=True)
            actor.send(bytes([7])+struct.pack(">iiB",actor.entity,eid,1))
            for peer in (actor,watcher):
                peer.wait(lambda:peer.mobs[eid][2][16][0] & 2)
                peer.status.pop(eid,None)
            for _ in range(3):
                use(actor)
                with ThreadPoolExecutor(max_workers=2) as pool:
                    list(pool.map(lambda p:p.pump(.25),[actor,watcher]))
            assert actor.slots.get((0,36)) == (352,64,0)
            assert all(p.mobs[eid][2][17] == "" and p.mobs[eid][2][16][0] & 2
                       and p.status.get(eid) not in (6,7) for p in (actor,watcher))
            assert all(p.mobs[eid][2][18] == (7,) for p in (actor,watcher))
            print("Both peers saw health 7 after the hit", flush=True)
            print("Angry wolf rejected three bone uses without consumption or tame statuses",flush=True)
            return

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
        if follow:
            return follow_owner(actor,watcher,eid,use,follow,gap)
        watcher.move(px/32,py/32,pz/32+1.5)
        if defense:
            peers = actor, watcher
            if not defense.startswith("seated"):
                use(actor)
                for peer in peers:
                    peer.wait(lambda: peer.mobs[eid][2][16][0] == 4)
            species = {"pig":90, "zombie":54, "spider":52, "skeleton":51}.get(defense.removeprefix("seated-").removeprefix("arrow-"))
            if species:
                actor.send(bytes([3])+string("/op Watcher"))
                actor.send(bytes([3])+string("/time set 15500"))
                actor.wait(lambda: 15500 <= actor.time < 16000)
                time.sleep(3.5)
                for peer in peers:
                    peer.status_events = []
                if defense.endswith("arrow-pig"):
                    from reference_archery import draw
                    actor.send(bytes([3])+string("/gamemode QA 1"))
                    actor.wait(lambda: actor.mode == 1)
                    actor.send(bytes([16])+struct.pack(">h",0))
                    actor.select(261)
                    actor.select(262,37,count=2)
                    actor.wait(lambda: actor.slots.get((0,37)) == (262,2,0))
                    actor.send(bytes([3])+string("/gamemode QA 0"))
                    actor.wait(lambda: actor.mode == 0)
                    actor.move(x+3.5,4.,z-.5)
                    watcher.move(x+.5,4.,z+.5)
                base = x+3 if species == 90 else x-1
                start = (base*32+16, 128, z*32+16)
                watcher.select(383, damage=species)
                watcher.wait(lambda: watcher.slots.get((0,36)) == (383,1,species))
                watcher.use((base,3,z), 1, 383, species)
                actor.wait(lambda: any(m[:2] == (species, start) for m in actor.mobs.values()))
                enemy = next(i for i, m in actor.mobs.items() if m[:2] == (species, start))
                watcher.wait(lambda: enemy in watcher.mobs)
                if species == 90:
                    if defense.endswith("arrow-pig"):
                        draw(actor,.35,43)
                    else:
                        actor.send(bytes([7])+struct.pack(">iiB",actor.entity,enemy,1))
                    def observe_hunt(peer):
                        peer.wait(lambda: peer.status.get(enemy) == 2)
                        if defense == "pig":
                            peer.wait(lambda: sum(i == enemy and s == 2 for _,i,s in peer.status_events) >= 2, seconds=12)
                        else:
                            peer.pump(5)
                    with ThreadPoolExecutor(max_workers=2) as pool:
                        list(pool.map(observe_hunt, peers))
                    for peer in peers:
                        print("Hunt", defense, enemy, peer.mobs[eid], peer.status_events, flush=True)
                        hits = [s for _, i, s in peer.status_events if i == enemy]
                        assert hits.count(2) >= 2 if defense == "pig" else hits == [2]
                    return
                actor.wait(lambda: actor.health and actor.health[0] < 20, seconds=15)
                def observe_defense(peer):
                    peer.wait(lambda: peer.mobs[eid][2][16][0] == 4)
                    peer.wait(lambda: any(i == enemy and status == 2 for _, i, status in peer.status_events), seconds=10)
                with ThreadPoolExecutor(max_workers=2) as pool:
                    list(pool.map(observe_defense, peers))
                for peer in peers:
                    print("Wolf response", defense, peer.entity, peer.health_events, peer.mobs[eid], peer.status_events, enemy, flush=True)
                    assert peer.mobs[eid][2][16][0] == 4
                    assert peer.mobs[eid][2][17] == "QA"
                    events = [(i, s) for _, i, s in peer.status_events]
                    assert events.index((actor.entity, 2)) < events.index((enemy, 2))
                return
            attacker, victim = peers if defense.endswith("assist") else (watcher, actor)
            if "arrow" in defense:
                from reference_archery import draw
                if attacker is actor:
                    actor.send(bytes([3])+string("/gamemode QA 1"))
                    actor.wait(lambda: actor.mode == 1)
                    actor.send(bytes([16])+struct.pack(">h",0))
                attacker.select(261)
                attacker.select(262,37,count=2)
                attacker.wait(lambda: attacker.slots.get((0,37)) == (262,2,0))
                if attacker is actor:
                    actor.send(bytes([3])+string("/gamemode QA 0"))
                    actor.wait(lambda: actor.mode == 0)
                actor.send(bytes([3])+string("/gamemode Watcher 0"))
                watcher.wait(lambda: watcher.mode == 0)
                attacker.move(px/32-2,4.,pz/32-2)
                victim.move(px/32-2,4.,pz/32+2)
                time.sleep(3.5)
                draw(attacker,.45)
                victim.wait(lambda: victim.health and victim.health[0] < 20)
                with ThreadPoolExecutor(max_workers=2) as pool:
                    list(pool.map(lambda p:p.pump(3), peers))
                for peer in peers:
                    print("Archers", defense, peer.entity, peer.health_events, peer.mobs[eid], peer.status,flush=True)
                    flags = peer.mobs[eid][2][16][0]
                    if attacker is actor:
                        assert flags == (5 if defense.startswith("seated") else 4)
                        assert len([hp for _,hp in watcher.health_events if hp < 20]) == 1
                    else:
                        assert flags == 6
                        assert any(hp == 16 for _,hp in watcher.health_events)
                        assert peer.status[watcher.entity] == 2
                return
            actor.send(bytes([3])+string("/gamemode Watcher 0"))
            watcher.wait(lambda: watcher.mode == 0)
            time.sleep(3.5)
            attacker.send(bytes([7])+struct.pack(">iiB",attacker.entity,victim.entity,1))
            victim.wait(lambda: victim.health and victim.health[0] < 20)
            with ThreadPoolExecutor(max_workers=2) as pool:
                list(pool.map(lambda p:p.pump(3), peers))
            for peer in peers:
                print("Defense", defense, peer.entity, peer.health_events, peer.mobs[eid], peer.status, flush=True)
            seated = defense == "seated-assist"
            for peer in peers:
                assert peer.mobs[eid][2][16][0] == (7 if seated else 6)
                assert peer.mobs[eid][2][17] == "QA"
            health = [hp for _, hp in watcher.health_events]
            if seated:
                assert min(health) == 19
            else:
                assert 16 in health and 12 in health
                assert actor.status[watcher.entity] == 2
            watcher.close()
            actor.pump(2)
            assert actor.mobs[eid][2][16][0] & 1 == int(defense.startswith("seated"))
            print("After departure", actor.mobs[eid], flush=True)
            return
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
        if healing or food is not None:
            if not creative:
                actor.send(bytes([3])+string("/gamemode QA 1"))
                actor.wait(lambda:actor.mode == 1)
            actor.select(267)
            meal_item=319 if food is None else food
            actor.select(meal_item,slot=37,count=3)
            actor.send(bytes([16])+struct.pack(">h",0))
            actor.wait(lambda:actor.slots.get((0,37)) == (meal_item,3,0))
            if not creative:
                actor.send(bytes([3])+string("/gamemode QA 0"))
                actor.wait(lambda:actor.mode == 0)
            actor.send(bytes([7])+struct.pack(">iiB",actor.entity,eid,1))
            for peer in (actor,watcher):
                peer.wait(lambda:peer.mobs[eid][2][18][0] < 20)
            print("Wounded by owner",actor.mobs[eid],watcher.mobs[eid],flush=True)
            assert all(p.mobs[eid][2][18][0] == 14 and not p.mobs[eid][2][16][0] & 1 for p in (actor,watcher))
            if food is not None:
                actor.pump(.7)
                px,py,pz=actor.mobs[eid][1]
                actor.move(px/32-1.5,4.,pz/32)
                actor.send(bytes([7])+struct.pack(">iiB",actor.entity,eid,1))
                for peer in (actor,watcher):
                    peer.wait(lambda:peer.mobs[eid][2][18][0] < 14)
                assert all(p.mobs[eid][2][18][0] == 8 for p in (actor,watcher))
                actor.send(bytes([16])+struct.pack(">h",1))
                giver=actor
                slot=37
                if feeder == "watcher":
                    watcher.select(meal_item,count=3)
                    watcher.wait(lambda:watcher.slots.get((0,36)) == (meal_item,3,0))
                    actor.send(bytes([3])+string("/gamemode Watcher 0"))
                    watcher.wait(lambda:watcher.mode == 0)
                    px,py,pz=watcher.mobs[eid][1]
                    watcher.move(px/32,4.,pz/32+1.5)
                    giver=watcher
                    slot=36
                use(giver)
                with ThreadPoolExecutor(max_workers=2) as pool:
                    list(pool.map(lambda p:p.pump(.5),[actor,watcher]))
                print("FOOD",json.dumps(dict(item=food,feeder=feeder,health=[p.mobs[eid][2][18][0] for p in (actor,watcher)],
                                           flags=[p.mobs[eid][2][16][0] for p in (actor,watcher)],
                                           stack=giver.slots.get((0,slot)))),flush=True)
                gain={319:3,320:8,363:3,364:8,365:2,366:6,367:4}.get(food,0)
                assert all(p.mobs[eid][2][18][0] == 8+gain and p.mobs[eid][2][17] == "QA" for p in (actor,watcher))
                assert giver.slots.get((0,slot)) == (food,2 if gain else 3,0)
                return
            actor.send(bytes([16])+struct.pack(">h",1))
            for meal in range(2):
                old=actor.mobs[eid][2][18][0]
                px,py,pz=actor.mobs[eid][1]
                actor.move(px/32-1.,py/32,pz/32)
                use(actor)
                for peer in (actor,watcher):
                    peer.wait(lambda:peer.mobs[eid][2][18][0] > old)
                    peer.pump(.1)
                print("Fed raw pork",old,actor.mobs[eid][2],watcher.mobs[eid][2],actor.slots.get((0,37)),flush=True)
                assert all(p.mobs[eid][2][18][0] == old+3 for p in (actor,watcher))
                assert actor.slots.get((0,37)) == (319,3 if creative else 2-meal,0)
            use(actor)
            with ThreadPoolExecutor(max_workers=2) as pool:
                list(pool.map(lambda p:p.pump(.5),[actor,watcher]))
            print("Fed at full health",actor.mobs[eid][2],watcher.mobs[eid][2],actor.slots.get((0,37)),flush=True)
            assert actor.slots.get((0,37)) == ((319,3,0) if creative else None)


def ocelot(port, actor, string, creative, follow=None, gap=14.):
    """Wait for a wild ocelot to approach a stationary player with raw fish."""
    with closing(type(actor)(port, "Watcher")) as watcher:
        peers = (actor, watcher)
        for peer in peers:
            peer.wait(lambda: peer.position is not None)
        actor.send(bytes([3]) + string("/tp Watcher QA"))
        watcher.wait(lambda: len(watcher.corrections) > 1)
        x, z = actor.position
        actor.move(x+.5, 4., z+.5)
        watcher.move(x-4.5, 4., z+.5)
        actor.select(349, slot=37, count=64)
        actor.wait(lambda: actor.slots.get((0,37)) == (349,64,0))
        actor.select(383, damage=98)
        actor.use((x+4, 3, z), 1, 383, damage=98)
        actor.send(bytes([16]) + struct.pack(">h", 1))
        if not creative:
            actor.send(bytes([3]) + string("/gamemode QA 0"))
            actor.wait(lambda: actor.mode == 0)
        actor.wait(lambda: any(m[0] == 98 for m in actor.mobs.values()))
        eid = next(e for e,m in actor.mobs.items() if m[0] == 98)
        watcher.wait(lambda: eid in watcher.mobs)

        def use(peer):
            peer.send(bytes([7]) + struct.pack(">iiB", peer.entity, eid, 0))

        def distance():
            px, _, pz = actor.mobs[eid][1]
            return ((px/32-x-.5)**2 + (pz/32-z-.5)**2)**.5

        print("Wild", actor.mobs[eid], distance(), "creative", creative, flush=True)
        use(actor)
        actor.pump(.2)
        print("Far use", actor.slots.get((0,37)), actor.status.get(eid), distance(), flush=True)
        assert actor.slots[0,37] == (349,64,0) and eid not in actor.status
        actor.wait(lambda: distance() < 2.8, seconds=20)
        for attempt in range(1, 65):
            for peer in peers:
                peer.status.pop(eid, None)
            use(actor)
            for peer in peers:
                peer.wait(lambda: eid in peer.status, seconds=3)
            print("Fish", attempt, distance(), actor.status[eid], watcher.status[eid], flush=True)
            assert actor.status[eid] == watcher.status[eid]
            if actor.status[eid] == 7:
                break
            assert actor.status[eid] == 6
        else:
            raise AssertionError("No cat after 64 fish")
        for peer in peers:
            peer.wait(lambda: peer.mobs[eid][2][17] == "QA")
            peer.pump(.3)
        print("Tamed", actor.mobs[eid], watcher.mobs[eid], actor.slots.get((0,37)), flush=True)
        assert actor.slots.get((0,37)) == (349, 64-attempt, 0)
        coat = actor.mobs[eid][2][18][0]
        assert coat in (1, 2, 3)
        for peer in peers:
            assert peer.mobs[eid][2][16][0] == 5 and peer.mobs[eid][2][18][0] == coat
        if follow:
            return follow_owner(actor,watcher,eid,use,follow,gap)
        px, py, pz = watcher.mobs[eid][1]
        watcher.move(px/32, py/32, pz/32+1.5)
        use(watcher)
        for peer in peers:
            peer.pump(.3)
            assert peer.mobs[eid][2][16][0] == 5
        actor.send(bytes([16]) + struct.pack(">h", 2))
        for _ in range(2):
            before = actor.mobs[eid][2][16][0]
            use(actor)
            for peer in peers:
                peer.wait(lambda: peer.mobs[eid][2][16][0] != before, seconds=3)
            print("Command", actor.mobs[eid], watcher.mobs[eid], flush=True)
        actor.send(bytes([16]) + struct.pack(">h", 1))
        use(actor)
        actor.pump(.5)
        print("Owned fish", actor.mobs[eid], actor.slots.get((0,37)), flush=True)
        assert actor.slots[0,37] == (349, 64-attempt-int(not creative), 0)
        assert actor.mobs[eid][2][16][0] == 5


def cats(port, actor, string, trial, mixed=False):
    """Breed two cats tamed by stationary players, varying sitting commands."""
    with closing(type(actor)(port, "Watcher")) as watcher:
        peers = (actor, watcher)
        for peer in peers:
            peer.wait(lambda: peer.position is not None)
        actor.send(bytes([3]) + string("/tp Watcher QA"))
        watcher.wait(lambda: len(watcher.corrections) > 1)
        x, z = actor.position
        actor.move(x+.5, 4., z+.5)
        watcher.move(x-4.5, 4., z+.5)
        parents = []

        def use(eid, player=actor):
            player.send(bytes([7]) + struct.pack(">iiB", player.entity, eid, 0))

        actor.select(349, slot=37, count=64)
        actor.wait(lambda: actor.slots.get((0,37)) == (349,64,0))
        for dz in (-1, 1):
            owner = watcher if mixed and parents else actor
            if owner is watcher:
                watcher.move(x+.5, 4., z+1.5)
                actor.move(x-1., 4., z+.5)
                watcher.select(349, slot=37, count=64)
                watcher.wait(lambda: watcher.slots.get((0,37)) == (349,64,0))
                watcher.send(bytes([16]) + struct.pack(">h", 1))
            previous = set(actor.mobs)
            actor.send(bytes([16]) + struct.pack(">h", 0))
            actor.select(383, damage=98)
            actor.use((x+4, 3, z+dz), 1, 383, damage=98)
            owner.send(bytes([16]) + struct.pack(">h", 1))
            actor.wait(lambda: any(e not in previous and m[0] == 98 for e,m in actor.mobs.items()))
            eid = next(e for e,m in actor.mobs.items() if e not in previous and m[0] == 98)
            watcher.wait(lambda: eid in watcher.mobs)
            def close():
                px, _, pz = actor.mobs[eid][1]
                return (px/32-x-.5)**2 + (pz/32-z-(1.5 if owner is watcher else .5))**2 < 2.8**2
            actor.wait(close, seconds=20)
            for _ in range(32):
                for peer in peers:
                    peer.status.pop(eid, None)
                use(eid, owner)
                for peer in peers:
                    peer.wait(lambda: eid in peer.status)
                assert actor.status[eid] == watcher.status[eid]
                if actor.status[eid] == 7:
                    break
            for peer in peers:
                peer.wait(lambda: peer.mobs[eid][2][17] == ("Watcher" if owner is watcher else "QA") and peer.mobs[eid][2][16][0] == 5)
            parents.append(eid)
        print("Parents", [actor.mobs[e] for e in parents], flush=True)
        actor.move(x+.5, 4., z+.5)
        actor.send(bytes([16]) + struct.pack(">h", 2))
        watcher.send(bytes([16]) + struct.pack(">h", 2))
        standing = {"standing": parents, "one-sitting": parents[:1],
                    "first-sitting": parents[1:], "both-sitting": []}[trial]
        for eid in standing:
            use(eid, watcher if mixed and eid == parents[1] else actor)
            for peer in peers:
                peer.wait(lambda: peer.mobs[eid][2][16][0] == 4)
        actor.send(bytes([16]) + struct.pack(">h", 1))
        actor.send(bytes([3]) + string("/gamemode QA 0"))
        actor.wait(lambda: actor.mode == 0)
        count = actor.slots[0,37][1]
        for eid in parents:
            use(eid)
        actor.wait(lambda: actor.slots[0,37][1] == count-2)
        actor.send(bytes([16]) + struct.pack(">h", 2))
        with ThreadPoolExecutor(max_workers=2) as pool:
            list(pool.map(lambda peer: peer.pump(7), peers))
        views = [{e:m for e,m in peer.mobs.items() if m[0] == 98 and m[2][17]} for peer in peers]
        print("CAT FAMILY", trial, json.dumps(views), flush=True)
        assert views[0].keys() == views[1].keys()
        for view in views:
            assert len(view) == (3 if standing else 2)
            for eid in parents:
                fields = view[eid][2]
                assert fields[16][0] == (4 if eid in standing else 5)
                assert (5700 < fields[12][0] <= 6000) if standing else fields[12][0] == 0
            if standing:
                kitten, = [m[2] for e,m in view.items() if e not in parents]
                assert kitten[16][0] == 4
                assert -24000 <= kitten[12][0] < -23700
                assert (kitten[17], kitten[18][0]) in {(view[e][2][17], view[e][2][18][0]) for e in standing}


def resume_cats(port, actor):
    """Reopen the mixed-coat family exported by the Survival network trial."""
    with closing(type(actor)(port, "Watcher")) as watcher:
        for peer in (actor, watcher):
            def family():
                return {e:m[2] for e,m in peer.mobs.items() if m[0] == 98 and m[2][17] == "Keeper"}
            peer.wait(lambda: len(family()) == 3)
            peer.wait(lambda: any(f[16][0] == 5 for f in family().values()))
            print("Imported cats", family(), flush=True)
            kitten, = [f for f in family().values() if f[12][0] < 0]
            assert kitten[16][0] == 4 and kitten[18][0] == 3
            assert sorted((f[16][0],f[18][0]) for f in family().values() if f[12][0] > 0) == [(4,3),(5,1)]
        print("Both original observers reopened the mixed-coat cat family", flush=True)


def lure(port, actor, string, observer, step=None, turn=None, pen=False, return_after=None, pitch=False, steps=1, trigger=None):
    """Measure fish approach, flight in the open and feeding recovery in a pen."""
    with closing(type(actor)(port, "Watcher")) as watcher:
        peers = (actor, watcher)
        for peer in peers:
            peer.wait(lambda: peer.position is not None)
        actor.send(bytes([3]) + string("/tp Watcher QA"))
        watcher.wait(lambda: len(watcher.corrections) > 1)
        x, z = actor.position
        actor.move(x+.5, 4., z+.5)
        watcher.move(x+(2.5 if observer == "nearer" else -6.5 if trigger else -2.5), 4., z+.5)
        if pen:
            actor.select(1, count=64)
            for dx in range(0, 6):
                actor.move(x+dx+.5, 4., z+.5)
                for dz in (-1, 1):
                    for y in (3, 4):
                        actor.use((x+dx, y, z+dz), 1, 1)
            actor.move(x+3.5, 4., z+.5)
            for y in (3, 4):
                actor.use((x+5, y, z), 1, 1)
            actor.wait(lambda: actor.changes.get((x+5, 5, z)) == (1, 0))
            actor.move(x+.5, 4., z+.5)
            for y in (3, 4):
                actor.use((x-1, y, z), 1, 1)
            actor.wait(lambda: actor.changes.get((x-1, 5, z)) == (1, 0))
            actor.pump(.4)
        actor.send(b"\x0c" + struct.pack(">ffB", 0., 0., 1))
        actor.select(349, slot=37, count=64)
        actor.wait(lambda: actor.slots.get((0,37)) == (349,64,0))
        actor.select(383, damage=98)
        actor.use((x+4, 3, z), 1, 383, damage=98)
        if trigger:
            x -= 4
            actor.move(x+.5, 4., z+.5)
        actor.send(bytes([16]) + struct.pack(">h", 1))
        actor.wait(lambda: any(m[0] == 98 for m in actor.mobs.values()))
        eid = next(e for e,m in actor.mobs.items() if m[0] == 98)
        watcher.wait(lambda: eid in watcher.mobs)
        def observe(peer):
            samples=[]
            for _ in range(18 if trigger else 10):
                peer.pump(.15)
                px, _, pz = peer.mobs[eid][1]
                gap = round(((px/32-x-.5)**2 + (pz/32-z-.5)**2)**.5, 3)
                samples.append(gap)
            return samples
        if trigger:
            def separation():
                px, _, pz = actor.mobs[eid][1]
                return ((px/32-x-.5)**2 + (pz/32-z-.5)**2)**.5
            actor.wait(lambda: separation() <= trigger)
            before = separation()
            print("Trigger", trigger, before, flush=True)
        else:
            with ThreadPoolExecutor(max_workers=2) as pool:
                traces=list(pool.map(observe,peers))
            print("Ocelot distance from fish", observer, traces, flush=True)
            for trace in traces:
                assert trace[-1] > 5 if observer == "nearer" else trace[-1] < 3
        if step is not None or turn is not None:
            if step is not None:
                for i in range(steps):
                    if i:
                        time.sleep(.3)
                    x -= step
                    actor.move(x+.5, 4., z+.5)
            else:
                look = (0., turn) if pitch else (turn, 0.)
                actor.send(b"\x0c" + struct.pack(">ffB", *look, 1))
            if pen:
                delay = return_after
                start = time.monotonic()
                time.sleep(.4)
                while eid not in actor.status and time.monotonic()-start < 20:
                    if return_after is not None and time.monotonic()-start >= return_after:
                        actor.send(b"\x0c" + struct.pack(">ffB", 0., 0., 1))
                        print("Restored yaw", time.monotonic()-start, flush=True)
                        return_after = None
                    actor.send(bytes([7]) + struct.pack(">iiB", actor.entity, eid, 0))
                    actor.pump(.12)
                    print("Trial", round(time.monotonic()-start, 2), actor.mobs[eid][1], x, z, flush=True)
                elapsed = time.monotonic()-start
                if eid not in actor.status and turn is not None and turn > 5 and delay is None:
                    print("No fish accepted in 20s", flush=True)
                    assert actor.slots[0,37] == (349,64,0)
                    return
                print("First accepted fish", elapsed, actor.status.get(eid), flush=True)
                watcher.wait(lambda: eid in watcher.status, seconds=2)
                assert actor.status[eid] == watcher.status[eid] in (6, 7)
                if (step or 0) * steps > .1 or (turn or 0) > 5:
                    minimum = 9.6 if delay is not None and delay >= 6 else 4.8
                    assert elapsed >= minimum, elapsed
                else:
                    assert elapsed < 2, elapsed
                return
            with ThreadPoolExecutor(max_workers=2) as pool:
                traces = list(pool.map(observe, peers))
            print("Ocelot after input", step, turn, traces, flush=True)
            startled = (step or 0) * steps > .1 or (turn or 0) > 5
            for trace in traces:
                if trigger:
                    assert min(trace) < 3 if before + step >= 6 else max(trace) > 8, trace
                elif startled:
                    assert max(trace) > 5, trace
                else:
                    assert max(trace) < 3, trace
