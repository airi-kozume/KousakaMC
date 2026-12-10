"""Observe an imported lamb aging on the original server."""
from contextlib import closing
from concurrent.futures import ThreadPoolExecutor
import time

def observe(port, actor, grazing=False):
    with closing(type(actor)(port, "Watcher")) as watcher:
        for peer in (actor, watcher):
            peer.wait(lambda: any(m[0]==91 and m[2][16][0]==13 for m in peer.mobs.values()))
        lamb=next(i for i,m in actor.mobs.items() if m[0]==91 and m[2][16][0]==13)
        def follow(peer):
            samples=[]
            until=time.monotonic()+(45 if grazing else 9)
            old=None
            grew=False
            while time.monotonic()<until:
                age=peer.mobs[lamb][2][12][0]
                if age!=old:
                    now=time.monotonic()
                    if old is not None and age-old > 100:
                        bonus=age-old-round((now-samples[-1][0])*20)
                        print("growth gained from eating",bonus,flush=True)
                        assert abs(bonus-1200)<=4
                        grew=True
                    samples.append((round(now,3),age))
                    old=age
                if grazing and grew: break
                peer.packet()
            print(peer.entity,"lamb age observations",samples,flush=True)
            assert grew if grazing else samples[-1][1]==0
        with ThreadPoolExecutor(max_workers=2) as pool:
            list(pool.map(follow,[actor,watcher]))
