# Architecture

The [crate boundary guide](../verification/guardrails/crate-boundaries.md)
lists the crates and their permitted dependencies. Each library exposes its
interface from its own `lib.rs`. The [fisher binary](../../crates/fisher/)
wires those libraries together.

- [Rules](../../crates/rules/) represents positions and plays legal moves.
- [Search](../../crates/search/) searches positions and evaluates them.
- [Deepening](../../crates/deepening/) schedules depths and handles limits.
- [UCI](../../crates/uci/) interprets commands and reports search results.
- [Tablebase](../../crates/tablebase/) reads and probes Syzygy tables.

See the [glossary](../../GLOSSARY.md) for terms used across the crates and the
[decision records](../decisions/README.md) for decisions that shape them.
