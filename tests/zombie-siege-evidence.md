# Zombie pursuit in protocol 29

These are two synthetic connections to disposable 1.2.5 server worlds. No
client visual check was performed. Reproduce with
`python3 tests/reference_gameplay.py "$JAR" --weather siege-hp4 --storm-difficulty 1`,
varying the scenario and difficulty below. An imported villager at
(1031.5, 4, 1028.5) has a stone back wall. The first peer spawns a zombie
seven blocks down the lane. Both peers collect status, movement and effects.

| Original scenario | Observation |
|---|---|
| siege-hp4, Easy and Hard | First strike caused villager statuses 2 then 3. |
| siege-hp5, Easy and Hard | First strike caused status 2 alone. One Easy repeat recorded immediate velocity (4, 2886, -2976) then an upward move. |
| siege-both, Hard | The Survival player three blocks from the zombie took 6 health per hit one second apart. A run with the Creative actor in the lane also saw the villager hit after player death. |
| siege-both-far, Hard | The eight-block Survival target was hit first despite the closer villager in the opposite direction. |
| siege-wood, Hard | In two trials a villager crossed a wooden door, with two 1003 effects from its upper half, before being hit. |
| siege-iron, Hard | Closed door and villager both unchanged. |

The Rust test in `interop_tests::siege` puts the zombie and villager in a
similar lane. Both players observe pursuit, a lethal four-health hit and
a five-health survivor's knockback and second hit. Non-player hits use
the same entity source path as retaliation against golems. This gives
no player credit. Existing golem defense, zombie pursuit and fleeing tests
remain in the regression set. General village pathfinding and exact crowd movement remain open. Native villagers
sometimes ran past their attacker to escape the dead-end lane.

## Closing a door during pursuit

Run `--weather siege-shut-player --storm-difficulty 3` more than once.
After the zombie starts toward a Survival player, a Creative peer shuts a
wooden door across the lane. Initially shut wood and iron controls
(`siege-wood-player` and `siege-iron-player`) did not attract attacks. With
the door shut during pursuit the original server emitted irregular 1010
effects at the upper half. Both Easy and Normal runs preserved both door
halves through 17 seconds. Several Hard runs also stopped early. Two
successful Hard runs recorded 18 and 11 knocks respectively, then 1012
and 2001 with data 64 at the upper block 13.50 and 13.60 seconds after
closure. Both peers saw both halves turn to air, one dropped wooden door
(324) at the base, then the runner took 6 per hit one second apart.

Rust keeps the prior target in memory only. A single intact closed wood
door must interrupt the sight line while chasing a previously seen player
or villager. The chase ends on target loss. Another visible target can
supersede it. Opening the door or knocking the zombie back resets progress. Only Hard can break the door. A continuous near-door attempt uses 240
ticks and approximate knock frequency. Exact odds of abandoned attempts
and path searches around obstacles remain unknown. A player standing
very close to the opposite side occasionally took early melee damage on
the original server. Rust does not grant melee through a closed door.

Two Rust clients use a lever to open a door and close it during pursuit.
They check the knocked-on but intact Normal wooden door, silent Hard iron
door, and Hard wooden breach. Both see both halves go, one door drop, both
upper-cell effects, the subsequent player hit and the removal and drop
of an imported torch attached to the upper half. Fresh login after a
restart verifies block state and relighting in each case. The imported
torch tests attachment cleanup only.


## Villagers crossing wooden doors

Run `--weather siege-rooms` to observe seven roofed stalls opening into
an outdoor area at night. On the original server all seven residents
opened a wooden door during a 40-second observation. The first 1003
effect came from the upper block as the villager approached, usually
around 0.7 to 1.1 blocks from the door center. A second 1003 came from
the same location one second later and the door shut. A shorter repeat
in the checked-in harness recorded the same pairs on both clients.
Timing of the initial approach varies. The `-iron` variant had no door
events. The `-open` and `-power` variants recorded villagers closing
initially open doors, including doors beside powered levers.

The Rust pair in `interop_tests::village_doors` watches a villager spawned
by egg walk through, then checks both sounds, both hinges, prior open
state, removal during the crossing, a closed iron control and restart.
A second-hinge failure exposed a villager pinned against the open panel.
A short centering step now lets the villager clear it on the first pass.
The traversal runs on existing movement decisions with a supported exit.
Wooden doors close 20 ticks later. Active crossing timers are in memory
only. Stopping midway can leave the door open. Shared passage by a crowd,
selection of shelter, village boundaries and exact wandering remain open.
