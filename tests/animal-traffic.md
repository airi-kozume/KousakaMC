# Vehicles and livestock

Set `KOUSAKA_QA_ANIMAL_CONTACT` while running
`cargo test --locked livestock_deflect`. With the original 1.2.5 server,
use `python3 tests/reference_gameplay.py <jar> --rails livestock-boats --rail-world <directory>/hulls`
and repeat with `livestock-cargo` and the `cargo` directory.

Both servers ran two eight-lane courses with paired players and a fresh
observer. Rust reopened the saves and checked animal metadata, surviving
vehicles and boat parts. Two raised lanes kept the empty controls away from
animals wandering after the first contact.

* A hull launched at 0.2 survived contact with a pig. Launches at 0.21,
  0.26 and 0.4 broke against a pig, sheep and cow respectively, releasing
  nine separate planks and six sticks. The clear 0.4 control survived.
* Empty storage carts rolled back away from the animals. The faster
  clear lane reached the unpowered brake. Neither storage carts nor boats
  took animal passengers. Later cart stops vary with animal movement.
* The collision query reuses the living body's existing half dimensions.
  It checks loaded creatures except the dragon. Tests measure the response
  of vehicles. Exact animal recoil and all species-specific differences
  remain unverified. No genuine-client visual checks were performed.

## Animal passengers

With the same export variable, run `cargo test --locked moving_passenger_carts`.
Start the original with `--rails livestock-seats --rail-world <directory>/seats --export-rails <new-save>`
then repeat using `--rails livestock-return --rail-world <new-save>`.

Three players observed eight passenger carts. Both servers seated pigs,
a sheep, a cow and a chicken. Each rider carried entity flag 4. There was
no attach packet for an animal. A fresh observer saw the six stopped
riders at packed X=229, Y=134 over carts at Y=144. A launch of 0.104 on
level track missed the boarding threshold, while 0.105 collected the pig
and carried it into the next chunk. This brackets a speed of 0.1 after
rail damping. Faster carts can physically strike the animal and stop
before boarding.

A player could take an animal's seat. A wounded pig stayed aboard,
dying freed the cart for the player, and breaking another cart freed
its pig. After a clean restart, seven carts and seven animals returned
as separate entities with no seated flags. This also matches a separate
Rust eviction check with eight occupied and control pairs before damage.
A moving cart can pick up a nearby animal again.

The server uses transient associations. It moves passengers with their
cart and retains their other AI decisions. Exact in-flight offsets for
already connected viewers, mounted pathfinding, unusual species, damage
recoil and genuine client rendering have not been established.

## Villagers in passenger carts

Run `cargo test --locked trains::village` for two protocol observers.
The original 1.2.5 black-box comparisons use disposable flat worlds.

```sh
python3 tests/reference_gameplay.py <jar> --shelter carts
python3 tests/reference_gameplay.py <jar> --guardian-watch 180 --guardian-sample carts
```

* At night, three villagers on foot entered their lanes' shelters. Three
  seated villagers kept flag 4 and packed Y=134. Their packed Z offsets
  from the chunk edge were 240, 393 and 393. Neither observer saw door
  effect 1003 in the seated lanes, including the cart stopped immediately
  outside the entrance. A boat striking a seventh villager dropped three
  planks and two sticks. Rust starts in daylight and switches to night
  after boarding. Before the fix, Rust opened the near door (metadata 5).
* Two observers on the original server saw all 62 residents mounted across
  four separate plots with 21 wooden doors each. One run produced a wild
  iron golem in each 16-resident plot after about 32 and 147 seconds and
  none in either 15-resident plot. This supports counting seated villagers.
  A finite run cannot establish the exact threshold or spawn rate. A prior
  trial with closer plots had a birth between plots, so the final layout
  separates their centers by at least 94 blocks.
* Rust replays a fixed guardian opportunity with 15 and 16 riders and
  checks that only the latter yields a wild golem. General mounted AI,
  mid-passage boarding and client rendering remain unverified.
