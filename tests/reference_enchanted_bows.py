"""Two original protocol clients shoot a staged native bow and observe the result."""
import math
import struct
import time


def run(port, archer, string, effect, level, trial, draw, shots):
    witness = type(archer)(port, "Watcher")
    command = lambda s: archer.send(bytes([3])+string(s))
    try:
        for p in (archer,witness):
            p.wait(lambda: p.position is not None)
        command("/op Watcher")
        x,z=archer.position
        archer.move(x+.5,4.,z+.5)
        witness.move(x+(.5 if trial=="player" else 2.5),4.,z+3.5)
        witness.trace_entity=witness.entity
        archer.trace_entity=witness.entity
        if trial!="empty":
            archer.select(262,37,count=shots+1)
        if trial=="wall":
            witness.move(x+2.5,4.,z+8.5)
            witness.select(4)
            for dy in range(4,8):
                for dx in (-1,0,1):
                    spot=(x+dx,dy,z+10)
                    witness.use((spot[0],dy-1,spot[2]),1,4)
                    witness.expect({spot:(4,0)})
        for i in range(min(shots*2,9)):
            witness.select(373,36+i,count=1,damage=8229)
        command("/gamemode QA 0")
        archer.wait(lambda: archer.mode==0)
        if trial!="chicken":
            command("/gamemode Watcher 0")
            witness.wait(lambda: witness.mode==0)
        archer.wait(lambda: archer.slots.get((0,36),(0,))[0]==261)
        time.sleep(3.25)
        for shot in range(shots):
            old=set(archer.objects)
            before=witness.health[0] if witness.health else 20
            witness.hurt_motion.clear()
            witness.health_events.clear()
            tag=archer.slot_tags.get((0,36))
            yaw,pitch=0.,0. if trial=="player" else 26.
            if trial=="wall":pitch=-1.
            if trial=="chicken":
                witness.select(383,damage=93)
                witness.use((x,3,z+3),1,383,damage=93)
                archer.wait(lambda:any(row[0]==93 for row in archer.mobs.values()))
                chicken=next(i for i,row in archer.mobs.items() if row[0]==93)
                pos=archer.mobs[chicken][1]
                dx,dz=pos[0]/32-(x+.5),pos[2]/32-(z+.5)
                yaw=-math.degrees(math.atan2(dx,dz))
                pitch=math.degrees(math.atan2(5.52-(pos[1]/32+.36),math.hypot(dx,dz)))
            archer.send(bytes([12])+struct.pack(">ffB",yaw,pitch,1))
            archer.send(bytes([15])+struct.pack(">iBiBhBhh",-1,255,-1,255,261,1,shot,len(tag) if tag else -1)+(tag or b""))
            time.sleep(draw)
            archer.send(bytes([14])+struct.pack(">BiBiB",5,0,0,0,0))
            if trial=="empty":
                archer.pump(.65)
                witness.pump(.3)
                print("No ammunition",effect,level,"objects",[(i,archer.objects[i]) for i in set(archer.objects)-old],"hand",archer.slots.get((0,36)),flush=True)
                return
            archer.wait(lambda:any(i not in old and row[0]==60 for i,row in archer.objects.items()))
            eid=next(i for i,row in archer.objects.items() if i not in old and row[0]==60)
            witness.wait(lambda:eid in witness.objects)
            if trial=="player":
                witness.wait(lambda:witness.health is not None and witness.health[0]<before)
            archer.pump(.3)
            witness.pump(.25)
            print("Shot",shot,effect,level,trial,draw,"object",witness.objects[eid],"health",before,witness.health_events,
                  "motion",witness.hurt_motion,"target flags",witness.flags.get(witness.entity),"arrow flags",archer.flags.get(eid),
                  "remaining",archer.slots.get((0,37)),"hand",archer.slots.get((0,36)),flush=True)
            if trial=="chicken":
                witness.wait(lambda:any(row[0][0] in (365,366) for row in witness.drops.values()),seconds=12)
                print("Chicken meat", [v[0] for v in witness.drops.values()], "burn", [x for x in witness.flag_events if x[0]==chicken],flush=True)
            if trial in ("flight","wall"):
                witness.pump(2.5)
                print("Tracked arrow flags",[(i,flag) for i,flag in witness.flag_events if i==eid], "late fields", witness.flags.get(eid), flush=True)
            if trial=="player" and effect==50:
                witness.pump(5.8)
                print("After fire",witness.health_events,"target flags",witness.flags.get(witness.entity),flush=True)
            if trial=="player" and shot+1<shots:
                for i in range(2):
                    witness.send(bytes([16])+struct.pack(">h",2*shot+i))
                    witness.use((-1,255,-1),255,373,damage=8229)
                    time.sleep(1.8)
                witness.move(x+.5,4.,z+3.5)
                witness.wait(lambda:witness.health[0]==20)
    finally:
        witness.close()

def revisit(port,actor,string):
    other=type(actor)(port,"Watcher")
    try:
        for p in (actor,other):
            p.wait(lambda:p.corrections and any(o[0]==60 for o in p.objects.values()))
        eid=next(i for i,o in actor.objects.items() if o[0]==60)
        assert eid in other.objects
        pos=tuple(n/32 for n in actor.objects[eid][2])
        actor.send(bytes([3])+string("/gamemode QA 0"))
        actor.wait(lambda:actor.mode==0)
        actor.move(pos[0],4.,pos[2]-.65)
        for p in (actor,other):
            p.pump(2.)
            assert eid not in p.taken and eid not in p.destroyed
        assert all(not s or s[0]!=262 for s in actor.slots.values())
        print("Original restored arrow, Survival pickup",eid in actor.taken,"at",pos,"fire metadata",actor.flags.get(eid),other.flags.get(eid),flush=True)
    finally:
        other.close()
