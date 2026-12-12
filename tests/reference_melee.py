"""Black-box melee trials between independent protocol-29 players."""
import struct
import time

import reference_loot
import reference_strikes


def duel(port,actor,string,rounds,effect,movement=None):
    target=type(actor)(port,"Watcher")
    command=lambda s:actor.send(bytes([3])+string(s))
    try:
        for p in (actor,target):
            p.wait(lambda:p.position is not None)
        command("/op Watcher")
        x,z=actor.position
        actor.move(x+.5,4.,z+.5)
        target.move(x+.5,4.,z+2.5)
        if movement == "ladder-fall":
            actor.move(x+2.5, 4., z+.5)
            actor.pump(.15)
        reference_strikes.prepare(target,x,z,movement)
        target.trace_entity=target.entity
        actor.trace_entity=target.entity
        command("/gamemode QA 0")
        actor.wait(lambda:actor.mode==0)
        command("/gamemode Watcher 0")
        target.wait(lambda:target.mode==0)
        for i in range(rounds):
            time.sleep(3.4)
            target.move(x+.5,4.,z+2.5)
            target.hurt_motion.clear()
            target.health_events.clear()
            target.flag_events.clear()
            if movement == "timing":
                delay = (0., .025, .05, .075, .1, .2)[i % 6]
                print("seconds since target moved",delay,flush=True)
                time.sleep(delay)
            if movement == "stronger":
                attack = bytes([7])+struct.pack(">iiB",actor.entity,target.entity,1)
                actor.send(bytes([16])+struct.pack(">h",7)+attack)
                target.wait(lambda: target.health_events and target.health_events[-1][1] == 19)
                actor.send(bytes([16])+struct.pack(">h",0)+attack)
                target.pump(.3)
                actor.pump(.1)
                print("Overlapping hits", target.health_events, target.hurt_motion, actor.hurt_motion, flush=True)
                assert [hp for _, hp in target.health_events] == [19, 13]
                for peer in (actor, target):
                    assert [kind for kind, _ in peer.hurt_motion if kind != "move"] == ["status", "velocity"]
                return
            if movement == "retry":
                reference_strikes.retry(actor,target,bytes([7])+struct.pack(">iiB",actor.entity,target.entity,1))
                return
            if movement and movement != "timing":
                reference_strikes.begin(actor,target,x+.5,z+.5,movement)
            actor.send(bytes([7])+struct.pack(">iiB",actor.entity,target.entity,1))
            target.wait(lambda:target.health_events and target.health_events[-1][1]<20)
            hp=target.health_events[-1][1]
            target.pump(.16)
            actor.pump(.1)
            print("Strike",i,"damage",20-hp,"motion",target.hurt_motion,"flags",target.flag_events,"animations",actor.animations[-4:],target.animations[-4:],flush=True)
            if movement:
                reference_strikes.check(actor,target,target.entity,movement)
                actor.move(x+.5,4.,z+.5)
            if effect==20:
                target.pump(9.0)
                print("Burn",target.health_events,"flags",target.flag_events,"animations",actor.animations[-4:],target.animations[-4:],flush=True)
                return
            if i+1==rounds:return
            target.send(bytes([3])+string("/kill"))
            target.wait(lambda:target.health[0]<=0)
            corrections=len(target.corrections)
            target.send(bytes([9])+struct.pack(">ibbH",0,1,0,256)+string("flat"))
            target.wait(lambda:len(target.corrections)>corrections and target.health[0]==20)
            corrections=len(target.corrections)
            command("/tp Watcher QA")
            target.wait(lambda:len(target.corrections)>corrections)
    finally:
        target.close()


def hunt(port, actor, string, species, rounds, once, movement=None, creative=False, survey=False, save_bow=False):
    """Both clients watch each numbered egg, strike and roll of dropped items."""
    watcher = type(actor)(port, "Watcher")
    command = lambda line: actor.send(bytes([3]) + string(line))
    try:
        for peer in (actor, watcher):
            peer.wait(lambda: peer.position is not None)
        x, z = actor.position
        command("/time set 15500")
        watcher.move(x+.5, 4., z+.5)
        actor.move(x+.5, 4., z+2.5)
        watcher.select(383, damage=species)
        if not creative:
            command("/gamemode QA 0")
            actor.wait(lambda: actor.mode == 0)
        for encounter in range(rounds):
            if survey:
                assert species in reference_loot.COMMON
                if encounter % 30 == 0:
                    command("/time set 15500")
                before = {p.entity: p.slots.copy() for p in (actor, watcher)}
            previous = set(watcher.mobs)
            old_drops = set(watcher.drops)
            watcher.use((x, 3, z+2), 1, 383, damage=species)
            def egg_spawns():
                return [i for i, (kind, pos) in watcher.births.items()
                        if i not in previous and kind == species and pos == (x, 4, z+2)]
            watcher.wait(egg_spawns)
            mob = egg_spawns()[0]
            actor.wait(lambda: mob in actor.mobs)
            for peer in (actor, watcher):
                peer.trace_entity = mob
                peer.hurt_motion.clear()
            for swing in range(40):
                px,py,pz = (v/32 for v in watcher.mobs[mob][1])
                actor.move(px,py,pz-2.)
                if movement:
                    reference_strikes.begin(actor,watcher,px,pz-2.,movement)
                for peer in (actor,watcher):
                    peer.status.pop(mob,None)
                actor.send(bytes([7])+struct.pack(">iiB",actor.entity,mob,1))
                for peer in (actor, watcher):
                    peer.wait(lambda: peer.status.get(mob) in (2,3))
                watcher.pump(.18)
                actor.pump(.1)
                if movement:
                    reference_strikes.check(actor,watcher,mob,movement)
                if once or watcher.status[mob] == 3:break
                watcher.pump(.46)
            print("Encounter",encounter,"species",species,"swings",swing+1,"status",watcher.status[mob],
                  "motion",watcher.hurt_motion[:6],"animations",actor.animations[-4:],watcher.animations[-4:],flush=True)
            if once:return
            watcher.pump(.4)
            actor.pump(.2)
            drops=[{i:v[0] for i,v in p.drops.items() if i not in old_drops} for p in (actor,watcher)]
            assert drops[0] == drops[1],drops
            print("Loot",encounter,list(drops[0].values()),flush=True)
            if survey and reference_loot.collect(actor, watcher, species, encounter, drops[0], before, save_bow):
                return
        if save_bow:
            raise RuntimeError("No enchanted bow recovered in this sample")
    finally:
        watcher.close()
