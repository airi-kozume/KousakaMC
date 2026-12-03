"""Build and operate TNT trials in a disposable 1.2.5 Minecraft world."""
import time
import struct

def run(port, actor, string, trial, cage):
    if trial=="recipes":
        from reference_enchanting import recipes
        recipes(port,actor,[((46,1,0),[(289,[1,3,5,7,9]),(12,[2,4,6,8])])])
        return
    b=type(actor)(port,"Watcher")
    try:
        for p in (actor,b):p.wait(lambda:p.position is not None)
        x,y,z=cage
        spot=(x,y,z)
        actor.move(x+.5,y,z-2.5)
        b.move(x+3.5,y,z-1.5)
        def expect(state):
            for p in (b,actor):p.expect(state)
        def place(base,face,item):
            actor.select(item)
            actor.use(base,face,item)
        if trial!="reopen":
            if trial=="flame":
                actor.select(46,37)
                actor.send(bytes([16,0,1]))
                actor.use((x,y-1,z),1,46)
            else:
                place((x,y-1,z),1,46)
            expect({spot:(46,0)})
            if trial=="flame":
                actor.send(bytes([16,0,0]))
                actor.move(x+.5,y,z-4.5)
                actor.send(bytes([12])+struct.pack(">ffB",0.,12.,1))
                actor.select(262,38)
                tag=actor.slot_tags[0,36]
                actor.send(bytes([15])+struct.pack(">iBiBhBhh",-1,255,-1,255,261,1,0,len(tag))+tag)
                time.sleep(1.15)
                actor.send(bytes([14])+struct.pack(">BiBiB",5,0,0,0,0))
                b.wait(lambda:any(o[0]==60 for o in b.objects.values()))
                b.pump(5.)
                print("Flame arrow",b.objects,"TNT block",b.block(spot),"explosions",[(p,r) for p,r,_ in b.explosions],flush=True)
                return
            if trial=="chain":
                for dx in [1,2]:
                    place((x+dx,y-1,z),1,46)
                    expect({(x+dx,y,z):(46,0)})
            if trial=="power":
                switch=(x,y,z+1)
                place((x,y-1,z+1),1,69)
                b.wait(lambda:b.block(switch)[0]==69)
                actor.select(280)
                actor.use(switch,1,280)
            else:
                if trial=="water":
                    place(spot,1,9)
                    b.wait(lambda:b.block((x,y+1,z))[0] in (8,9))
                    time.sleep(.4)
                actor.select(259)
                actor.send(bytes([3])+string("/gamemode QA 0"))
                actor.wait(lambda:actor.mode==0)
                actor.use(spot,1,259)
        b.wait(lambda:any(o[0]==50 for o in b.objects.values()))
        first=next(i for i,v in b.objects.items() if v[0]==50)
        actor.wait(lambda:first in actor.objects)
        if trial not in ("power","reopen"):
            actor.move(x+.5,y,z-11.5)
            actor.pump(.18)
            print("Igniter left the blast area, equipped",actor.slots.get((0,36)),flush=True)
        b.trace_entity=first
        print("Primed spawn",b.objects[first],"actor",actor.objects[first],flush=True)
        if trial=="save":
            b.pump(.24)
            print("Stop with live primed object",b.entity_positions[first],flush=True)
            return
        b.wait(lambda:len(b.explosions)>0,seconds=9)
        b.wait(lambda:first in b.destroyed,seconds=3)
        actor.wait(lambda:len(actor.explosions)>0,seconds=8)
        assert actor.explosions[0]==b.explosions[0]
        if trial=="chain":
            b.wait(lambda:len(b.explosions)>=3,seconds=4)
        actor.pump(.2)
        start=b.object_times[first]
        print("Elapsed",round(b.destroyed[first]-start,3),"motion",[(round(t-start,3),hex(k),v) for t,k,v in b.movement_samples],
              "explosions",[(p,r,len(c)) for p,r,c in b.explosions],"TNT objects",[(round(b.object_times[i]-start,3),o) for i,o in b.objects.items() if o[0]==50],
              "explosion times",[round(t-start,3) for t in b.explosion_times],"velocity",b.hurt_motion,"flint",actor.slots.get((0,36)),flush=True)
    finally:b.close()
