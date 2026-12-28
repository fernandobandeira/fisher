# Independent assets

The port adds no expected value of its own. It is judged against values that were in the repository at the pin, chosen by people and agents who did not write the port, and against references that answer the same question a different way.

## Two kinds of witness

**From outside both engines.** A published result or another implementation. It can catch a fault the port copied from the control.

**From the control.** The control's own output at the pin. It shows that the port diverged. It cannot show that both are wrong, and the port's authors read the control's source while writing it, so a copied fault passes every comparison of this kind.

Each line of the [parity checklist](parity.md) says which kind it rests on. A claim that rests only on the control says so.

## From outside both engines

| Asset | Where it came from | What it judges |
|---|---|---|
| [`verification/expectations/perft/perft.epd`](../../verification/expectations/perft/perft.epd) | Published perft counts for six positions, chessprogramming.org | Legal move generation. The bounds on each position's bench count |
| [`verification/expectations/position-hash/polyglot-keys.tsv`](../../verification/expectations/position-hash/polyglot-keys.tsv) | Published keys of the Polyglot book format | The position hash |
| [`verification/expectations/mate-in-two/mate-in-two.tsv`](../../verification/expectations/mate-in-two/mate-in-two.tsv) | Published mates in two from the Lichess puzzle export | Mate distances and best moves of exact search |
| shakmaty 0.30.3 | An independent rules library. The control uses it as a development dependency. The port asks it through the `blood-rules-witness` program in [`blood/oracles/reference/`](../oracles/reference/Cargo.toml), pinned to the same version | Legal moves, resulting positions, check, hashes on seeded games |
| [`verification/expectations/past-the-horizon/`](../../verification/expectations/past-the-horizon/README.md) | Hand counts, a plain minimax written on python-chess, and the published mates | Root scores of exact search |
| [`verification/expectations/syzygy/`](../../verification/expectations/syzygy/README.md) and the tables in [`verification/fixtures/syzygy/`](../../verification/fixtures/syzygy/README.md) | Two independent table readers over published suites and random positions, with the published sha256 of each table. The larger tables are downloaded and checked against the same manifest | WDL and DTZ probes, broken tables, the Syzygy options |
| [`verification/fixtures/pondering-replays.tsv`](../../verification/fixtures/pondering-replays.tsv) | The 24 schedules exported from the pondering model under `verification/models/` | The order of replies in the session |
| The SPRT bounds of -10 and 0 Elo | Fixed in the [evidence rules](../../docs/verification/evidence.md#claims-of-strength) before play | Whether the candidate plays weaker than the control |

Exact search is the search with selective search off, an empty transposition table and no tablebase. The witnesses above judge search correctness on that path only. Search with default options is judged only against the control.

## Mixed

| Asset | What is mixed | What it judges |
|---|---|---|
| [`verification/expectations/uci/sessions/`](../../verification/expectations/uci/sessions) and the `sessions/` directory of each feature | Command handling was written from the UCI specification and owner decisions. Lines that carry search output, such as scores, node counts and variations, were staged from the control | What the executable answers on standard output |
| The control's test programs, unchanged: [`crates/fisher/tests/transcripts.rs`](../../crates/fisher/tests/transcripts.rs) and [`crates/fisher/tests/bench.rs`](../../crates/fisher/tests/bench.rs), built from the pinned commit and pointed at the candidate | They replay the transcripts above, and also hold expectations taken from the control | Everything those tests assert about the executable |
| The FEN comparison in [`scripts/checks/fen-comparison/`](../../scripts/checks/fen-comparison/README.md) | Two reference readers in the control's test code, which hold their positions in shakmaty and not in the engine's `rules`. The generator and its commands are the control's. Readers that are wrong in the same way agree | Whether the candidate accepts, rejects and reads 174,000 generated `position` commands as those readers do |
| [`verification/expectations/fen-verdicts/`](../../verification/expectations/fen-verdicts/README.md) | Stockfish 19 gave the verdict on each staged FEN. The wording of each rejection is the control's | FEN verdicts and the reason given for a rejection |

Every file under `verification/expectations/` starts with its source and the date it was taken. Read that header before citing a file as a witness from outside both engines.

## From the control

| Asset | What it is | What it judges |
|---|---|---|
| [`verification/expectations/legal-move-order/moves.tsv`](../../verification/expectations/legal-move-order/moves.tsv) | The order in which the control's `rules` lists legal moves, staged from the control's own output | Legal move order, which the search's node counts depend on |
| The bench signature in [`crates/bench/tests/signature.rs`](../../crates/bench/tests/signature.rs) | Six position counts, 13017, 102899, 3617, 25108, 47000 and 73100, and their total, 264741 | Whether the port reaches the same nodes. The evidence rules call this source "the previous revision" |
| The control executable built at the pin | The other side of every differential comparison in `blood/compare/`, and of `blood/fisher/check-input` and `blood/oracles/tablebase-timing` | Reports, variations, scores and node counts on inputs no file stages, replies to redirected input, and the move returned from a tablebase root |
| The control's judges, unchanged | [`strength/tools/clocked-sprt`](../../strength/tools/clocked-sprt.md), [`strength/tools/check-clock-match`](../../strength/tools/check-clock-match), [`strength/tools/check-ponder-match`](../../strength/tools/check-ponder-match) and the series validator, with the pinned fastchess build | Games between the two engines |

## Keeping them independent

- No file under `verification/` changes on the `blood` branch. `blood/check` compares those paths with the pin. [`blood/oracles/transcripts`](../oracles/transcripts) does not trust the working tree: it unpacks the control's tests and expected values from the pinned commit with `git archive`.
- A port author who needs a value that no file stages asks a witness from outside both engines, or records the claim as untested in the [open gaps](parity.md#open-gaps). The port's own output is never copied into a test as the expected value.
- When the port and a reference disagree, the test fails and work stops, as the [evidence rules](../../docs/verification/evidence.md#when-a-reference-disagrees) say. The port is not changed to match until the position is settled.
- When the port and the control disagree, treat it as a fault in the port, unless a witness from outside both engines agrees with the port. That case is a finding about fisher and goes to the owner.
