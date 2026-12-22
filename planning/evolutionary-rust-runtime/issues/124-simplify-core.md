# 124 — Make Core as simple as the product needs

Status: needs-info
Blocked by: none

Core has about 100,000 lines of production Rust and as many lines of tests. Every later host builds on
it, so it is simplified before the Desktop cutover.

For each subsystem, decide what a person using Bittery would lose if it were simpler, then keep only
what is worth its size. Start with recovery export and repair, cross-Account Move, attachment and
image staging, native Travel propagation, the contract generators, and duplicated operation flows on
Client and Server.

Not negotiable: keys stay in Core, accepted work is never lost or applied twice, and Lock really
drops the keys.

## Done when

The agreed cuts are made, the remaining behaviour is tested at the public Runtime interface instead of
through internals, and both CI commands pass.
