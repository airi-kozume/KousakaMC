"""Observe sheep biting short pasture and tall grass on a stock 1.2.5 flat world."""
from concurrent.futures import ThreadPoolExecutor
from contextlib import closing
import struct

def observe(port, actor, string, trial):
    tall = trial == "tall"
    with closing(type(actor)(port, "Watcher")) as watcher:
        for p in (actor, watcher):
            p.wait(lambda: p.position is not None)
        x, z = actor.position
        x += 2
        under = (x, 3, z)
        grass = (x, 4, z)
        food = grass if tall else under
        eaten = (0, 0) if tall else (3, 0)
        actor.send(bytes([3]) + string("/tp Watcher QA"))
        watcher.wait(lambda: len(watcher.corrections) > 1)
        watcher.move(x - 2.5, 4., z + 2.5)
        actor.move(x - 1.5, 4., z + .5)
        actor.select(1)
        for dx, dz in [(-1, 0), (0, -1), (1, 0), (0, 1)]:
            for y in [4, 5]:
                actor.use((x+dx, y-1, z+dz), 1, 1)
                actor.expect({(x+dx, y, z+dz): (1, 0)})
        actor.move(x - .5, 6., z + .5)
        if tall:
            actor.select(31, damage=1)
            actor.use(under, 1, 31, damage=1)
            actor.expect({grass: (31, 1)})
        actor.select(383, damage=91)
        actor.use(under, 1, 383, damage=91)
        actor.wait(lambda: any(m[0] == 91 and abs(m[1][0]/32-x-.5) < .6
                               and abs(m[1][2]/32-z-.5) < .6 for m in actor.mobs.values()))
        sheep = next(eid for eid, m in actor.mobs.items() if m[0] == 91 and abs(m[1][0]/32-x-.5)<.6 and abs(m[1][2]/32-z-.5)<.6)
        watcher.wait(lambda: sheep in watcher.mobs)
        for p in (actor, watcher):
            p.watched_blocks.add(food)
            p.status_events = []
        actor.select(359)
        actor.send(bytes([7]) + struct.pack(">iiB",actor.entity,sheep,0))
        for p in (actor, watcher):
            p.wait(lambda: p.mobs[sheep][2][16][0] & 16)
        color = actor.mobs[sheep][2][16][0] & 15
        if trial == "interrupt":
            actor.wait(lambda: any(eid == sheep and status == 10 for _,eid,status in actor.status_events), 300)
            actor.dig(under)
            actor.expect({under: (0,0)})
            for peer in (actor,watcher):
                peer.pump(2.2)
                assert peer.block(under) == (0,0)
                assert peer.mobs[sheep][2][16][0] == color + 16
            print("Both observers saw the removed pasture and the sheep stayed shorn.",flush=True)
            return
        def sample(p):
            p.wait(lambda: any(eid==sheep and status==10 for _,eid,status in p.status_events), 300)
            p.wait(lambda: p.block(food)==eaten and p.mobs[sheep][2][16][0]==color, 6)
            begin = next(t for t,eid,status in p.status_events if eid==sheep and status==10)
            bite = next(t for t,pos,block in p.block_events if pos==food and block==eaten)
            print("Bite effects at pasture", [e for e in p.effects if tuple(e[1:4]) in (food,under)],flush=True)
            return round(bite-begin, 3), p.block(under), p.mobs[sheep][2][16][0]
        print("Sheep",sheep,"sheared in the pen",grass,"tall grass",tall,flush=True)
        with ThreadPoolExecutor(max_workers=2) as pool:
            samples=list(pool.map(sample,[actor,watcher]))
        print("Animation-to-bite seconds, substrate, regrown fleece per player", samples,flush=True)
        assert all(block == ((2, 0) if tall else (3, 0)) and final == color
                   for _,block,final in samples)
