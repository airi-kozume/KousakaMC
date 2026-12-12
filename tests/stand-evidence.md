# Brewing stand follow-up

The original server compared eight further rows in
[brewing-observations.tsv](brewing-observations.tsv). Replay any row with
`python3 tests/reference_gameplay.py "$JAR" --brew-matrix reagent first second third`,
using the first four numbers. One Survival player put three potions and
a reagent in the stand and a second connection watched the final stack
metadata.

A fermented spider eye in a stand with splash bases 16384, 16416 and 16448
produced 24584, 24616 and 24648. Gunpowder did nothing to the three already
corrupted splash potions 24588, 24584 and 24586. In a mixed batch, damage
8197 changed to 16389 while 24588 and 24586 stayed unchanged.

The Rust replay `cargo test --locked -- three_bottle_batches two_alchemists`
checks the 37-row table and reopens seven working stands from two clients.
It includes gunpowder remaining untouched beside the three corrupted
bottles. The original probes used injected damage values and do not
establish that every input can be obtained in normal Survival.
