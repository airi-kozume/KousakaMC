"""Observe damage and equipped armor on the original black-box server."""
import struct
import time


def trial(port, attacker, string, rounds, cause, height, tool, floating):
    if cause == "recipes":
        import reference_enchanting
        cuts = [[1,2,3,4,6],[1,3,4,5,6,7,8,9],[1,2,3,4,6,7,9],[4,6,7,9]]
        examples = [((first+i,1,0),[(material,cells)]) for material,first in [(334,298),(51,302),(265,306),(264,310),(266,314)] for i,cells in enumerate(cuts)]
        return reference_enchanting.recipes(port,attacker,examples)
    target = type(attacker)(port, "Watcher")
    command = lambda line: attacker.send(bytes([3]) + string(line))
    try:
        for peer in (attacker,target):
            peer.wait(lambda:peer.position is not None)
        x,z=attacker.position
        attacker.move(x+.5,4,z+.5)
        target.move(x+.5,4,z+2.5)
        if cause=="outfit":
            return outfit(port,attacker,target,string)
        if cause in ("dive","seabed"):
            return dive(attacker,target,string,cause,tool,floating)
        if cause=="blast":
            return blast(attacker,target,string,rounds)
        if cause=="lava":
            return lava(attacker,target,string,rounds)
        if cause=="fall":
            return landing(attacker,target,string,rounds,height)
        if cause=="arrow":attacker.select(262,37,count=rounds+1)
        for name,peer in (("QA",attacker),("Watcher",target)):
            command("/gamemode "+name+" 0")
            peer.wait(lambda:peer.mode==0)
        target.trace_entity=target.entity
        time.sleep(3.3)
        for i in range(rounds):
            target.move(x+.5,4,z+2.5)
            target.pump(.15)
            old=target.health[0]
            if cause=="melee":
                attacker.send(bytes([7])+struct.pack(">iiB",attacker.entity,target.entity,1))
            elif cause=="arrow":
                tag=attacker.slot_tags.get((0,36))
                attacker.send(bytes([12])+struct.pack(">ffB",0.,0.,1))
                attacker.send(bytes([15])+struct.pack(">iBiBhBhh",-1,255,-1,255,261,1,i,len(tag) if tag else -1)+(tag or b""))
                time.sleep(.8)
                attacker.send(bytes([14])+struct.pack(">BiBiB",5,0,0,0,0))
            target.pump(.35)
            attacker.pump(.18)
            worn={slot:target.slots.get((0,slot)) for slot in range(5,9)}
            seen={slot:attacker.equipment.get((target.entity,slot)) for slot in range(1,5)}
            print("Hit",i,cause,"health",old,target.health[0],"worn",worn,"observer",seen,flush=True)
            if target.health[0]<=0:break
            time.sleep(.16)
        if target.health[0]>0:
            attacker.close()
            time.sleep(.35)
            rejoin=type(target)(port,"QA")
            try:
                rejoin.wait(lambda:"Watcher" in rejoin.players)
                rejoin.pump(.4)
                print("Late observer", {s:rejoin.equipment.get((target.entity,s)) for s in range(1,5)},flush=True)
            finally:rejoin.close()
    finally:
        target.close()


def outfit(port, actor, target, string):
    # Original protocol-29 replies to the predicted click result.
    for slot,id in ((36,311),(37,86),(38,310)):
        target.select(id,slot,count=4 if id==86 else 1)
    target.pump(.4)
    actor.send(bytes([3])+string("/gamemode Watcher 0"))
    target.wait(lambda:target.mode==0)
    target.use((-1,255,-1),255,311)
    target.pump(.4)
    print("Air use",target.slots.get((0,36)),target.slots.get((0,6)),flush=True)
    if target.slots.get((0,36)):
        packet=bytes([102])+struct.pack(">BhBhBhbh",0,36,0,1,1,311,1,0)+struct.pack(">h",-1)
        target.send(packet)
        target.wait(lambda:(0,1) in target.acks)
        target.pump(.3)
        print("Shift",target.acks[0,1],{slot:target.slots.get((0,slot)) for slot in (6,9,36)},flush=True)
    target.click(0,37,2,(86,4,0))
    target.click(0,5,3,None)
    target.click(0,37,4,None)
    actor.pump(.45)
    print("Observer after equipping", {slot:actor.equipment.get((target.entity,slot)) for slot in range(1,5)},flush=True)
    target.close()
    time.sleep(.3)
    again=type(actor)(port,"Watcher")
    try:
        again.wait(lambda:again.position is not None)
        again.pump(.4)
        print("Rejoined with", {n:again.slots.get((0,n)) for n in (5,6,9,36,37,38)},flush=True)
    finally:again.close()


def landing(actor,target,string,rounds,height):
    command=lambda line:actor.send(bytes([3])+string(line))
    x,z=actor.position
    time.sleep(3.25)
    for i in range(rounds):
        if i:
            command("/gamemode Watcher 1")
            target.wait(lambda:target.mode==1)
        for y in range(5,height+1):
            target.move(x+.5,y,z+2.5)
            time.sleep(.06)
        command("/gamemode Watcher 0")
        target.wait(lambda:target.mode==0)
        time.sleep(.1)
        before=target.health[0]
        target.grounded=False
        for y in range(height-1,4,-1):
            target.send(bytes([11])+struct.pack(">ddddB",x+.5,y,y+1.62,z+2.5,0))
            time.sleep(.05)
        target.move(x+.5,4.,z+2.5)
        target.grounded=True
        target.pump(.5)
        print("Fall",i,"health",before,target.health[0],"armor",[(s,target.slots.get((0,s))) for s in range(5,9)],flush=True)
        if target.health[0]<=0:break


def lava(actor, target, string, rounds):
    x,z=actor.position
    actor.dig((x+2,3,z))
    actor.expect({(x+2,3,z):(0,0)})
    actor.select(10)
    actor.use((x+2,2,z),1,10)
    target.wait(lambda:target.block((x+2,3,z)) in ((10,0),(11,0)))
    actor.send(bytes([3])+string("/gamemode Watcher 0"))
    target.wait(lambda:target.mode==0)
    time.sleep(3.3)
    target.move(x+2.5,3.,z+.5)
    for step in range(3):
        target.pump(.55)
        print("Lava",step,target.health,[(s,target.slots.get((0,s))) for s in range(5,9)],flush=True)
    target.move(x+.5,4.,z+.5)
    for step in range(rounds):
        target.pump(1.)
        print("Burn",step,target.health,"flags",target.flags.get(target.entity),[(s,target.slots.get((0,s))) for s in range(5,9)],flush=True)


def blast(actor,target,string,rounds):
    x,z=actor.position
    target.move(x+3.5,4,z+6.5)
    actor.move(x+.5,6,z+2.5)
    actor.select(49)
    for dx in range(-1,2):
        for dz in range(-1,6):
            pos=(x+dx,4,z+dz)
            actor.use((pos[0],3,pos[2]),1,49)
            actor.expect({pos:(49,0)})
    actor.move(x+1.5,5,z+3.5)
    actor.send(bytes([3])+string("/gamemode Watcher 0"))
    target.wait(lambda:target.mode==0)
    for i in range(rounds):
        target.move(x+.5,5,z+.5)
        spot=(x,5,z+3)
        before=target.health[0]
        prior=len(target.explosions)
        actor.select(46)
        actor.use((x,4,z+3),1,46)
        actor.expect({spot:(46,0)})
        actor.select(259)
        actor.use(spot,1,259)
        actor.expect({spot:(0,0)})
        target.wait(lambda:len(target.explosions)>prior,seconds=8)
        target.pump(.3)
        print("Blast",i,"health",before,target.health[0],"center",target.explosions[-1][:2],
              "armor",[target.slots.get((0,s)) for s in range(5,9)],flush=True)
        if target.health[0]<=0:break


def dive(builder, diver, string, cause, tool, floating):
    x,z=builder.position
    x+=2
    builder.move(x-2.5,4,z+.5)
    diver.move(x-1.5,4,z+3.5)
    builder.select(20)
    for dx,dz in [(-1,0),(1,0),(0,1),(0,-1)]:
        for y in range(3,6):
            builder.use((x+dx,y,z+dz),1,20)
            builder.expect({(x+dx,y+1,z+dz):(20,0)})
    builder.select(9)
    for y in range(4,7):
        builder.use((x-1,y,z),5,9)
        builder.wait(lambda:(builder.block((x,y,z)) or (0,))[0] in (8,9))
    spot=(x,3,z)
    if cause=="seabed":
        builder.dig(spot)
        builder.expect({spot:(0,0)})
        builder.select(1)
        builder.use((x,2,z),1,1)
        diver.expect({spot:(1,0)})
        diver.select(tool)
    diver.move(x-1.5,8.,z+3.5)
    diver.pump(.3)
    diver.move(x+.5,8.,z+.5)
    diver.pump(.3)
    builder.send(bytes([3])+string("/gamemode Watcher 0"))
    diver.wait(lambda:diver.mode==0)
    diver.grounded=False
    for y in (7.4,6.8,6.2,5.8,5.4,5.0,4.6,4.2):
        diver.send(bytes([11])+struct.pack(">ddddB",x+.5,y,y+1.62,z+.5,0))
        time.sleep(.06)
    if floating:
        diver.send(bytes([11])+struct.pack(">ddddB",x+.5,4.5,6.12,z+.5,0))
    else:
        diver.move(x+.5,4,z+.5)
    diver.grounded=not floating
    diver.wait(lambda:diver.air_samples.get(diver.entity,300)<295)
    start=time.monotonic()
    if cause=="seabed":
        diver.changes.pop(spot,None)
        diver.send(bytes([14])+struct.pack(">BiBiB",0,*spot,1))
        diver.send(bytes([14])+struct.pack(">BiBiB",2,*spot,1))
        t=time.monotonic()
        diver.wait(lambda:diver.block(spot)==(0,0),seconds=55)
        print("Underwater stone mining",round(time.monotonic()-t,3),flush=True)
        return
    for sample in (3,8,14,20,32,48,75):
        if sample>3 and diver.health and diver.health[0]<20:break
        while time.monotonic()-start<sample:
            diver.pump(.22)
            builder.pump(.06)
        print("Dive",round(time.monotonic()-start,2),"air",diver.air_samples.get(diver.entity),
              "observer",builder.air_samples.get(diver.entity),"health",diver.health,flush=True)
    diver.move(x+.5,6.,z+.5)
    diver.pump(.3)
    print("Resurfaced",diver.air_samples.get(diver.entity),diver.health,flush=True)
