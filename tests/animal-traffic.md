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
