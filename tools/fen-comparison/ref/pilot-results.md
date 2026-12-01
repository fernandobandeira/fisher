## Pilot results, 2026-11-28

Two ten-minute invocations (seeds 1 and 2) generated 138,000 `position` commands. They found five classes of replayable difference that no decision covers, filed as fisher-bdh, fisher-3mg, fisher-vue, fisher-ec3 and fisher-aii. Nothing panicked, died on a signal or timed out in any reader. I stopped after two of the six allowed invocations, as the shape says to once there are differences worth reporting.

The CI condition is **not met**. The pilot found faults that the existing examples miss, and it found them replayably. But no independent author chose a planted fault under an agreed rule. What that would take is under "CI condition" below.

| Claim | Proved wrong by | Expected value from | Result | Revision |
|---|---|---|---|---|
| fisher, the runner and the session checker read a `position` command alike | A command on which their verdict or resulting position differs | Each other | 130 of 138,000 differ, all in the session checker: fisher-bdh (125), fisher-vue (4), fisher-3mg (1). fisher and the runner agree on all 138,000 | bacc6e2 |
| They read it as Stockfish 19 does, except where a decision says otherwise | A minimized command that a fresh Stockfish process judges differently, with no decision covering it | Stockfish 19 (edb0d9d) | 3 undecided classes: fisher-ec3, fisher-aii, fisher-vue | bacc6e2 |
| No `position` command makes a reader panic, die or hang | A panic, a signal, or no answer within 5 s | The harness | 0 of 138,000, for every reader and for the fisher binary | bacc6e2 |

Nothing open beyond the five tickets.

### Revision

fisher at bacc6e2. The readers are unchanged from there through 3ce2b9d: nothing changed under `crates/uci`, `crates/rules` or `crates/fisher/tests`. Main's Check passed at 62403e4, e5fbfdd and 3ce2b9d.

The reference was Stockfish 19 (sf_19, edb0d9d), the Homebrew arm64 bottle at `/opt/homebrew/bin/stockfish`. I read its source at edb0d9d for the line references in the tickets.

### Harness

It is a plain generator with a differential runner, not cargo-fuzz: no nightly toolchain is installed, and `rust-toolchain.toml` pins 1.99.1. It runs on a scratch clone at bacc6e2, and nothing in it is committed.

Uncommitted shims call the real readers:

- **fisher.** `crates/uci/src/lib.rs` gets `#[doc(hidden)] pub fn fuzz_position(line) -> Option<Result<String, String>>`. It calls `command::parse_command(line)`. For `Command::Position` it calls a new `pub(crate) fn fuzz_setup` in `session.rs`, which runs the real `setup_position` and returns `Position::to_fen()` and whether the en passant square has a legal capture. Fisher keeps an en passant square without one, by fisher-l7f.5, so the comparison drops it. An ignored test, `crates/uci/tests/fuzz_shim.rs`, reads commands from stdin and writes `@@ <outcome>` for each, inside `catch_unwind`.
- **Transcript runner.** An ignored test appended to `crates/fisher/tests/transcripts.rs` does what `track_line` does when no search is running: `command_tokens`, then `reference_command`, then `reference_position`, then `Tracked::fen()`.
- **Session checker.** `fuzz_position_line` appended to `crates/uci/tests/support/session_rules.rs` does what `Model::command` does when no search is running: `command_tokens`, then `recognized_command`, then `position`. It writes the result with shakmaty's `Fen::from_position(..., EnPassantMode::Legal)`. An ignored test in `session_rules.rs` serves it.
- **fisher binary.** `target/release/fisher`, run once per batch. It receives `<command>\nisready\n` for each command, and an `info string position rejected` before the `readyok` marks a rejection.

The shim tests run directly (`<test binary> --ignored --exact <name> --nocapture`). Do not pass `--test-threads=1`: libtest then prints `test <name> ... ` with no newline before the first result.

**Seeds.** python-chess 1.11.2 only plays random legal games for seeds; it never judges a command. The roots are `startpos`, the six FENs in `expectations/perft.epd`, and the accepted rows of `expectations/fen-verdicts/verdicts.tsv`. Each seed game is 0 to 80 plies long and favours castling, en passant, promotions and double pawn pushes 30% of the time. The game is cut at a random ply: the earlier plies become the FEN and the rest become `moves`. The en passant field is written in python-chess's `legal`, `fen` or `xfen` mode. 3% of commands go out unmutated.

**Mutations.** Each command gets one to three mutations, chosen by weight from 22 operators:

- **FEN fields:** drop, duplicate, swap, insert a junk field, truncate to 0–5 fields, add 1–3 trailing fields, or join two fields.
- **Separators:** replace one with tab, VT, FF, a double space, NBSP, U+3000, U+2003, U+0085, U+2028, U+200B, `_`, `,`, `;`, nothing, `/`, NUL, U+001F or a BOM. Whitespace can also be added before or after the command.
- **Placement:** change, insert or delete a character from `pnbrqkPNBRQK12345678/09~[]*_xX-+#`; split or merge digits; add, remove, duplicate or swap a rank; add a leading, trailing or doubled `/`; widen or narrow a rank; edit the board by adding, removing or moving a piece, putting a pawn on rank 1 or 8, adding a king, or filling squares with one piece kind; flip a letter's case.
- **Other FEN fields:** replace the side to move, castling rights, en passant square, halfmove clock or fullmove number from lists that include `KK`, `H`, Chess960 letters, `e9`, `-0`, `+1`, `00`, 2^32, 2^64, `1.5` and `٣`.
- **Moves:** drop, duplicate, move or recase `moves`; recase a move, swap its squares, or replace it with `0000`, the king-onto-rook spelling of castling, a different promotion letter, a truncated or extended token, or two random squares; shorten, shuffle or duplicate the move list.
- **Command words:** change the case of `fen`, drop `fen`, insert `startpos` before `fen`, put a word in front of `position`, or empty the FEN.

CR and LF are excluded. They end a line in fisher, and the whitespace sessions already cover them.

**Stockfish screening.** Stockfish judged:

- every command fisher accepts;
- every command the readers disagree on;
- of the commands fisher rejects, up to 2 per batch for each pair of fisher message and mutation set, and up to 6 per batch for each message.

Each batch is spread over 12 Stockfish processes. Each process receives `position fen 7k/8/8/8/8/8/8/K7 b - - 77 777` as a sentinel, then the command, then `d` and `isready`. A `Fen:` equal to the sentinel means Stockfish ignored the command. A `CRITICAL ERROR` means a rejection: the process exits and a new one takes the next command.

**Minimizing and replay.** The signature of a difference is each reader's verdict, Stockfish's verdict, fisher's and Stockfish's messages, and which FENs differ. The minimizer keeps that signature while it tries the bare-kings board, removes tokens, sets separators to single spaces, removes characters and removes pieces. Every check runs Stockfish in a fresh process. The final reproductions were replayed in fresh processes, and the tickets quote that output.

The scripts are in the session scratchpad (`fuzz/generate.py`, `readers.py`, `run.py`, `minimize.py`, `replay.py`, `analyze.py`). That place is not durable, so this description is the rebuild reference.

### Invocations

| Seed | Seconds | Commands | Screened by Stockfish |
|---|---|---|---|
| 1 | 609 | 69,000 | 39,381 |
| 2 | 602 | 69,000 | 39,411 |

Both ran at the same time on one 18-core Apple machine, at about 115 commands a second each, with Stockfish screening taking most of the time.

### Outcomes per reader (both invocations)

| Reader | Accept | Normalize | Reject | Ignored | Panic | Signal | Timeout |
|---|---|---|---|---|---|---|---|
| fisher (shim) | 25,171 | 1,370 | 110,795 | 664 | 0 | 0 | 0 |
| fisher binary | 26,541 (accept and normalize together) | | 110,795 | not sent | 0 | 0 | 0 |
| Transcript runner | 24,750 | 1,791 | 110,795 | 664 | 0 | 0 | 0 |
| Session checker | 20,927 | 5,744 | 110,665 | 664 | 0 | 0 | 0 |
| Stockfish 19 (78,792 screened) | 28,187 | 4,351 | 42,745 | 3,509 | 0 | 0 | 0 |

- **Normalize** means the command was accepted with no move list, and the resulting FEN differs from the FEN sent after the clocks of a four- or five-field FEN are filled in.
- The runner normalizes more often than fisher because it drops an en passant square that has no legal capture.
- The session checker keeps no clocks, so every accepted FEN with clocks other than `0 1` counts as normalized there.
- **Ignored** means the line held no `position` command.
- The fisher binary and the fisher shim gave the same verdict on every command.

### Differences

**Filed, no decision covers them:**

| Ticket | Class | Commands | Who differs |
|---|---|---|---|
| fisher-aii | FEN with 2–3 fields, or tokens after the sixth (often a misspelled `moves`) | 3,402 | All three readers reject; Stockfish accepts |
| fisher-ec3 | Halfmove clock above 32767, fullmove number above 100000 | 1,167 | All three readers accept; Stockfish rejects |
| fisher-vue | Uppercase letters in a UCI move | 191 | fisher and the runner reject; the checker accepts only an uppercase promotion letter; Stockfish accepts all |
| fisher-bdh | FEN fields joined by `_` | 125 | The checker alone accepts |
| fisher-3mg | Castling written as the king onto its rook (`e1h1`) | 1 | The checker alone accepts |

**Covered by a decision, not filed:**

| Class | Commands | Decision |
|---|---|---|
| Castling letters, duplicates, or rights without the king and rook at home | 852, 281 and 460 | fisher stays stricter on castling (fisher-qy2 decision; fisher-4h7) |
| En passant field malformed, or without the pawns | 803 and 477 | Stricter on en passant (fisher-qy2 decision) |
| Halfmove clock or fullmove number malformed, fullmove number 0, Unicode whitespace inside a clock | 675 and 467 | Stricter on clocks (fisher-qy2 decision; fisher-b0b) |
| A word before `position`: fisher reads the command, Stockfish answers `Unknown command` | 498 | The UCI specification; `expectations/uci/unknown-input.uci` |
| `position startpos <word>`: Stockfish consumes any word there | 5 | `expectations/uci/rejected-position.uci` (`position startpos e2e4`) |

No command produced a placement, excess-material or check difference with Stockfish. More than 26,000 accepted commands passed through all three readers and Stockfish, so fisher-qy2's slices hold on generated input.

### CI condition

| Part | Status |
|---|---|
| An independent author picks a fault under an agreed rule | Not met. No fault was planted, and I am the pilot's author. |
| The existing parser examples miss it | Shown for the natural faults, not for a planted one. fisher-bdh and fisher-3mg are session checker faults that `scripts/check` misses: main's Check passes with these readers, and no row of `verdicts.tsv`, UCI session or `crates/rules/tests/positions.rs` sends `_` or `e1h1`. |
| The pilot finds it replayably | Met for natural faults. Each ticket carries a minimized command replayed in fresh processes, and seeds 1 and 2 regenerate the corpus. |

What CI time would need:

1. The owner agrees the rule a planted fault must break. One candidate: "a reader accepts a `position` command another reader rejects, or reaches a different position". Another: a named Stockfish 19 rule from `src/position.cpp`.
2. An author who did not write this harness picks a fault under that rule in one reader. Examples: the session checker accepts `W` as side to move, or fisher accepts a fullmove number of 0 only before a move list. The author shows `scripts/check` passes on the broken copy.
3. Seeds 1 and 2 are rerun on the broken copy, and the run must report a minimized difference that replays.
4. For a CI job: the harness needs no nightly toolchain, but fisher's reader needs a way in from a test. Today that means a hidden export from `uci` (a crate interface change, the owner's call), or judging by the binary alone, which gives verdicts without positions. The job would also need a list of the decided classes above, or a run would fail on them every time.

### Recommendation

Do not run more invocations now, and do not give it CI time yet.

The five tickets and the decided classes account for every difference found. Until fisher-aii and fisher-ec3 are decided, they and the decided classes make up about 97% of the differences in any run, and they would bury anything new.

Once the five are settled, the cheapest next step is one planted-fault trial under steps 1 to 3 above, rerunning seeds 1 and 2. Decide on CI from that result.

