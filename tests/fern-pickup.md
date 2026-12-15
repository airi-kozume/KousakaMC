# Fern item spawn and collection

Run `python3 tests/reference_gameplay.py "$JAR" --meadow pickup` against
a local 1.2.5 server. On disposable flat grass, a Survival player plants
a fern in their own cell at (1032,4,1032), switches to shears and cuts
it. A second Survival player watches from three blocks away. Each cut
uses the fern picked up after the previous one. The cutter starts with
a single fern and undamaged shears.

Both observers received item spawn (0x15) for stack (31,1,2), followed
by collect (0x16) naming the same entity and the cutter. Both saw the
same item IDs across eight consecutive cuts. The cutter's shears gained
one damage per cut. In the initial run the local receive gaps were
0.457–0.501 seconds. Two repeats confirmed the order on all 16 cuts
with gaps of 0.461–0.552 seconds. These are elapsed times at the two clients, with
network and scheduling effects. The replay checks ordering and identities
without requiring an exact delay or any particular order relative to
block and inventory updates.

The observers read concurrently during each pickup. This establishes
the order seen on two ordinary connections. It does not reproduce a
paused Rust observer or determine the cause of any historical timeout.
