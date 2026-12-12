# A pig leaving a pressure plate

The Windows and Linux suites for c0bca41 both timed out after Farmhand selected wheat during `a_thrown_diamond_holds_a_wooden_plate_and_pigs_operate_stone`. A Windows replay reproduced the timeout, as did the third Linux replay with position tracing.

On tick 43 of that replay, the pig reached (8.91152663120695, 4, 11.63052768527113). Its southern edge at Z=12.08053 was outside the stone plate trigger beginning at Z=12.125. The iron door at (9,4,12) had closed across that edge. Farmhand held wheat at (11.5,4,6.5) and remained the visible target. A northward step of about 0.054 could not remove the full overlap of about 0.081 at once. The previous clearance test rejected every intermediate step until the timeout.

The new regression seeds that exact state and checks that both protocol players see the pig follow the wheat while the door stays closed. It timed out before the correction. Ground movement now permits only steps that strictly reduce existing door penetration on the same level. Spawn checks, entering from outside a door, movement into other blocks and pressure plate timers are unchanged.

In two original 1.2.5 trials the pig moved from the same position translated by 1024 on X and Z. It briefly pressed the plate again. A third trial omitted the plate to hold the iron door closed. Both Java clients saw the pig escape and approach the wheat while the door kept metadata 1. The Rust change addresses the stalled movement. The exact paths and transient plate state can differ.
