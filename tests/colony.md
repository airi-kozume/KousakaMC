# Silverfish block interaction

Use the original dedicated server in the disposable paired harness.

```sh
for trial in alarm quiet remote ten eleven stone cobble brick mossy plank
do
    python3 tests/reference_gameplay.py "$JAR" --difficulty 1 --infested "$trial"
done
cargo test --locked colony::
```

The original Creative keeper released a silverfish with a spawn egg.
Only the keeper hit the animal. A second player independently collected
the block changes, new entity IDs and spawn coordinates. The hit
released between one and four additional occupants in different runs
around four infested blocks. The keeper's first block change arrived
roughly 1.05 seconds after the hit. The quiet control stayed intact.
Separate trials with a single host five and ten blocks east or west
succeeded. Eleven blocks east stayed intact with the animal confined.
The observer drains its queue after the actor, so only the actor's
timestamps are used for timing.

In glass-capped chambers a single silverfish disappeared and changed one
wall into block 97. Stone produced data 0, cobblestone 1, and both plain
and mossy stone bricks 2. Planks remained unchanged over the observation
period. The cap keeps the animal from hopping out before it hides.

The Rust players use random seed 394 to exercise a host across a chunk
edge. They compare block data, shared occupant IDs, timing, persistence
and the disabled control. The admin option `silverfish_blocks` defaults
off for existing builds. Mining an infested block still releases its
occupant. The horizontal boundary has direct evidence on one axis.
Vertical reach, the search order, random odds and targeting during
combat are provisional. Only loaded chunks participate in a call.
Blast behavior and other sources of infested stone remain open.

## Stronghold stone

Run `python3 tests/reference_gameplay.py "$JAR" --fort-survey`.
Two original clients visited seed 12529 near (-615, 673) in separate
new worlds on two runs. In both surveys their shared 107 chunks at
Y 6 through 54 included 12 frame blocks, 466 bookshelves and these
masonry counts.

| Block | Data | Count |
| --- | --- | --- |
| Stone brick | 0 | 9,219 |
| Mossy stone brick | 1 | 5,467 |
| Cracked stone brick | 2 | 3,625 |
| Infested brick | 2 | 946 |

KousakaStrongholds revision 2 uses rounded sample proportions for
new stronghold shells. This is a single complex, so the frequencies
are estimates and include any other masonry inside the sampled volume.
The independent layouts, room sizes and coordinates still differ.
A revision 1 cell retains its earlier palette even across a previously
unvisited chunk boundary. Two Survival clients in Rust seed 12613 mine
the host at (445, 27, -434), see one matching silverfish, then reopen
the world to check the cavity and live mob.
