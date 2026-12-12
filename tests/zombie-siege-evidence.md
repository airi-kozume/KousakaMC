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
remain in the regression set. General village pathfinding, opening doors
as a villager and exact crowd movement are still open. Native villagers
sometimes ran past their attacker to escape the dead-end lane.
