# Village residents

Run `python3 tests/reference_gameplay.py "$JAR" --resident-census`. The
original 1.2.5 server generated a flat village on seed 12529 near
(-280, 5, 286). Its saved region contained 19 adult villagers. There
were 11 with profession 0, and two each of 1, 2, 3 and 4. Both residents
with profession 3 stood on cobblestone within four blocks of paired
furnaces and a chest. Profession 0 occurred at simple cottages. The
survey observes moving villagers after generation, so those coordinates
are samples of occupancy, not exact initial spawn cells.

Two independent protocol 29 peers observed the integer profession field
at index 16 and age 0 at index 12. The Survival player right-clicked a
nearby villager with an empty hand. No window or hurt packet followed.
A bare-hand punch produced status 2 for both observers.

Rust places one adult of profession 0 per ordinary cottage at generation
time. `KousakaResidents` version 1 applies to untouched generation cells.
Old cells without a marker and village footprints touching them stay
unpopulated. Loading a saved column reads its entities without adding or
restoring residents. One regression verifies a pre-upgrade cottage and
a player edit remain byte-identical when generating neighboring rooms.
Another verifies that a deliberately vacated cottage remains empty.

The Rust Survival pair at seed 12613 used and punched a villager in the
nearest cottage, checked shared metadata, restarted, and inspected the
saved region after each run. Exactly three residents remained with
health 19, 20 and 20. The original server also loaded the stopped Rust
fixture. Two peers saw the three profession 0 villagers, with matching
right-click and punch behavior. To repeat the transfer, set
`KOUSAKA_QA_RESIDENT_FIXTURE` to a new directory path during
`cargo test --locked -- three_cottage`. Pass that path to
`tests/reference_gameplay.py "$JAR" --resident-import`. These checks use
synthetic peers. Population density and the arrangement of houses differ
from the original village. Specialist buildings and village-wide AI
remain separate work.
