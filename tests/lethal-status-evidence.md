# Hurt and death on direct hits

The original 1.2.5 server was run on Easy at night with one imported
one-health subject, a Creative player at two blocks and an independent
observer at four blocks. For each of the 23 non-dragon species currently
tracked in the Rust server both peers saw entity status 2 followed by
status 3 on the same ID. The actor used an empty hand against sheep,
cows, chickens and villagers and item 276 against the rest. Two negative
controls used an empty hand against zombie and pigman. Both targets
survived, with just status 2 on both connections.

Repeat an individual control with
`python3 tests/reference_gameplay.py "$JAR" --weather siege-fist --melee-mob 57`.
Use `siege-melee` for the equipped case. The numerical species list is in
`tests/reference_lethal.py`.

The two Rust tests in `interop_tests::lethal` replay all 25 pairings over
TCP. Status 3 is awaited first so a missing, duplicated or late status 2
cannot satisfy the ordering check. The lethal decision uses the resulting
health after armor. This comparison covers direct melee only. The dragon
part path, environmental damage and player-owned projectiles retain their
separate behavior. No client rendering was checked.
