# Architecture

The port keeps the control's shape: one Blood package for each engine crate, the same permitted dependencies, and a `fisher` package that only wires the others together.

## Packages

| Package | Mirrors | What it does | May depend on |
|---|---|---|---|
| `rules` | `crates/rules` | Represents positions and plays legal moves | nothing |
| `tablebase` | `crates/tablebase` | Reads and probes Syzygy tables | `rules` |
| `search` | `crates/search` | Searches positions and evaluates them | `rules`, `tablebase` |
| `deepening` | `crates/deepening` | Schedules depths and handles limits | `rules`, `search`, `tablebase` |
| `uci` | `crates/uci` | Interprets commands and reports search results | `deepening`, `rules` |
| `bench` | `crates/bench` | Prints the bench signature | `deepening`, `rules`, `uci` |
| `fisher` | `crates/fisher` | The executable, with entry `fisher.main` | `bench`, `deepening`, `uci` |

The dependencies are the `ALLOWED` table of [`scripts/checks/check-crate-boundaries`](../../scripts/checks/check-crate-boundaries) at the pin, copied into [`blood/guards/source.py`](../guards/source.py). `crates/xtask` has no package: its glossary and interface checks read Rust source, so their counterparts are guards under `blood/guards/` (see [gates](gates.md#guard-counterparts)).

[`workspace.blood`](../workspace.blood) pins Blood 0.0.25 and lists the seven members. Each `package.blood` names its package after the crate and uses that name as its root namespace. A dependency that reads files is declared with the filesystem capability, as `search` declares `tablebase` with `caps: [.Fs]`.

Sources outside the seven packages are separate workspaces and no engine package can depend on them: the witness drivers under `blood/oracles/rules/` and `blood/oracles/search/`, the Rust witness program under `blood/oracles/reference/`, and the rules probe template `blood/compare/rules-probe.blood.in`.

## Interfaces

A package's interface is its `pub` declarations. Print them from `blood/`:

```sh
blood map --sig rules              # every public signature in a package
blood show --sig rules.legal_moves # one symbol
```

Each producer wrote its signatures to its ticket before implementing them, so dependent packages could be written at the same time. The source is the record. The tickets say what was agreed.

| Package | Declared on | Public declarations |
|---|---|---|
| `rules` | `fisher-38nd`, `.1` | `Position` and `Move` as `Copy` structs. `starting`, `from_fen`, `parse_fen`, `fen`, `legal_moves`, `play`, `after_null_move`, `is_in_check`, `position_hash`, `halfmove_clock`, `castling_rights`, `has_castling_rights`, `en_passant_square`, `is_insufficient_material`, `move_text`, `side_to_move`, `piece_at` |
| `tablebase` | `.3`, `.14` | `Tablebase`, a linear value that must be closed. `open`, `close`, `wdl_count`, `dtz_count`, `largest_piece_count`, `probe_wdl`, `probe_dtz`, and `open_checked`, `probe_wdl_checked`, `probe_dtz_checked` for callers that must tell a missing table from an invalid one |
| `search` | `.4` | `Score`, `Variation`, `SearchResult`, `FinishedResult`, `DepthResult`, `MoveOrderMemory`, `TablebaseProbing`, `PreparedTablebase`, `TranspositionTable`. `minimax`, `minimax_variations_until_interrupted`, `minimax_variations_with_tablebase`, `move_order_memory`, `with_selective_search`, `prepare_tablebase`, `tablebase_probing_default`, `changes_probing`, `transposition_table`, `transposition_table_of_mib`, `transposition_table_with_entries`, `default_hash_mib`, `max_hash_mib`, `clear_table`, `next_go` |
| `deepening` | `.5` | `Game`, a linear value, with `new`, `close`, `set_table_size`, `set_tablebase_directories`, `set_tablebase_probing`, `set_probing_values`, `set_selective_search`, `new_game`. `TablebaseCounts`, `Limits`, `SearchRequest`, `FinishedDepth`, `SearchReport`, `search`, `try_search` |
| `uci`, `bench`, `fisher` | `.6` | `uci.run_session`, `uci.search_nodes_at_depth`, `bench.run_if_requested` and `fisher.main`, as in the control. The executable speaks UCI on standard input and output and takes `bench` as its first argument |

Evaluation, static exchange evaluation, the history and killer move memories and move order (`.2`) are private to `search`, as they are in the control. They were public while the packages were written in parallel and were made private at source snapshot C of the [parity checklist](parity.md#what-was-tested).

## Where the port differs from the control

In fisher, a change to a crate's public interface is the owner's decision. The port makes the changes below without that decision because it does not merge. They are listed so the comparison does not hide them.

### Interfaces

| Control | Port | What follows |
|---|---|---|
| Methods on types, such as `Position::starting()` and `position.legal_moves()` | Free functions in the package namespace, such as `rules.starting()` and `rules.legal_moves(position)` | Naming only |
| `Color`, `PieceKind`, `Piece`, `Square` and `Promotion` types | `i64` codes. Color: 0 White, 1 Black. Piece: 0 for an empty square, 1 to 6 for a white pawn to king, -1 to -6 for black. Square: a1 is 0. Promotion: 0 for none, 2 to 5 | The compiler no longer rejects a square passed as a piece kind, or a code out of range. A `Move` with an impossible square or promotion can be built: `move_text` returns empty text for one. Tests have to catch what the types caught |
| `Position::from_fen` returns `Result<Position, FenError>` | `from_fen` returns `Option<Position>`, and `parse_fen` returns `Result<Position, str>` with the control's diagnostic text | The reason a FEN is rejected is text, not a type |
| `search` exports two functions and six types, with constructors and options as methods | `search` exports fifteen functions and nine types. The extra ones are `Variation`, `DepthResult`, `PreparedTablebase`, `minimax_variations_until_interrupted`, the table constructors and the two Hash size limits, which the control keeps private, as methods, or in `uci` | A wider interface than the control's |
| `uci` reaches the probing options through a type that `deepening` exports again from `search` | `deepening.Game.set_probing_values` takes the three values, so `uci` does not name `search` | One function the control does not have |
| Depths as `u8`, hash sizes as `usize` | Scores, depths and variation counts as `i64`, nodes and sizes as `u64` | A negative depth is representable |
| `io::Result` for file errors | `Result<_, str>`, and an effect on the signature: `needs { std.sys.Fs }` to read files, `needs { std.sys.Clock }` to read the time | A function without the effect cannot read a file or the clock, and the compiler checks that |
| `interrupt` and `pondering` as `&AtomicBool` in the request, and a report callback | `std.sync.Atomic<bool>` arguments to `try_search`, and borrowing closures for the interrupt test and the report | Same sharing between the session's reader and the search |
| `bench` embeds `perft.epd` when it is compiled | `bench.blood` carries a copy of the six FENs, so the executable runs outside the checkout | A test in `bench_tests.blood` compares the copy with the file |

### Behaviour

| Control | Port | What follows |
|---|---|---|
| A refused transposition table allocation is reported: `set_table_size` returns false, the session prints `setoption failed: could not allocate N MiB for the transposition table; exiting` and the process exits with status 1 | `transposition_table_of_mib` refuses a size it cannot represent, and that path gives the same message and exit. The allocation itself uses `Vec.filled`, which cannot report failure in Blood 0.0.25 | When the allocator really refuses, the candidate stops with status 101 and no message. Observed during the port, and open as [gap 3](parity.md#open-gaps) |
| The tablebase catalog keeps each checked table layout and open file between probes, and drops them when the catalog is dropped | The same lifetime, written out. `Tablebase` keeps the parsed layouts and at most 128 open files, the `Game` owns the `Tablebase`, and both are linear: `Game.close` and `tablebase.close` release the files when the directories are replaced or disabled and when the search worker ends | The compiler rejects a path that forgets to close. On executable `b07c35bbab42cd7adaf6053a7089b2dcb026d971e251742a974033fdca9af289` the two KNNvKP tables stayed open across `ucinewgame` after the files were unlinked, renamed or replaced by a file with a bad magic number, the search returned `g2f3` both times, and the files were released when the tables were disabled, as in the control. A new open of the bad file failed. This is line B19 of the [parity checklist](parity.md#behaviour), and the design from snapshot D on. At snapshots A to C the open files lived for one probe |
| The session reads standard input on a thread | The reader reads regular files and character devices directly and waits on pipes and terminals with a cancellable readiness wait from the standard library, because the source guard forbids calling `poll` through FFI | `blood/fisher/check-input` compares both engines on redirected files, `/dev/null` and end of input while pondering |

## What the port does not carry

The control keeps its slow references inside `crates/search/src/tests/`: plain minimax, and the plain minimax that looks past the horizon. They are Rust test code and are not ported. The port is judged against the expected values staged under `verification/expectations/` and against the witnesses under `blood/oracles/`. See [independent assets](assets.md).
