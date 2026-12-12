"""Load and operate a nine-slot dispenser while another original client watches its stock."""
import struct

def run(port, actor, string, trial, item, data, origin, armor=()):
    if trial=="recipe":
        from reference_enchanting import recipes
        recipes(port,actor,[((23,1,0),[(4,[1,2,3,4,6,7,9]),(261,[5]),(331,[8])])])
        return
    b=type(actor)(port,"Watcher")
    try:
        for p in (actor,b):p.wait(lambda:p.position is not None)
        x,z=origin
        base=(x,4,z)
        lever=(x,4,z+1)
        actor.send(bytes([3])+string("/op Watcher"))
        actor.move(x+.5,4,z-2.5)
        b.move(x+1.5,4,z-2.5)
        def look(yaw):
            actor.send(bytes([12])+struct.pack(">ffB",yaw,0.,1))
        if trial in ("reopen","reopen-timer"):
            for p in (actor,b):
                p.expect({base:(23,2 if trial=="reopen-timer" else 5)})
                p.send(bytes([3])+string("ready to inspect stock"))
                p.wait(lambda:any("ready to inspect stock" in line for line in p.chats))
                p.select(280);p.window=None;p.use(base,1,280);p.wait(lambda:p.window is not None)
                w=p.window[0]
                p.wait(lambda:p.slots.get((w,4)) is not None)
                assert p.window[1:] == (3,"container.dispenser",9) and p.slots[w,4] == (35,2,11)
                print("Reopened",p.window,"stock",p.slots[w,4],flush=True)
            return
        if trial=="faces":
            for yaw in (0.,90.,180.,270.):
                look(yaw)
                actor.select(23);actor.use((x,3,z),1,23)
                b.wait(lambda:b.block(base) and b.block(base)[0]==23)
                print("Yaw",yaw,b.block(base),flush=True)
                actor.dig(base)
                b.expect({base:(0,0)})
            return
        look(90.)
        actor.select(23)
        actor.use((x,3,z),1,23)
        for p in (actor,b):p.expect({base:(23,5)})
        if trial=="impact":
            actor.select(4)
            actor.use((x+3,3,z),1,4)
            b.expect({(x+3,4,z):(4,0)})
        actor.select(69)
        if trial=="upper":
            actor.select(1);actor.use((x,3,z+1),1,1)
            lever=(x,5,z+1)
            actor.select(69)
        actor.use((lever[0],lever[1]-1,lever[2]),1,69)
        b.wait(lambda:b.block(lever) and b.block(lever)[0]==69)
        m=b.block(lever)[1]
        actor.select(280)
        count=1 if item in (259,261,325,326,327,328,333,373) else 3
        if trial!="empty":actor.select(item,37,count=count,damage=data)
        for p,held in ((b,-1),(actor,280)):
            p.window=None;p.use(base,1,held);p.wait(lambda:p.window is not None)
            print("Window",p.window,flush=True)
        wa,wb=actor.window[0],b.window[0]
        if trial!="empty":
            actor.wait(lambda:actor.slots.get((wa,37))==(item,count,data))
            actor.click(wa,37,1,(item,count,data));actor.click(wa,4,2,None)
            b.wait(lambda:b.slots.get((wb,4))==(item,count,data))
        actor.send(bytes([101,wa]))
        if trial in ("cow", "protected-cow"):
            b.send(bytes([101,wb]))
            return cow_target(actor, b, item, trial=="protected-cow", origin, lever)
        if trial=="target":
            actor.send(bytes([3])+string("/gamemode Watcher 0"))
            b.wait(lambda:b.mode==0)
            b.send(bytes([101,wb]))
            b.move(x+3.5,4,z+.5)
            b.pump(3.3)
        b.watched_blocks.update([base,lever])
        b.block_events.clear();b.effects.clear();b.effect_times.clear()
        old_mobs=set(b.mobs)
        old_drops=set(b.drops)
        old_objects=set(b.objects)
        for i in range(2 if trial=="pulse" else 1):
            actor.use(lever,1,280)
            b.expect({lever:(69,m|8)})
            if trial=="pulse" and i==0:
                actor.use(lever,1,280)
                b.expect({lever:(69,m)})
            if trial=="timer":return
            if trial=="save":
                b.wait(lambda:bool(b.effects));return
            b.pump(1. if trial in ("impact","target") else .55)
            if trial=="target":
                if item in (262,385):
                    shot=next(k for k in b.objects if k not in old_objects)
                    actor.wait(lambda:shot in actor.destroyed)
                    b.wait(lambda:shot in b.destroyed)
                    actor.pump(.3)
                    b.pump(1.1)
                    assert actor.objects[shot]==b.objects[shot]
                    resistant=actor.potion_colors.get(b.entity)==14981690
                    print("Impact",shot,"Fire Resistance",resistant,"status",actor.status.get(b.entity),"flags",actor.flags.get(b.entity),flush=True)
                    if item==385 and resistant:
                        assert b.health[0]==20 and b.entity not in actor.status
                        assert not actor.flags.get(b.entity,0)&1
                    elif armor:
                        print("Armor",armor,"health samples",b.health_events,flush=True)
                    else:
                        assert b.health[0]<20 and actor.status.get(b.entity)==2
                        if item==385:
                            assert b.health_events[1][1]==15 and actor.flags[b.entity]&1
                print("Target health",b.health,"health history",b.health_events,"metadata",b.potion_colors,flush=True)
            print("After trigger",i,"slot",b.slots.get((wb,4)),"effects",b.effects,
                  "events",b.block_events,"effect times",b.effect_times,"drops",[(k,v) for k,v in b.drops.items() if k not in old_drops],
                  "objects",[(k,v) for k,v in b.objects.items() if k not in old_objects],
                  "mobs",[(k,v[:2]) for k,v in b.mobs.items() if k not in old_mobs],
                  "velocities",b.object_velocities,"orbs",b.orbs,"muzzle and wall", [b.block((x+n,4,z)) for n in (1,2,3)],"blast",[(e[0],e[1]) for e in b.explosions],flush=True)
        if trial in ("upper","neighbor"):
            for item_id in (1,69):
                actor.select(item_id)
                actor.use((x,3,z-1),1,item_id)
                b.pump(.6)
                print("While powered, placed",item_id,"near dispenser",b.slots.get((wb,4)),b.effects,flush=True)
                if item_id==69:
                    actor.select(280);actor.use((x,4,z-1),1,280)
                    b.pump(.6)
                    print("While powered, activated second lever",b.slots.get((wb,4)),b.effects,flush=True)
                actor.dig((x,4,z-1));b.pump(.35)
        if trial=="hold":
            before=b.slots.get((wb,4))
            b.pump(1.2)
            print("After holding the lever on",before,b.slots.get((wb,4)),flush=True)
    finally:b.close()


def cow_target(actor, viewer, item, protect, origin, lever):
    x, z = origin
    actor.move(x + 3.5, 4, z - 2.5)
    actor.select(4)
    for dx, dz in ((2, -1), (3, -1), (4, 0), (2, 1), (3, 1)):
        actor.use((x + dx, 3, z + dz), 1, 4)
        viewer.expect({(x + dx, 4, z + dz): (4, 0)})
    actor.select(383, damage=92)
    actor.use((x + 3, 3, z), 1, 383, damage=92)
    viewer.wait(lambda: any(m[0] == 92 for m in viewer.mobs.values()))
    cow = next(k for k, mob in viewer.mobs.items() if mob[0] == 92)
    actor.wait(lambda: cow in actor.mobs)
    if protect:
        actor.select(373, damage=16387)
        actor.send(bytes([12]) + struct.pack(">ffB", 0., 35., 1))
        actor.use((-1, 255, -1), 255, 373, damage=16387)
        for p in (actor, viewer):
            p.wait(lambda: p.potion_colors.get(cow) == 14981690)
    actor.select(280)
    actor.move(x + .5, 4, z - 2.5)
    actor.use(lever, 1, 280)
    kind = 64 if item == 385 else 60
    viewer.wait(lambda: any(o[0] == kind for o in viewer.objects.values()))
    shot = next(k for k, o in viewer.objects.items() if o[0] == kind)
    for p in (actor, viewer):
        p.wait(lambda: shot in p.destroyed)
        p.pump(.5)
        hurt = p.status.get(cow) == 2
        burning = bool(p.flags.get(cow, 0) & 1)
        print("Peer", p.entity, "shot", shot, "cow", cow, p.mobs[cow], "hurt", hurt, "burning", burning, flush=True)
        assert hurt == (kind == 60 or not protect)
        assert burning == (kind == 64 and not protect)
    assert actor.objects[shot] == viewer.objects[shot]
