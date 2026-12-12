"""Original 1.2.5 piston placement, block actions, travel, limits and sticky pulls."""
import struct
import time

def run(port, actor, trial, cage, load_id, load_meta, offset=.5):
    if trial in ("freight","pull-freight"):
        from reference_actuator import freight
        freight(port, actor, cage, load_id, trial == "pull-freight")
        return
    if trial == "vehicles":
        from reference_actuator import survey
        survey(port, actor)
        return
    if trial.startswith("person") or trial in ("item","pig"):
        from reference_piston_collision import measure
        measure(port,actor,trial,cage,offset)
        return
    if trial=="recipes":
        from reference_enchanting import recipes
        recipes(port,actor,[
            ((33,1,0),[(5,[1,2,3]),(4,[4,6,7,9]),(265,[5]),(331,[8])]),
            ((29,1,0),[(341,[1]),(33,[4])]),
        ])
        return
    other=type(actor)(port,"Watcher")
    try:
        for peer in (actor,other):peer.wait(lambda:peer.position is not None)
        x,y,z=cage
        base=(x,y,z)
        def both(state):
            for p in (other,actor):p.expect(state)
        def place(p,face,item,damage=0):
            actor.select(item,damage=damage)
            actor.use(p,face,item,damage=damage)
        def look(yaw):
            actor.send(bytes([12])+struct.pack(">ffB",float(yaw),0.,1))
        actor.move(x+.5,y,z-2.5)
        other.move(x+2.5,y,z-2.5)
        def wait_item(p,id):
            other.wait(lambda:other.block(p) and other.block(p)[0]==id)
            meta=other.block(p)[1]
            both({p:(id,meta)})
            return meta
        if trial=="reopen":
            state={base:(29,13), (x+1,y,z):(34,13), (x+2,y,z):(5,0)}
            for peer in (other,actor):peer.expect(state)
            lever=(x,y,z+1)
            actor.select(280)
            actor.use(lever,1,280)
            # The base is finalized by the block action and retraction, while the
            # payload reappears at the old head in a normal block change.
            for peer in (other,actor):peer.expect({(x+1,y,z):(5,0),(x+2,y,z):(0,0)})
            print("Original finished the Rust moving head and pulled the plank back for both observers",state,flush=True)
            return
        if trial=="facing":
            for yaw in [0,90,180,270]:
                look(yaw)
                place((x,y-1,z),1,33)
                print("Horizontal yaw",yaw,"facing",wait_item(base,33),flush=True)
                actor.dig(base)
                both({base:(0,0)})
            actor.move(x+1.5,y+2.,z+.5)
            place((x,y-1,z),1,33)
            print("Piston below eyes",wait_item(base,33),flush=True)
            actor.dig(base)
            both({base:(0,0)})
            actor.move(x+1.5,y,z+.5)
            for dy in range(3):
                place((x,y-1+dy,z),1,1)
                both({(x,y+dy,z):(1,0)})
            place((x,y+2,z),1,33)
            print("Piston above eyes",wait_item((x,y+3,z),33),flush=True)
            return
        sticky=trial in ("sticky","pull-plate","pull-mounted","pulse","save","save-retract")
        id=29 if sticky else 33
        look(90)
        place((x,y-1,z),1,id)
        facing=wait_item(base,id)
        print("Base",base,id,facing,flush=True)
        dx,dz={2:(0,-1),3:(0,1),4:(-1,0),5:(1,0)}[facing]
        assert (dx,dz)==(1,0)
        length=12 if trial=="limit12" else 13 if trial=="limit13" else 1
        load=49 if trial=="obsidian" else 54 if trial=="chest" else 331 if trial=="wire" else 35
        if trial=="load":load=load_id
        for i in range(1,length+1):
            at=(x+i,y,z)
            actor.move(x+i+.5,y,z-2.5)
            if load==323 and load_meta==2:
                place((x+i,y-1,z+1),1,1)
                wait_item((x+i,y,z+1),1)
                place((x+i,y,z+1),2,323)
                wait_item(at,68)
            else:
                place((x+i,y-1,z),1,load,load_meta if trial=="load" else 11 if load==35 else 0)
                wait_item(at,{331:55,323:63}.get(load,load))
        def mount(at):
            face=load_meta or 1
            assert face in (1,2)
            pos=(at,y+int(face==1),z-int(face==2))
            place((at,y,z),face,load_id)
            block={323:63 if face==1 else 68,331:55,356:93}.get(load_id,load_id)
            state=(block,wait_item(pos,block))
            print("Mounted",pos,state,flush=True)
            return pos,state
        if trial in ("plate","pull-plate"):
            assert load_id in (70,72)
        if trial in ("plate","mounted"):
            pos,state=mount(x+1)
        for step in reversed(range(0,length,4)):
            actor.move(x+step+.5,y,z-2.5)
            other.pump(.07)
        actor.move(x+.5,y,z-2.5)
        lever=(x,y,z+1)
        if trial=="quasi":
            place((x,y-1,z+1),1,1)
            both({(x,y,z+1):(1,0)})
            place((x,y,z+1),1,1)
            both({(x,y+1,z+1):(1,0)})
            lever=(x,y+2,z+1)
        place((lever[0],lever[1]-1,lever[2]),1,69)
        m=wait_item(lever,69)
        watched=[(x+i,y,z) for i in range(length+2)]
        for peer in (actor,other):
            peer.watched_blocks.update([*watched,lever])
            peer.block_events.clear()
            peer.block_actions.clear()
        actor.select(280)
        actor.use(lever,1,280)
        other.expect({lever:(69,m|8)})
        if trial=="save":
            other.wait(lambda:len(other.block_actions)>0)
            print("Stopping during movement",other.block_actions,flush=True)
            return
        if trial=="pulse":
            actor.use(lever,1,280)
            other.expect({lever:(69,m)})
        other.pump(.3)
        actor.pump(.1)
        states=[other.block(p) for p in watched]
        print("Extended",states,"actions",other.block_actions,"events",other.block_events,flush=True)
        if trial in ("plate","pull-plate","mounted","pull-mounted"):
            assert states[1:]==[(34,facing | (8 if sticky else 0)),(35,11)]
            if sticky:
                pos,state=mount(x+2)
                actor.select(280)
                actor.use(lever,1,280)
                both({(x+1,y,z):(35,11),(x+2,y,z):(0,0)})
            elif load_id==323:
                both({pos:state})
                assert not actor.drops and not other.drops
                actor.select(280)
                actor.use(lever,1,280)
                both({(x+1,y,z):(0,0)})
            both({pos:(0,0)})
            if load_id==78:
                for peer in actor,other:
                    peer.pump(.25)
                    assert not peer.drops
                print("Snow disappeared without drops",flush=True)
                return
            for peer in actor,other:
                peer.wait(lambda:any(d[0]==(load_id,1,0) for d in peer.drops.values()))
            assert actor.drops==other.drops and len(actor.drops)==1
            print("Both saw the detached item",actor.drops,flush=True)
            return
        if trial in ("push","sticky","save-retract") or trial.startswith("break-"):
            assert states[1:]==[(34,facing | (8 if sticky else 0)),(35,11)], states
        if trial=="load" and load==323:
            sign=(68,2) if load_meta==2 else (63,12)
            both({(x+1,y,z):sign,(x+2,y,z):(0,0)})
            assert not actor.drops and not other.drops
            assert not other.block_actions and not actor.block_actions
        if trial=="limit12":
            assert states[1:]==[(34,facing)]+[(35,11)]*12,states
        if trial=="limit13":
            assert states[1:]==[(35,11)]*13+[(0,0)],states
            assert not other.block_actions
        if trial in ("obsidian","chest"):
            assert states[1][0]==load and states[2]==(0,0),states
            assert not any(p==base for _,p,_,_ in other.block_actions)
        if trial=="pulse":
            assert states[1:]==[(0,0),(35,11)],states
            assert [(event,data) for _,p,event,data in other.block_actions if p==base]==[(0,facing),(1,facing)]
        if trial=="wire": assert states[1:]==[(34,facing),(0,0)],states
        if trial=="quasi": assert states[1:]==[(35,11),(0,0)] and not other.block_actions
        if trial.startswith("break-"):
            target=base if trial=="break-base" else (x+1,y,z)
            if trial=="break-survival":
                actor.send(bytes([3])+__import__("reference_gameplay").string("/gamemode QA 0"))
                actor.wait(lambda:actor.mode==0)
            actor.dig(target)
            if trial=="break-survival":
                time.sleep(1.)
                actor.send(bytes([14])+struct.pack(">BiBiB",2,*target,1))
            other.pump(.4)
            assert [other.block(p) for p in watched]==[(0,0),(0,0),(35,11)]
            assert any(row[0]==(33,1,0) for row in other.drops.values()) == (target!=base)
            print("After digging",target,[other.block(p) for p in watched],other.drops,flush=True)
            return
        if trial=="push":
            guest=type(actor)(port,"Explorer")
            try:
                guest.wait(lambda:guest.position is not None)
                actor.send(bytes([3])+__import__("reference_gameplay").string("/tp Explorer QA"))
                guest.wait(lambda:all(guest.block(p) is not None for p in watched))
                print("New observer while extended",[guest.block(p) for p in watched],flush=True)
            finally:guest.close()
        if trial=="quasi":
            place((x-1,y-1,z),1,1)
            other.pump(.4)
            assert other.block((x+1,y,z))==(34,facing)
            print("After touching base", [other.block(p) for p in watched],other.block_actions,flush=True)
        if trial!="pulse":
            actor.use(lever,1,280)
            other.expect({lever:(69,m)})
            if trial=="save-retract":
                other.wait(lambda:any(event==1 and p==base for _,p,event,_ in other.block_actions))
                print("Stopping during sticky retraction",other.block_actions,flush=True)
                return
        other.pump(.35)
        actor.pump(.1)
        print("Retracted",[other.block(p) for p in watched],"actions",other.block_actions,
              "events",other.block_events,"drops",other.drops,flush=True)
        guest=type(actor)(port,"Returning")
        try:
            guest.wait(lambda:guest.position is not None)
            actor.send(bytes([3])+__import__("reference_gameplay").string("/tp Returning QA"))
            guest.wait(lambda:all(guest.block(p) is not None for p in watched))
            print("New player's snapshot",[guest.block(p) for p in watched],flush=True)
        finally:guest.close()
        if trial=="push":
            before=len(actor.corrections)
            actor.move(x+.5,y,z+.5)
            actor.pump(.35)
            print("Correction on entering retracted base", actor.corrections[before:],flush=True)
            assert len(actor.corrections)==before+1
            actor.move(x-.5,y,z+.5)
            actor.pump(.35)
            assert len(actor.corrections)==before+1
    finally:other.close()
