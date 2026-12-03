"""Observe damage and equipped armor on the original black-box server."""
import struct
import time


def trial(port, attacker, string, rounds, cause, height):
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
        if cause=="lava":
            return lava(attacker,target,string)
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


def lava(actor, target, string):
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
    for step in range(4):
        target.pump(1.)
        print("Burn",step,target.health,[(s,target.slots.get((0,s))) for s in range(5,9)],flush=True)
