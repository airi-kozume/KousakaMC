"""Pick up uncommon drops and inspect the original client's authoritative inventory slot."""
import gzip

COMMON = {51: {262, 352}, 54: {367}, 57: {367, 371}}


def power_one(raw):
    return b"\x02\x00\x02id\x00\x30" in raw and b"\x02\x00\x03lvl\x00\x01" in raw


def drop_recovered_bow(owner, witness, key):
    old = set(witness.drops)
    owner.click(0, key[1], 1, owner.slots[key])
    owner.click(0, -999, 2, None)
    witness.wait(lambda: any(e not in old and d[0][0] == 261 for e, d in witness.drops.items()))
    eid = next(e for e, d in witness.drops.items() if e not in old and d[0][0] == 261)
    print("Saved original bow", witness.drops[eid], flush=True)


def collect(actor, observer, species, encounter, drops, before, save_bow):
    for eid, stack in drops.items():
        item = stack[0]
        if item in COMMON[species]:
            continue
        if eid not in observer.taken:
            x, _, z = actor.drops[eid][1]
            actor.move(x, 4., z)
        for peer in (actor, observer):
            peer.wait(lambda: eid in peer.taken)
        assert actor.taken[eid] == observer.taken[eid]
        owner = next(p for p in (actor, observer) if p.entity == actor.taken[eid])

        def received():
            return [key for key, value in owner.slots.items()
                    if key[0] == 0 and value and value[0] == item
                    and value != before[owner.entity].get(key)]

        owner.wait(received)
        slots = received()
        assert len(slots) == 1, slots
        key = slots[0]
        tag = owner.slot_tags.get(key)
        print("Rare pickup", encounter, "entity", eid, "collector", owner.entity,
              "slot", key, "stack", owner.slots[key],
              "NBT", gzip.decompress(tag).hex() if tag else None, flush=True)
        if save_bow and item == 261 and tag and power_one(gzip.decompress(tag)):
            drop_recovered_bow(owner, actor if owner is observer else observer, key)
            return True
    return False


def recover_bow(port, collector, string):
    observer = type(collector)(port, "Watcher")
    try:
        for peer in (collector, observer):
            peer.wait(lambda: any(drop[0][0] == 261 for drop in peer.drops.values()))
        eid, (_, pos, _) = next((e,d) for e,d in collector.drops.items() if d[0][0] == 261)
        assert observer.drops[eid][0] == (261, 1, 0)
        collector.send(bytes([3]) + string("/gamemode QA 0"))
        collector.wait(lambda: collector.mode == 0)
        collector.move(pos[0], 4., pos[2])
        for peer in (collector, observer):
            peer.wait(lambda: peer.taken.get(eid) == collector.entity)
        collector.wait(lambda: any(s and s[0] == 261 for s in collector.slots.values()))
        slot = next(k for k,s in collector.slots.items() if s and s[0] == 261)
        raw = gzip.decompress(collector.slot_tags[slot])
        # The compound has no canonical tag order. Read each named short on its own.
        assert power_one(raw)
        print("Both original clients saw bow pickup", eid, "at", pos, "collector",
              collector.entity, "slot", slot, "Power I NBT", raw.hex(), flush=True)
        drop_recovered_bow(collector, observer, slot)
    finally:
        observer.close()
