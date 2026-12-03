"""Black-box bow comparisons for two clients on a disposable protocol 29 server."""
import math
import struct
import time


def draw(player, seconds, pitch=0):
    player.send(bytes([12])+struct.pack(">ffB",0.,pitch,1))
    player.send(bytes([15])+struct.pack(">iBiBhBhh",-1,255,-1,255,261,1,0,-1))
    time.sleep(seconds)
    player.send(bytes([14])+struct.pack(">BiBiB",5,0,0,0,0))


def bow_trial(port, player, string):
    observer = type(player)(port,"Watcher")
    command = lambda text: player.send(bytes([3])+string(text))
    try:
        for p in (player,observer):
            p.wait(lambda: p.position is not None)
        x,z = player.position
        command("/tp Watcher QA")
        observer.wait(lambda:len(observer.corrections)>1)
        player.move(x+.5,4.,z+.5)
        observer.move(x+.5,4.,z+3.5)
        player.select(261)
        player.select(262,37,count=2)
        for name,p in (("QA",player),("Watcher",observer)):
            command("/gamemode "+name+" 0")
            p.wait(lambda:p.mode==0)
        time.sleep(3.5)
        draw(player,.035)
        player.pump(.3)
        assert not any(o[0]==60 for o in player.objects.values())
        assert player.slots[0,37]==(262,2,0)
        for duration in (.35,1.15):
            before = set(player.objects)
            old = 20 if observer.health is None else observer.health[0]
            draw(player,duration)
            for p in (player,observer):
                p.wait(lambda: any(i not in before and o[0]==60 for i,o in p.objects.items()))
            arrow = next(i for i,o in player.objects.items() if i not in before and o[0]==60)
            assert player.objects[arrow] == observer.objects[arrow]
            observer.wait(lambda: observer.health and observer.health[0]<old)
            player.pump(.2)
            print("Arrow speed and target damage", duration, player.objects[arrow], old-observer.health[0],flush=True)
            time.sleep(.6)
        assert player.slots[0,36]==(261,1,2) and player.slots[0,37] is None
        command("/gamemode QA 1")
        player.wait(lambda: player.mode==1)
        before = set(player.objects)
        draw(player,1.1,25)
        observer.wait(lambda:any(i not in before and o[0]==60 for i,o in observer.objects.items()))
        player.wait(lambda:player.slots[0,36]==(261,1,3))
        print("Creative fired without arrows and added one bow wear",flush=True)
    finally:
        observer.close()


def recipes(port, player):
    observer=type(player)(port,"Watcher")
    try:
        player.wait(lambda:player.position is not None)
        x,z=player.position
        p=(x+1,4,z+1)
        player.select(58)
        player.use((p[0],3,p[2]),1,58)
        for peer in (player,observer):
            peer.expect({p:(58,0)})
        for strings,sticks in [([3,6,9],[2,4,8]),([1,4,7],[2,6,8])]:
            player.select(287,count=3)
            player.select(280,37,count=3)
            player.select(318,38)
            player.select(288,39)
            player.window=None
            player.use(p,1,287)
            player.wait(lambda:player.window is not None)
            w=player.window[0]
            player.wait(lambda:player.slots.get((w,37))==(287,3,0))
            seq=0
            for slot,item,cells in [(37,287,strings),(38,280,sticks)]:
                seq+=1; player.click(w,slot,seq,(item,3,0))
                for cell in cells:
                    seq+=1; player.click(w,cell,seq,None,True)
            player.click(w,0,seq+1,(261,1,0))
            player.click(w,37,seq+2,None)
            player.send(bytes([0x65,w]))
            print("Original table returned bow",strings,sticks,flush=True)
        player.select(280)
        player.window=None
        player.use(p,1,280)
        player.wait(lambda:player.window is not None)
        w=player.window[0]
        player.wait(lambda:player.slots.get((w,37))==(280,1,0))
        for seq,(source,item,target) in enumerate([(39,318,2),(37,280,5),(40,288,8)]):
            player.click(w,source,2*seq+1,(item,1,0))
            player.click(w,target,2*seq+2,None)
        player.click(w,0,7,(262,4,0))
        player.click(w,37,8,None)
        print("Original table returned four arrows",flush=True)
    finally:
        observer.close()


def crystal_shot(port,player,center):
    observer=type(player)(port,"Watcher")
    try:
        x,y,z=center
        fixed=(32*x+16,32*y,32*z+16)
        for p in (player,observer):
            p.wait(lambda:any(o[:3]==(51,0,fixed) for o in p.objects.values()) and p.corrections)
        eid=next(i for i,o in player.objects.items() if o[:3]==(51,0,fixed))
        player.select(261)
        player.select(262,37,count=2)
        pitch=math.degrees(math.atan2(player.corrections[-1][1]-y-1.5,11))
        draw(player,1.1,pitch)
        for p in (player,observer):
            p.wait(lambda:eid in p.destroyed and p.explosions)
            assert p.explosions[-1][:2]==((x+.5,float(y),z+.5),6.)
        print("Both observers saw an eleven-block bow shot destroy the crystal",center,flush=True)
    finally:
        observer.close()


def recover_arrow(port,player,string):
    observer=type(player)(port,"Watcher")
    try:
        for p in (player,observer):
            p.wait(lambda:any(o[0]==60 for o in p.objects.values()) and p.corrections)
        eid=next(i for i,o in player.objects.items() if o[0]==60)
        assert eid in observer.objects
        pos=tuple(n/32 for n in player.objects[eid][2])
        player.send(bytes([3])+string("/gamemode QA 0"))
        player.wait(lambda:player.mode==0)
        player.move(pos[0],pos[1]-.2,pos[2]-.65)
        for p in (player,observer):
            p.wait(lambda:eid in p.taken)
            assert p.taken[eid]==player.entity
        player.wait(lambda:any(s and s[0]==262 for s in player.slots.values()))
        print("Two original observers saw recovery of a saved arrow",pos,flush=True)
    finally:
        observer.close()


def dragon_shot(port,player):
    observer=type(player)(port,"Watcher")
    try:
        for p in (player,observer):
            p.wait(lambda:any(m[0]==63 for m in p.mobs.values()) and p.corrections)
        eid=next(i for i,m in player.mobs.items() if m[0]==63)
        player.select(261)
        player.select(262,37,count=16)
        for attempt in range(18):
            player.send(bytes([15])+struct.pack(">iBiBhBhh",-1,255,-1,255,261,1,attempt,-1))
            player.pump(1.05)
            current=player.mobs[eid][1]
            start=time.monotonic()
            player.pump(.25)
            elapsed=max(.2,time.monotonic()-start)
            position=[v/32 for v in player.mobs[eid][1]]
            velocity=[(v-u)/(32*20*elapsed) for v,u in zip(player.mobs[eid][1],current)]
            sx,eye,_,sz=player.corrections[-1]
            ticks=math.dist((sx,eye,sz),position)/2.85
            x,y,z=(v+dv*ticks for v,dv in zip(position,velocity))
            dx,dz=x-sx,z-sz
            yaw=-math.degrees(math.atan2(dx,dz))
            pitch=-math.degrees(math.atan2(y+1.5-eye+.025*ticks*ticks,math.hypot(dx,dz)))
            player.send(bytes([12])+struct.pack(">ffB",yaw,pitch,1))
            player.send(bytes([14])+struct.pack(">BiBiB",5,0,0,0,0))
            player.pump(.55)
            observer.pump(.15)
            hp=player.mobs[eid][2].get(16,(200,))[0]
            if hp<200:
                observer.wait(lambda:observer.mobs[eid][2].get(16,(200,))[0]<200)
                print("Original dragon health after arrow",hp,observer.mobs[eid][2][16],"attempt",attempt+1,flush=True)
                return
        raise AssertionError("All bow shots missed the moving original dragon")
    finally:
        observer.close()
