"""Observe rain transitions through ordinary clients on a disposable period server."""
import gzip
import struct
import time
import threading
import zlib


def stage_level(world, scenario, day=None):
    def tag(kind, name, payload):
        key = name.encode()
        return struct.pack(">BH", kind, len(key)) + key + payload

    def number(name, value):
        return tag(3, name, struct.pack(">i", value))

    rain = scenario in ("rain", "sleep", "storm", "nether-rain", "exposure", "slab", "lightning", "lightning-life", "lightning-injury", "storm-rescue", "storm-fire", "winter-wet", "cow-fire", "wet-rain", "wet-water")
    fields = [
        number("version", 19133), number("GameType", 1), number("SpawnX", 8),
        number("SpawnY", 4), number("SpawnZ", 8), number("generatorVersion", 0),
        tag(8, "generatorName", b"\x00\x04flat"), tag(8, "LevelName", b"\x00\x07Weather"),
        tag(4, "Time", struct.pack(">q", day if day is not None else 18000 if scenario == "golem-duel" or scenario.startswith("siege-") else 6000)), tag(4, "RandomSeed", struct.pack(">q", 12529)),
        tag(1, "raining", bytes([rain])), number("rainTime", 140 if scenario == "cycle" else 6000),
        tag(1, "thundering", bytes([scenario in ("storm", "thunder-off", "lightning", "lightning-life", "lightning-injury", "storm-rescue", "storm-fire")])), number("thunderTime", 30 if scenario.startswith("thunder-") else 7000),
    ]
    world.mkdir(exist_ok=True)
    (world / "level.dat").write_bytes(gzip.compress(tag(10, "", tag(10, "Data", b"".join(fields) + b"\x00") + b"\x00")))


def read_weather(data):
    fields = []
    for name, kind, fmt in (("raining", 1, "b"), ("rainTime", 3, "i"), ("thundering", 1, "b"), ("thunderTime", 3, "i")):
        tag = struct.pack(">BH", kind, len(name)) + name.encode()
        off = data.index(tag) + len(tag)
        fields.append(struct.unpack_from(">" + fmt, data, off)[0])
    return tuple(fields)


def watch_saves(actor, directory, console, trials=40):
    # The original saves each dimension in turn. Inspect the atomic staging file
    # to see the Overworld's counters before the last dimension finishes saving.
    samples = set()
    stop = threading.Event()

    def monitor():
        files = [directory / path for path in ("level.dat_new", "level.dat", "level.dat_old")]
        while not stop.is_set():
            for path in files:
                try:
                    samples.add(read_weather(gzip.decompress(path.read_bytes())))
                except (OSError, EOFError, ValueError, struct.error, zlib.error):
                    pass
            stop.wait(.0004)

    worker = threading.Thread(target=monitor)
    worker.start()
    try:
        for _ in range(trials):
            console.write(b"toggledownfall\n")
            console.flush()
            time.sleep(.12)
            console.write(b"save-all\n")
            console.flush()
            actor.pump(.18)
    finally:
        stop.set()
        worker.join()
    print("Native transient saves", sorted(samples), flush=True)


def bed(actor, watcher, string, scenario):
    x, z = actor.position
    foot, head = (x+1, 4, z), (x+1, 4, z+1)
    actor.select(355)
    actor.use((x+1,3,z), 1, 355)
    actor.expect({foot:(26,0),head:(26,8)})
    actor.use(foot, 1, 355)
    actor.pump(.5)
    print("Daytime rest", scenario, actor.beds, actor.chats, flush=True)
    watcher.close()
    if not actor.beds:
        actor.send(bytes([3])+string("/time set 15000"))
        actor.wait(lambda:15000 <= actor.time < 16000)
        actor.use(foot, 1, 355)
    actor.wait(lambda:(actor.entity,0,*head) in actor.beds)
    actor.wait(lambda:(actor.entity,3) in actor.animations,seconds=12)
    actor.pump(5)
    print("After rising", actor.time, actor.reasons, "lightning", actor.lightning, flush=True)


def trial(port, actor, string, scenario, directory, console, roof, strike_offset, canopy, wet_species, golem_trial):
    watcher = type(actor)(port, "Watcher")
    try:
        for peer in (actor, watcher):
            peer.packet_trace = []
            peer.wait(lambda: peer.position is not None)
            peer.pump(.15)
            print("Arrival", peer.entity, peer.reasons, "first packets", peer.packet_trace[:25], flush=True)
        if scenario.startswith(("snow-", "egg-", "xp-")):
            import reference_throws
            reference_throws.trial(actor, watcher, string, scenario)
            return
        if scenario == "golem-blazes":
            import reference_snowman
            reference_snowman.blazes(actor, watcher)
            return
        if scenario.startswith("pigman-"):
            import reference_pigmen
            reference_pigmen.trial(actor, watcher, scenario, string)
            return
        if scenario in ("siege-melee", "siege-fist"):
            import reference_lethal
            reference_lethal.trial(actor, watcher, scenario == "siege-melee")
            return
        if scenario.startswith("siege-"):
            import reference_siege
            reference_siege.trial(actor, watcher, string, scenario[6:])
            return
        if scenario == "golem-duel":
            import reference_snowman
            target, distance, seconds, survival_observer, defender = golem_trial
            if defender in ("iron-built","iron-provoked"):
                import reference_iron
                reference_iron.punch(actor, watcher, string, defender=="iron-built", survival_observer)
                return
            if defender == "iron-damage":
                import reference_iron
                reference_iron.trial(directory, console, actor, watcher)
                return
            if survival_observer:
                watcher.move(1026.5, 4, 1034.5)
                actor.send(bytes([3]) + string("/gamemode Watcher 0"))
                watcher.pump(.4)
                assert (3, 0) in watcher.reasons
            reference_snowman.duel(actor, watcher, target, distance, seconds, defender)
            return
        if scenario == "golem-trail":
            import reference_snowman
            reference_snowman.offset_trial(actor, watcher)
            return
        if scenario == "golem-climate":
            import reference_snowman
            reference_snowman.trial(actor, watcher)
            return
        if scenario in ("wet-rain", "wet-water"):
            from reference_mob_fire import wet
            wet(actor, watcher, wet_species, scenario == "wet-water")
            return
        if scenario == "cow-fire":
            from reference_mob_fire import run
            run(actor, watcher, roof)
            return
        if scenario == "winter-thaw":
            from reference_winter import thaw
            thaw(actor,watcher)
            return
        if scenario == "winter-tools":
            from reference_winter import harvest
            harvest(actor,watcher,string)
            return
        if scenario == "winter-load":
            from reference_winter import reopen
            reopen(actor, watcher)
            return
        if scenario in ("winter-wet", "winter-clear"):
            from reference_winter import survey
            survey(actor, watcher)
            return
        if scenario == "storm-fire":
            from reference_lightning import watch
            for peer in (actor, watcher):
                peer.watch_fires = True
            watch(actor, watcher, fire=True)
            return
        if scenario == "storm-rescue":
            from reference_lightning import rescue
            rescue(port, actor, watcher, string, directory, strike_offset, canopy)
            return
        if scenario in ("ordinary-fuse", "charged-fuse"):
            from reference_lightning import fuse
            fuse(actor, watcher, string, charged=scenario == "charged-fuse")
            return
        if scenario in ("lightning", "lightning-life", "lightning-injury"):
            from reference_lightning import watch
            watch(actor, watcher, scenario != "lightning", injury=scenario == "lightning-injury")
            return
        if scenario in ("fields", "sunburn"):
            import reference_precipitation
            if scenario == "fields":
                reference_precipitation.farm(actor, watcher, string)
            else:
                reference_precipitation.sunburn(actor, watcher, string)
            return
        if scenario in ("exposure", "slab", "dry-control"):
            import reference_precipitation
            reference_precipitation.duel(actor, watcher, string, roof, scenario == "slab")
            return
        if scenario == "nether-rain":
            print("Wet save Nether arrival", watcher.login_dimension, watcher.reasons, flush=True)
            return
        if scenario.startswith("thunder-"):
            actor.pump(2.3)
            watch_saves(actor, directory, console, 5)
            return
        if scenario == "samples":
            watch_saves(actor, directory, console)
            return
        if scenario in ("sleep", "storm"):
            bed(actor, watcher, string, scenario)
            return
        if scenario == "nether":
            actor.send(bytes([3]) + string("/toggledownfall"))
            actor.wait(lambda:(1,0) in actor.reasons)
            watcher.pump(1)
            print("Nether subscriber",watcher.login_dimension,watcher.reasons,flush=True)
            watcher.close()
            replacement = type(actor)(port, "Watcher")
            try:
                replacement.wait(lambda:replacement.position is not None)
                replacement.pump(.5)
                print("Nether rejoin midrain",replacement.login_dimension,replacement.reasons,flush=True)
            finally:
                replacement.close()
            return
        if scenario == "rain":
            assert all((1, 0) in p.reasons for p in (actor, watcher))
            return
        assert all(not p.reasons for p in (actor, watcher))
        started = time.monotonic()
        if scenario != "cycle":
            actor.send(bytes([3]) + string("/toggledownfall"))
        for peer in (actor, watcher):
            peer.wait(lambda: (1, 0) in peer.reasons, seconds=16)
            print("Rain starts", peer.entity, round(time.monotonic()-started, 3), peer.reasons, flush=True)
        late = type(actor)(port, "Late")
        try:
            late.wait(lambda: (1, 0) in late.reasons)
            print("Joined during rain", late.entity, late.reasons, flush=True)
            if scenario == "cycle":
                return
            # Let the rain settle before timing the transition back to clear skies.
            actor.pump(5.2)
            started = time.monotonic()
            actor.send(bytes([3]) + string("/toggledownfall"))
            for peer in (actor, watcher, late):
                peer.wait(lambda: (2, 0) in peer.reasons, seconds=12)
                print("Rain ends", peer.entity, round(time.monotonic()-started, 3), peer.reasons, flush=True)
        finally:
            late.close()
    finally:
        watcher.close()
