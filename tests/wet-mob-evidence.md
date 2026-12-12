# Rain, water and hostile creatures

Run `python3 tests/reference_gameplay.py /path/to/server.jar --weather wet-rain --wet-species 61` with the original 1.2.5 server (SHA-1 `d8321edc9470e56b8ad5c67bbd16beba25843336`). Repeat with `wet-water` and species 58, 92 and 97. Each trial uses a disposable flat world and two synthetic clients, with the default Easy weather difficulty.

Both clients saw rain. An uncovered blaze sent 20 hurt statuses, at approximately half-second intervals, and death immediately after the final hurt. A pumpkin-built snow golem sent four hurt statuses followed by death. The glass roof kept them unharmed for the 1.4-second control before the keeper flooded the pen. The water trials produced the same totals. A cow remained unharmed with either exposure. An enderman took damage and escaped the pen in both cases, sometimes teleporting and taking more damage afterward. The witness reads continuously for timing, while the keeper drains its socket afterward.

Rust TCP tests compare both peers during the first two damage events, check the saved blaze or snow golem health, then resume after restart with a returning and a new observer through death. Separate checks cover enderman hurt and displacement in both trials. Existing cow trials cover fire and rain. Enderman escape distance, destination selection, water movement and exact timing after teleport remain approximate. No genuine client verification.

## Snow golem climate and harvest

The same original server, synthetic players and seed 12529 were used for two additional trials.

* `--weather golem-climate` uses a dry daytime Overworld with a pen for every saved biome ID from 0 to 22. Both peers tracked 23 pumpkin builds on grass. Snow layers appeared for 0, 3–5, 7, 9–13 and 18–20. The builder dug out the layer in biome 20 and both peers saw air followed by fresh snow. Biomes 2, 8, 17, 21 and 22 produced four hurt events and death. Golems in 1, 6 and 14–16 stayed healthy with no snow.
* `--weather golem-trail` places native golems near block boundaries in forest pens. At the precise corner four cells filled. With X offsets of 0.24 and 0.26, three runs showed four and two cells respectively, consistent with sampling a quarter block to either side. Golems can move before observation. One 0.31 trial covered four cells instead of two. Layers appeared on leaves, glowstone, planks, stone and TNT. Glass, ice and lower stone slabs stayed bare.

The Rust multiplayer test builds golems on either side of a forest and desert boundary. Two players witness the new layer, its renewal after digging and the desert golem's hurt and death. A returning player and a new visitor check both biomes, snow, metadata and light after restart. A focused unit test covers an offset across four chunks, a biome edge, glass, leaves and occupied cells. Snow deposition shares the snow item support rule. Exact trail sampling during fast motion, altitude effects and an actual Nether or End visit with a golem remain unverified.

## Snow golem targets and projectile packets

Repeat `--weather golem-duel --golem-target 54` in the original nighttime fixture, varying the egg ID. Both peers saw throws at skeletons, spiders, zombies, zombie pigmen, endermen, cave spiders, silverfish and blazes. Trials with a creeper, slime, ghast, magma cube and cow had no throws. Tall targets were penned with an opening at head height. Most other mobs had an open field. These observations cover first target acquisition in isolation, without resolving priorities among crowds or retaliatory behavior.

For a zombie six blocks away the first shot arrived about 0.1 seconds after egg use and the following launches were about one second apart. Both peers saw type 61 with data zero and separate entity velocity. The shooter ID remains internal to Rust for collision checks. A Rust TCP regression checks the creeper control before a zombie pigman arrives, then requires three matching launches, the data field, separate velocities and cadence from both peers.

## Golem snowball trajectory, impact and attribution

* Add `--golem-range 3`, `6`, `8`, `10`, `11` or `12` to the nighttime zombie trial. Stationary golems threw across 10 blocks and remained quiet at 11 and 12. In a six-block trial with `--golem-seconds 45`, 45 initial velocity packets averaged (119, 354, −12595) with sample deviations (1088, 962, 1102). Mean vertical velocity was −1445 at three blocks and 1185 at eight blocks over 18 launches each. The original at rest launched at Y 173 in wire units. A freshly constructed golem at the same ground level launched at 175.
* The aim curve, gravity and random deviation are estimates. Rust samples a bounded spread using the world seed and projectile ID for replay. Exact random samples, moving target prediction, altitude and paths after long flights remain open.
* The original zombie and zombie pigman reacted to hits, moving away. An enderman displaced without reporting hurt. Rust now uses a nonplayer recoil source for golem shots. A player gets no XP, player-only drops or combat credit merely for making a snow golem. Earlier valid player damage retains its ordinary credit window.
* In `--weather golem-blazes`, players build defenders against native blazes with 3 and 4 HP. A hit killed the 3 HP blaze. The 4 HP blaze survived one hit and died after a second. Both peers saw hurt before death with neither XP nor blaze rods. The original can fire back, and one trial ended with the second blaze still alive and a snowball drop from the fallen defender. Repeat if shots miss. Mob retaliation against the thrower remains a gap in Rust.
* Two-player Rust tests cover a stationary target at 11 then 10 blocks, matching shots, recoil without health loss for a pigman, a 4 HP blaze requiring two hits and yielding no rods or XP, and an enderman moving away without hurt. The precise original enderman dodge distance and behavior without an escape destination are open.
