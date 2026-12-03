"""Observe obsidian portal frames and Nether travel on the period server."""
import struct
import time


def portal(port, player, string, trial, at):
    other=type(player)(port,"Watcher")
    try:
        for p in (player,other):p.wait(lambda:p.position is not None)
        if trial == "ecology":
            until=time.monotonic()+70
            seen=set()
            while time.monotonic()<until and len(seen)<3:
                for p in (player,other):p.pump(.5)
                common=set(player.births)&set(other.births)
                seen={player.births[i][0] for i in common}
                assert seen <= {56,57,61,62},seen
            print("Original Nether species seen by both players",sorted(seen),flush=True)
            assert seen
            return
        if trial == "environment":
            return environment(player, other, string, at)
        if trial == "linked":
            x,y,z=at
            player.wait(lambda:player.block((x,y,z))==(90,0))
            print("Arrived beside imported frame",player.corrections,player.block((x,y,z)),flush=True)
            for _ in range(65):
                player.move(x+.5,y,z+.5)
                player.pump(.08)
                if any(r[0][0]==0 for r in player.respawns):
                    break
            print("Imported portal corrections",player.corrections[-4:],"respawns",player.respawns,flush=True)
            player.wait(lambda:any(r[0][0]==0 for r in player.respawns),seconds=9)
            player.wait(lambda:len(player.corrections)>=2)
            print("Original returned through imported Kousaka portal",player.corrections[-1],flush=True)
            return
        x,z=player.position
        player.send(bytes([3])+string("/tp Watcher QA"))
        other.wait(lambda:len(other.corrections)>=2)
        x-=1
        z+=2
        along_z=trial.endswith("-z")
        def at(u,y):return (x if along_z else x+u,y,z+u if along_z else z)
        player.move(x+.5 if along_z else x+1.5,4.,z-.5 if not along_z else z-1.5)
        player.select(49,count=40)
        for u in range(4):
            target=at(u,4)
            player.use(at(u,3),1,49)
            player.expect({target:(49,0)})
        for u in (0,3):
            for y in range(5,9):
                player.use(at(u,y-1),1,49)
                player.expect({at(u,y):(49,0)})
        for u in (1,2):
            player.use(at(u-1,8),3 if along_z else 5,49)
            player.expect({at(u,8):(49,0)})
        player.select(259)
        player.use(at(1,4),1,259)
        cells=[at(u,y) for y in range(5,8) for u in (1,2)]
        for p in (player,other):
            p.wait(lambda:all((p.block(k) or (-1,))[0]==90 for k in cells))
            print("Six portal tiles",[(k,p.block(k)) for k in cells],flush=True)
        if trial.startswith("frame"):
            player.dig(at(0,4))
            player.pump(.5)
            assert all(player.block(k)[0]==90 for k in cells)
            player.dig(at(0,6))
            for p in (player,other):
                p.wait(lambda:all((p.block(k) or (-1,))[0]==0 for k in cells))
            print("Frame survived missing corner and collapsed on side removal",flush=True)
            return
        if trial.startswith("survival"):
            player.send(bytes([3])+string("/gamemode QA 0"))
            player.wait(lambda:player.mode==0)
        entry=at(1,5)
        start=time.monotonic()
        player.move(entry[0]+.5,entry[1],entry[2]+.5)
        player.wait(lambda:any(r[0][0]==-1 for r in player.respawns),seconds=16)
        duration=time.monotonic()-start
        corrections=len(player.corrections)
        player.wait(lambda:len(player.corrections)>corrections,seconds=20)
        print("Entered Nether",trial,round(duration,3),"seconds",player.respawns[-1],
              "from",entry,"to",player.corrections[-1],flush=True)
        other.pump(.3)
        assert not other.respawns
        player.pump(1.1)
        x,_,y,z=player.corrections[-1]
        cx,cy,cz=map(int,(x//1,y//1,z//1))
        portal_tiles=[(a,b,c,player.block((a,b,c))) for a in range(cx-4,cx+5)
                      for b in range(cy-4,cy+6) for c in range(cz-4,cz+5)
                      if b>=0 and (player.block((a,b,c)) or (-1,))[0] in (49,90)]
        print("Destination frame",portal_tiles,flush=True)
        if not trial.startswith("return"):return
        # Step off the portal, then re-enter after the arrival cooldown.
        surface=[(a,b,c) for a,b,c,v in portal_tiles if v[0]==90 and b==cy]
        along_x=len({a for a,b,c in surface})>1
        # Make a clear, supported step beside the frame in the disposable Creative world.
        dx,dz=(0,1) if along_x else (1,0)
        outside=(cx+dx,cy,cz+dz)
        for elev in (0,1):
            cell=(outside[0],outside[1]+elev,outside[2])
            if (player.block(cell) or (0,))[0] not in (0,90):
                player.dig(cell)
                player.expect({cell:(0,0)})
        player.move(outside[0]+.5,float(cy),outside[2]+.5)
        player.pump(.5)
        print("Outside portal",outside,player.corrections[-3:], [player.block((outside[0],cy+i,outside[2])) for i in (-1,0,1)],flush=True)
        player.pump(0.2 if trial == "return-short" else 16)
        original_count=len(player.corrections)
        tile=next(p for p in surface)
        # Use the center of one of the six actual portal blocks.
        player.move(tile[0]+.5,float(tile[1]),tile[2]+.5)
        started=time.monotonic()
        player.wait(lambda:any(r[0][0]==0 for r in player.respawns),seconds=18)
        player.wait(lambda:len(player.corrections)>original_count,seconds=10)
        print("Returned from Nether",round(time.monotonic()-started,3),"seconds",player.corrections[-1],flush=True)
    finally:
        other.close()


def environment(player, other, string, at):
    x,y,z=at
    player.select(326)
    player.send(bytes([3])+string("/gamemode QA 0"))
    player.wait(lambda:player.mode==0)
    def bucket(item):
        player.send(bytes([13])+struct.pack(">ddddffB",x+.5,y,y+1.62,z+.5,-90.,55.,1))
        player.use((-1,255,-1),255,item)
    bucket(326)
    player.wait(lambda:player.slots.get((0,36))==(325,1,0))
    for p in (player,other):
        p.pump(.45)
        assert p.block((x+1,y,z))==(0,0)
    print("Survival water bucket emptied in the Nether. Source remained air for both players. Effects",player.effects,other.effects,flush=True)
    player.send(bytes([3])+string("/gamemode QA 1"))
    player.wait(lambda:player.mode==1)
    player.select(327)
    t=time.monotonic()
    bucket(327)
    for p in (player,other):
        p.wait(lambda:p.block((x+8,y,z)) in ((10,7),(11,7)),seconds=19)
        row=[p.block((x+d,y,z)) for d in range(1,10)]
        assert [m for _,m in row[:8]]==list(range(8)) and row[8][0]==0,row
        print("Nether lava row",row,"after",round(time.monotonic()-t,3),"seconds",flush=True)
    player.move(x-3.5,y,z-7.5)
    player.send(bytes([12])+struct.pack(">ffB",0.,0.,1))
    player.select(355)
    player.use((x-5,y-1,z-8),1,355)
    player.expect({(x-5,y,z-8):(26,0)})
    player.use((x-5,y,z-8),1,355)
    for p in (player,other):
        p.wait(lambda:bool(p.explosions))
        print("Nether bed blast",p.explosions[-1][:2],flush=True)
