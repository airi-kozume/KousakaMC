"""Measure mining with native equipment through two original protocol clients."""
import struct
import time


def run(port, miner, string, params, rounds, interrupt):
    tool, effect, level, block = params
    builder = type(miner)(port, "Watcher")
    try:
        for p in (miner, builder):
            p.wait(lambda: p.position is not None)
        miner.send(bytes([3]) + string("/op Watcher"))
        miner.send(bytes([3]) + string("/gamemode QA 0"))
        miner.wait(lambda: miner.mode == 0)
        miner.wait(lambda: miner.slots.get((0, 36), (0,))[0] == tool)
        x, z = miner.position
        spot = (x, 4, z + 2)
        builder.select(block)
        for index in range(rounds):
            builder.use((spot[0], 3, spot[2]), 1, block)
            for p in (builder, miner):
                p.wait(lambda: p.block(spot) is not None and p.block(spot)[0] == block)
            old = set(builder.drops)
            if interrupt=="predict":
                miner.pump(.25)
                builder.pump(.25)
                miner.changes.pop(spot,None)
                builder.changes.pop(spot,None)
            began = time.monotonic()
            miner.dig(spot)
            time.sleep(.05)
            if interrupt == "cancel-start":
                miner.send(bytes([14]) + struct.pack(">BiBiB", 1, *spot, 1))
            miner.send(bytes([14]) + struct.pack(">BiBiB", 2, *spot, 1))
            if interrupt == "cancel-finish":
                miner.send(bytes([14]) + struct.pack(">BiBiB", 1, *spot, 1))
            if interrupt == "switch-finish":
                miner.send(bytes([16]) + struct.pack(">h", 1))
            if interrupt == "walk-finish":
                miner.move(x+.5,4.,z-5.5)
            if interrupt=="predict":
                miner.pump(.30)
                builder.pump(.15)
                print("Early finish current block packets", miner.changes.get(spot), builder.changes.get(spot), flush=True)
                builder.wait(lambda:builder.block(spot)==(0,0),seconds=10)
                miner.expect({spot:(0,0)})
                print("Both saw removal",time.monotonic()-began,flush=True)
                return
            if interrupt:
                builder.pump(3.)
                print("Interrupted mining", interrupt, "left", builder.block(spot), "drops", builder.drops, flush=True)
                return
            intact = (73,74) if block==73 else (block,)
            builder.wait(lambda: builder.block(spot)[0] not in intact, seconds=45)
            elapsed = time.monotonic() - began
            miner.wait(lambda: miner.block(spot)[0] not in intact)
            builder.pump(.16)
            miner.pump(.10)
            print("Mine", index, "tool", tool, "effect", effect, level, "block", block,
                  "remaining", builder.block(spot), "seconds", round(elapsed, 3), "hand", miner.slots.get((0, 36)),
                  "drops", [v[0] for i,v in builder.drops.items() if i not in old], flush=True)
    finally:
        builder.close()
