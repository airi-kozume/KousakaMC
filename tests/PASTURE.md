# Livestock after terrain generation

## Original server

Run `python3 tests/reference_gameplay.py "$JAR" --pasture 1-grass-night` for a pair of observers on a native Plains field. Substitute one of the profiles below to vary the terrain and light. Both visitors watched two 400-tick periods in already populated chunks. Counts vary. No graphical client was used.

| Profile | Observed results |
| --- | --- |
| 1-grass-night | Six chickens and four pigs in one run, four chickens in another. Block light 0 and sky 15 at midnight. |
| 1-grass-day | Eight animals from all four livestock species. |
| 1-roof9-night | Eight pigs, four cows and four chickens below a glowstone ceiling. Both clients saw block light 9 and sky 0. |
| 1-roof8-night | Raising the glowstone one block yielded light 8 and sky 0. No births in three runs. |
| 1-dirt-night | No observed animals on dirt. |
| 1-mix-day | Two pigs and one sheep in view, all on grass in stripes of grass, dirt, mycelium and stone. |
| 12-cover-day | Two of four sheep stood in tall grass. |
| 12-patch-day | Two sheep stood on snow layers, one on a yellow flower and one in air, all over grass. |

The sky values are the light nibbles from the chunk, before the time-of-day adjustment. These tests support a threshold of 9 on either stored light channel. Fully covered tall grass, snow and yellow flower fields produced no shared births in the individual trials. Some mixed fields also gave no animals.

## Implementation and replay

Normal livestock and mooshroom attempts search down through a roof for grass with enough stored light and headroom. A trial in tall grass, a yellow flower or one layer of snow also looks for nearby open space. The four-block search radius is an estimate. Pack geometry, attempt rate, other plants and individual species frequencies still need investigation. Wolf, ocelot and hostile light rules are separate.

Run `cargo test --locked midnight_pasture -- --nocapture`. Two Survival players on an open field at midnight compare the lit and shaded locations. A seeded animal pass tests lamp levels 8 and 9 alongside dirt, mycelium, tall grass, a dandelion and snow. Both players receive the same four pig IDs at the same locations, including the one under the brighter ceiling. The test reads the saved native pigs and a returning player sees all four after restart. The seed controls the draw independently of the normal clock.
