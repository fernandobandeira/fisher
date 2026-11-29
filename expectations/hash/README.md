# Hash

Staged by the check author of fisher-a2q.1.1 on 2026-11-29, for
fisher-a2q.1.2, which declares the UCI option `Hash`. No test reads this
directory until fisher-a2q.1.2 moves the sessions as the table below says.

Sources: fisher-r6y D100 to D105 (2026-11-29), D46 and D12; Stockfish 19 at
sf_19 (`edb0d9d`), read and run on 2026-11-29 (see [What Stockfish 19
does](#what-stockfish-19-does) and [probes.txt](probes.txt)); and the
arithmetic written beside each size in
`crates/search/src/tests/transposition_table/table_size.rs`. No expected
value comes from fisher's output, except where a check compares two runs of
fisher with each other.

## Format

Each `.uci` file is a transcript in the format of
[`expectations/README.md`](../README.md#uci-transcripts). The sessions that
end fisher use the `! fail` record, added to that format and to the runner
by fisher-a2q.1.1: stdout closes with nothing after the last expected reply,
and fisher exits with a non-zero status while its input is still open.
[`uci-runner/failed-exit.json`](../uci-runner/failed-exit.json) holds the
fixtures for the record, in the format of
[`repeated-searched-info.md`](../uci-runner/repeated-searched-info.md); one
rejects a clean exit. The scripted runner and the live one share one
verdict on how fisher ended, and `a_live_process_is_judged_by_how_it_ended`
in `crates/fisher/tests/transcripts.rs` runs the record against a live
process that exits with status 0, with 3, and by a signal.

No session asks for a table above 64 MiB, and none sets the maximum (D100).

## The texts fisher ends with

D102 leaves the texts to the owner, who reads them before merge. Proposed:

| When | Info string |
|---|---|
| A malformed or out-of-range value (D102) | `info string setoption failed: Hash requires an integer from 1 to 33554432; exiting` |
| The memory for an accepted value cannot be had (D101), here 32 MiB | `info string setoption failed: could not allocate 32 MiB for the transposition table; exiting` |

The first keeps the words of MultiPV's diagnostic (`setoption rejected:
MultiPV requires an integer from 1 to 255`), with `failed` and `exiting`
because fisher does not go on. The second follows Stockfish's own message,
`Failed to allocate 32MB for transposition table.`, which Stockfish writes
to standard error. Both go to standard output, as D102 says.

## What fisher-a2q.1.2 activates

| Staged file | How fisher-a2q.1.2 activates it |
|---|---|
| [`handshake.uci`](handshake.uci) | Replaces `uci/multipv/handshake.uci` (`git mv`). Its test, `handshake`, keeps its name. |
| [`accepted-values.uci`](accepted-values.uci), [`during-search.uci`](during-search.uci) | Move to `uci/hash/`. Register each in `register_transcripts!` as `hash/<name>`. |
| [`zero.uci`](zero.uci), [`above-maximum.uci`](above-maximum.uci), [`beyond-u64.uci`](beyond-u64.uci), [`negative.uci`](negative.uci), [`not-a-number.uci`](not-a-number.uci), [`fraction.uci`](fraction.uci), [`two-values.uci`](two-values.uci), [`empty-value.uci`](empty-value.uci), [`no-value.uci`](no-value.uci), [`lowercase-name.uci`](lowercase-name.uci) | Move to `uci/hash/`. Register each as `hash/<name>`. |
| `crates/fisher/tests/staged/hash.rs` | `#[path = "staged/hash.rs"] mod hash;` in `crates/fisher/tests/transcripts.rs`. |
| `crates/search/src/tests/transposition_table/table_size.rs` | `pub(super) mod table_size;` in `crates/search/src/tests/transposition_table.rs`, the body of its seam `table_of`, the field that holds the entries of `TranspositionTable` made visible to the crate (`pub(super)`), and the removal of `the_production_table_fills_sixteen_mib` from that file. The bytes reserved are measured by `Reserved`, which the file owns for a `Box<[T]>`: entries held in another type do not compile until the file measures that type too, a change to the check that the owner reads. |
| `crates/deepening/src/tests/table_size.rs` | `pub(super) mod table_size;` in `crates/deepening/src/tests.rs`; the body of its seam `set_size`, a direct call to the setter of D103; the return type and last line of `recording_table_of`, a call to the constructor of D103 with `mib` unchanged; and, in `lib.rs`, the setter calling the constructor through one private item that is `recording_table_of` in a test build and the constructor itself in every other build, as its comment shows. |
| `crates/search/src/tests/comparison/hash_size.rs` | `mod hash_size;` in `crates/search/src/tests/comparison.rs`. Run its ignored test in release and report its line. |
| `crates/uci/src/session/tests/hash.rs` | `mod hash;` in `crates/uci/src/session/tests.rs`, and the body of its seam `run_with_table`. |

If the Ponder option (fisher-2ha.4, staged by fisher-2ha.1 in pull
request #190) is active before fisher-a2q.1.2, `handshake.uci` here would
fail a correct fisher: it has no Ponder line. In that order fisher-a2q.1.2
leaves `handshake.uci` here unused and instead moves
`expectations/pondering/ponder-option/handshake-with-hash.uci` over
`uci/multipv/handshake.uci` (Hash, then Ponder, then MultiPV, as Stockfish
19 orders them), and
`expectations/pondering/ponder-option/option-line-after-value-with-hash.uci`
over `uci/pondering/option-line-after-value.uci`. The two literal
handshake tests in `crates/uci/tests/session.rs` then take the Hash line
before the Ponder line. Every other row above is the same in either order.

A seam is the one function whose body the build writes: it names the
constructor or the private session parts as they are built. Its comment says
what it must do, and the build may not change what the checks around it
assert.

## What the checks cover

| Decision | Check |
|---|---|
| D100: the option line, before MultiPV | `handshake.uci` |
| D100: the default is 16 MiB, and a value sizes the table the search uses | `the_size_reaches_the_search` in `hash.rs` of `fisher` (1 MiB against the default); `a_hash_of_sixty_four_mib_holds_its_memory` in `hash.rs` of `fisher` (a fresh fisher set to 64 MiB holds at least 39,936 KiB more resident than one set to 1 MiB, half way between the 64,512 KiB a table of 64 MiB adds and the 15,360 KiB one of 16 MiB adds; it reads the resident size with `ps`, see [The memory check](#the-memory-check)); `every_accepted_value_reaches_the_table` in `hash.rs` of `uci` (64 reaches the worker's table unchanged); `a_size_set_on_a_game_reaches_its_constructor` and `a_size_whose_memory_is_not_had_is_said` in `table_size.rs` of `deepening` |
| The size of a table of N MiB | `table_size.rs` of `search`: the entries of 1, 2, 3 and 16 MiB worked out by hand, whole clusters for any entry size, no more bytes reserved than asked, the bytes reserved for 1, 2, 3, 16 and 64 MiB worked out by hand (699,050 clusters, 67,108,800 bytes for 64 MiB), all 2,796,200 entries of 64 MiB holding a position, and the default table equal to 16 MiB |
| D101: memory that cannot be had | `a_size_whose_bytes_do_not_fit_fails` in `table_size.rs` of `search`; `a_size_whose_memory_is_not_had_is_said` in `table_size.rs` of `deepening`; `memory_that_cannot_be_had_ends_the_session` and `commands_after_memory_that_cannot_be_had_are_ignored` in `hash.rs` of `uci`, each requiring that the change to 32 MiB began, and `the_size_refused_is_accepted_when_its_memory_is_had` with the same request and the memory had |
| D102: a bad value ends fisher | The ten sessions above; `a_bad_value_ends_the_session_without_touching_the_table` in `hash.rs` of `uci` |
| D105: any accepted value empties the table | `hash_of_the_size_already_set_empties_the_table` and `hash_of_another_size_empties_the_table` in `hash.rs` of `fisher`; `every_accepted_value_reaches_the_table` in `hash.rs` of `uci` |
| D105: a change takes effect before `readyok`, growing the table or shrinking it, with no `ucinewgame` | `a_hash_change_sizes_the_next_search` in `hash.rs` of `fisher`: after a search, Hash 64 from the default and from 1 MiB, and Hash 1 from 64 MiB; the next search reports what a fresh process at the new size reports |
| D105: a Hash change keeps the position and MultiPV, and `ucinewgame` keeps the size | `a_hash_change_keeps_the_position_and_the_multipv_setting` and `ucinewgame_keeps_the_size` in `hash.rs` of `fisher` |
| D105: `readyok` waits for the change, and for the emptying at `ucinewgame` | `readyok_waits_for_an_accepted_hash_change` and `readyok_waits_for_the_emptying_at_ucinewgame` in `hash.rs` of `uci`, each with the change held until the check releases it |
| `isready` during a search is answered at once, as today | `isready_during_a_search_is_answered_at_once` in `hash.rs` of `uci`; `new_game.rs` of `fisher` |
| D46: rejected during a search, and changes nothing | `during-search.uci`; `a_hash_change_while_a_move_is_held_changes_nothing` in `hash.rs` of `fisher`; `a_hash_change_during_a_search_does_not_reach_the_table` in `hash.rs` of `uci` |
| D16, D93: the size never changes a score | `hash_size.rs`: every commit, a game of 209 `go`s scores the same on 1 MiB as on 16 MiB; in release, the deeper games on 1 MiB against plain minimax |

### The memory check

`a_hash_of_sixty_four_mib_holds_its_memory` runs `ps -o rss= -p <pid>`
for each fisher it starts, as the standard library cannot read a process's
resident memory. It needs a `ps` on the path that takes those options, as
macOS's and procps's on Linux do. Without one it fails, with the error of
the spawn or of reading the report; it does not pass.

It relies on two things fisher does: the emptying at `ucinewgame` writes
every entry, so the table's pages are resident, and the size is read
after `readyok`. Each process makes the default table and frees it before
it sets its size. The allocator need not keep the same amount of that
table in both, since it can reuse the space differently for a request of
1 MiB and one of 64 MiB; the margin covers it. Even if only the process
set to 1 MiB kept the whole default table, about 16,384 KiB
(16,777,152 bytes), a correct build would still be about
64,512 - 16,384 = 48,128 KiB apart, above the threshold of 39,936 KiB.

The allocator matters only to failing a faulty build that makes the table
asked for and then frees it. The check spawns fisher with
`MallocLargeCache=0`, which stops macOS's allocator from keeping such a
block resident. Linux ignores the variable. Whether glibc returns the
block to the system depends on its mmap threshold, which its tunables can
change; with the defaults it did, and that build failed there.

The check sends `ucinewgame`, so a build that keeps a size pending until
`ucinewgame` passes it. `a_hash_change_sizes_the_next_search` sends no
`ucinewgame` and fails that build.

### The order of the checks

The order of the checks for a setoption is the check author's choice, and
the owner reads it: a Hash change during a search is rejected whatever its
value, as for MultiPV, so a value that would end fisher when idle does not
end it during a search.

## The default (fisher-ssg)

The bench signature at `cce5740`, the revision this ticket is based on, run
by the check author on 2026-11-29 with `cargo build --release` and
`target/release/fisher bench`:

```text
Position 1: 16187
Position 2: 54565
Position 3: 4129
Position 4: 18260
Position 5: 42859
Position 6: 104735
Nodes searched  : 240735
```

The default table today holds 699,050 entries: 16 MiB divided by 24 bytes,
with a last cluster of two slots. By the rule of whole clusters it holds
699,048. With the table rounded that way by hand, and also at 1 MiB and
2 MiB, the bench signature stayed 240735: at depth 5 from an empty table the
size does not show. `go depth 6` from the starting position does show it:
81405 nodes at depth 6 with 16 MiB, 81415 with 1 MiB. The checks of `fisher`
use that search and do not write the numbers down.

## What Stockfish 19 does

Read at sf_19 (`edb0d9d`) on 2026-11-29:

- `src/engine.cpp` lines 89 to 93 declare `Hash` as a spin of default 16,
  minimum 1 and maximum `MaxHashMB`, whose change calls `set_tt_size`.
  `src/engine.h` line 48 sets `MaxHashMB` to 33554432 on a 64-bit build.
  It is declared after `Threads` and before `MultiPV`. The run in
  [probes.txt](probes.txt) sends the same line in that order.
- `src/ucioption.cpp` lines 43 to 60: the name runs to the word `value`, the
  value is every word after it, and an unknown name gets `No such option:`.
  Lines 137 to 158: a spin value that `strtoll` does not read whole, or that
  is out of range, is ignored without a word. The probes show no response
  to any such value.
- `src/engine.cpp` lines 257 to 260: `set_tt_size` waits for the search to
  finish, then resizes. fisher rejects a change during a search instead (D46).
- `src/tt.cpp` lines 181 to 200: the table is `mbSize * 1024 * 1024 /
  sizeof(Cluster)` whole clusters. When the memory cannot be had, Stockfish
  writes `Failed to allocate <mbSize>MB for transposition table.` to
  standard error and exits with `EXIT_FAILURE`. This was read, not run: a
  probe would ask the operating system for that memory.

## Not pinned

- A value with a sign or leading zeros that reads as an integer in range,
  such as `+16` or `016`. Stockfish accepts both (`strtoll`).
- Whether fisher reports a failed exit through `main` returning an error or
  another way, as long as the status is not zero and stdout carries only the
  info string after the last reply.
- Memory the operating system refuses for a size that fits. Only scripted.
- A table of 40 MiB or more where 64 was asked, made only on the two
  lines that a non-test build alone runs: the constructor `deepening`
  calls outside a test build, and the worker's call to the setter of the
  `Game` it holds, which the seam of `uci` replaces. Each is a direct call
  with the size unchanged, and the owner reads both.
  `a_hash_of_sixty_four_mib_holds_its_memory` sees both through the
  binary, but only to its threshold: a table of 40 MiB adds exactly
  39,936 KiB over 1 MiB (41,942,976 - 1,048,512 bytes), so a cap at 40 MiB
  or above passes it. The constructor itself is checked at every size by
  `table_size.rs` of `search`.
- That a size above the default changes a search through the binary.
  Whether it does depends on how the search picks a cluster: with a
  stand-in at 1a6407f, `go depth 8` from the starting position told
  64 MiB from 16 by 18 nodes, and by 122 and by 1 with two other correct
  ways of picking a cluster; it told 64 from 32 by 1 node, and by none
  with either of the other two. The binary's check of a size above the
  default reads the memory fisher holds instead.
