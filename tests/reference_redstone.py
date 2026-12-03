"""Compare player-built inverter and repeater circuits on an unmodified 1.2.5 server."""
import struct
import time


def run(port, actor, trial):
    if trial == "recipes":
        from reference_enchanting import recipes
        recipes(port, actor, [
            ((76, 1, 0), [(331, [2]), (280, [5])]),
            ((356, 1, 0), [(76, [4, 6]), (331, [5]), (1, [7, 8, 9])]),
        ])
        return
    other = type(actor)(port, "Watcher")
    try:
        for peer in (actor, other):
            peer.wait(lambda: peer.position is not None)
        if trial == "import":
            state={(13,4,9):(69,2),(15,4,9):(76,1),(16,4,9):(55,15),(17,4,9):(94,13),(18,4,9):(124,0)}
            for peer in (other,actor):peer.expect(state)
            actor.select(280)
            actor.use((13,4,9),1,280)
            dark={(13,4,9):(69,10),(15,4,9):(75,1),(16,4,9):(55,0),(17,4,9):(93,13),(18,4,9):(123,0)}
            for peer in (other,actor):peer.expect(dark)
            actor.use((13,4,9),1,280)
            for peer in (other,actor):peer.expect(state)
            print("Two original clients opened the Rust-built inverter, switched off the far lamp, and restored it",state,flush=True)
            return
        x,z = actor.position
        actor.move(x+.5, 4., z-1.5)
        other.move(x+2.5, 4., z-1.5)
        def both(state):
            for peer in (other, actor):
                peer.expect(state)
        def place(base, face, item):
            actor.select(item)
            actor.use(base, face, item)
        base = (x,4,z)
        if trial == "stairs":
            lamp=(x+2,4,z)
            low=(x-1,4,z)
            high=(x,5,z)
            exit_wire=(x+1,4,z)
            source=(x-2,4,z)
            for dx,dz in [(0,0),(-1,1)]:
                place((x+dx,3,z+dz),1,1)
                both({(x+dx,4,z+dz):(1,0)})
            place((x-1,4,z+1),1,1)
            both({(x-1,5,z+1):(1,0)})
            place((x+2,3,z),1,123)
            for p in [low,high,exit_wire]:
                place((p[0],p[1]-1,p[2]),1,331)
                both({p:(55,0)})
            place((x-2,3,z),1,69)
            other.wait(lambda:other.block(source)[0]==69)
            actor.select(280)
            actor.use(source,1,280)
            other.expect({low:(55,15),high:(55,14),exit_wire:(55,13),lamp:(124,0)})
            for cover in [1,20]:
                place((x-1,5,z+1),2,cover)
                both({(x-1,5,z):(cover,0)})
                other.pump(.35)
                print("Overhang",cover,"ascending and descending wire and lamp",[other.block(p) for p in (low,high,exit_wire,lamp)],flush=True)
                actor.dig((x-1,5,z))
                both({(x-1,5,z):(0,0),low:(55,15),high:(55,14),exit_wire:(55,13),lamp:(124,0)})
            actor.dig(base)
            both({high:(0,0),exit_wire:(55,0),lamp:(123,0)})
            print("Both observers saw the upper wire detach with its stair removed",flush=True)
            return
        if trial == "pulse":
            actor.send(bytes([12])+struct.pack(">ffB",0.,0.,1))
            place((x,3,z),1,356)
            both({base:(93,2)})
            # Sample every possible incoming direction with the same orientation.
            for dx,dz in [(1,0),(-1,0),(0,-1),(0,1)]:
                source = (x+dx,4,z+dz)
                lamp = (x-dx,4,z-dz)
                actor.move(x+2.5,4.,z+.5)
                place((lamp[0],3,lamp[2]),1,123)
                both({lamp:(123,0)})
                place((source[0],3,source[2]),1,69)
                other.wait(lambda:other.block(source)[0]==69)
                m=other.block(source)[1]
                both({source:(69,m)})
                actor.select(280)
                for peer in (actor,other):
                    peer.watched_blocks.update([base,source,lamp])
                for setting in range(4):
                    if setting:
                        actor.use(base,1,280)
                        both({base:(93,2+4*setting)})
                    other.block_events.clear()
                    actor.use(source,1,280)
                    other.expect({source:(69,m|8)})
                    other.pump(.51)
                    print("Input offset",(dx,dz),"setting",setting+1,"repeater",other.block(base),"lamp",other.block(lamp),"edges",[(round(t-other.block_events[0][0],3),p,v) for t,p,v in other.block_events],flush=True)
                    actor.use(source,1,280)
                    both({source:(69,m),base:(93,2+4*setting),lamp:(123,0)})
                    if (dx,dz)!=(0,-1):break
                if (dx,dz)==(0,-1):
                    other.block_events.clear()
                    actor.use(source,1,280)
                    other.expect({source:(69,m|8)})
                    actor.use(source,1,280)
                    other.expect({source:(69,m)})
                    other.pump(1.)
                    print("Short pulse, fourth setting",[(round(t-other.block_events[0][0],3),p,v) for t,p,v in other.block_events],flush=True)
                    actor.use(base,1,280)
                    both({base:(93,2)})
                for tile in (source,lamp):
                    actor.dig(tile)
                    both({tile:(0,0)})
            return
        if trial == "repeater":
            for direction in range(4):
                yaw = 90. * direction
                actor.send(bytes([12])+struct.pack(">ffB",yaw,0.,1))
                place((x,3,z),1,356)
                other.wait(lambda:other.block(base) and other.block(base)[0]==93)
                facing = other.block(base)[1]
                both({base:(93,facing)})
                actor.select(280)
                for delay in [1,2,3,0]:
                    actor.use(base,1,280)
                    both({base:(93,facing+4*delay)})
                print("Yaw",yaw,"facing",facing,"delay sequence 4,8,12,0",flush=True)
                actor.dig(base)
                both({base:(0,0)})
            return
        place((x,3,z),1,1)
        both({base:(1,0)})
        wall = trial == "wall"
        torch = (x+1,4,z) if wall else (x,5,z)
        tmeta = 1 if wall else 5
        lever = (x-1,4,z)
        lamp = (torch[0],torch[1],z+1)
        place((lamp[0],3,z+1),1,1 if not wall else 123)
        if not wall:
            both({(x,4,z+1):(1,0)})
            place((x,4,z+1),1,123)
        both({lamp:(123,0)})
        place(base,5 if wall else 1,76)
        both({torch:(76,tmeta),lamp:(124,0)})
        place(base,4,69)
        both({lever:(69,2)})
        actor.select(280)
        for peer in (other,actor):
            peer.watched_blocks.update([lever,torch,lamp])
        if trial=="burnout":
            place((x,3,z-1),1,1)
            both({(x,4,z-1):(1,0)})
            actor.select(280)
        for i in range(10 if trial=="burnout" else 2):
            actor.use(lever,1,280)
            other.expect({torch:(75,tmeta)})
            actor.use(lever,1,280)
            if i==7 and trial=="burnout":
                other.pump(.4)
                print("After eighth switch-off",other.block(torch),flush=True)
                other.pump(4.)
                print("After 4s idle",other.block(torch),flush=True)
                place((x,4,z-1),1,1)
                both({(x,5,z-1):(1,0)})
                other.pump(.3)
                actor.select(280)
                print("After neighbor edit",other.block(torch),flush=True)
                if other.block(torch)[0]==75:
                    actor.use(lever,1,280)
                    other.expect({lever:(69,10)})
                    actor.use(lever,1,280)
            other.expect({torch:(76,tmeta)})
            if trial!="burnout":
                actor.use(lever,1,280)
                both({torch:(75,tmeta),lamp:(123,0)})
                actor.use(lever,1,280)
                both({torch:(76,tmeta),lamp:(124,0)})
        start = other.block_events[0][0]
        print("Observer transitions",[(round(t-start,3),p,v) for t,p,v in other.block_events],flush=True)
        actor.dig(base)
        both({torch:(0,0),lever:(0,0),lamp:(123,0)})
        print("Removed support; both players saw both attachments disappear and lamp go dark",flush=True)
    finally:
        other.close()
