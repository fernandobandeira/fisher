# Selective search

**Dormant.** Staged on 2026-12-23 by fisher-d4k.2.1 for fisher-d4k.2, from
main at `984e3b24dfb5cd1bca746cb51f2ef4951d375468`. No test or check reads
this directory, and it sits outside every `sessions/` directory. The author
writes no verifier, test or production code for fisher-d4k.2 (fisher-r6y
D192).

D201 (fisher-r6y, 2026-12-23) adds one UCI option, listed right after
`SyzygyProbeLimit`. D202, the owner's decision of the same day, governs where
the two differ:

```text
option name SelectiveSearch type check default true
```

An explicit `false` selects exact search. D202 (Q1) approves the option, with
selective search as its default once a technique is kept. The line's form and
place are D201's. If any of them changes,
both successors below change too. D202 (Q2) also approves the glossary
entries, which fisher-d4k.2.5 writes. This directory adds none.

These files are an inventory. They approve and migrate nothing, and every
original keeps its bytes and its test. D202 (Q4) requires a disposition of each
protected change from the coordinator and from Fable, both, after each has read
its exact diff. A disposition covers the one head it names. Those for the files
here are recorded in the comments of fisher-d4k.2.1. Using the files in a test
is another protected change, with dispositions of its own.

| File | What it holds |
|---|---|
| [`sessions.tsv`](sessions.tsv) | Every tracked `.uci` file, sorted, with its SHA-256. |
| [`handshake.uci`](handshake.uci) | The successor of `multipv/sessions/handshake.uci`. |
| [`option-line-after-value.uci`](option-line-after-value.uci) | The successor of `pondering/sessions/option-line-after-value.uci`. |
| [`other-suites.tsv`](other-suites.tsv) | The files that drive fisher, its session or its game outside the ordinary session tests, the D200 checks first. |
| [`other-tests.tsv`](other-tests.tsv) | The tests that those files declare in Rust, one row for each declaration. |
| [`derive.py`](derive.py) | Sorts the sessions and checks the five files above. |

## The sessions

187 `.uci` files are tracked at 984e3b24. 186 are live: they sit under a
`sessions/` directory and `register_transcripts!` in
`crates/fisher/tests/transcripts.rs` names each exactly once.

| Class | Files | Meaning |
|---|---|---|
| `exact` | 131 | Holds searched values. They were derived for exact search, and nothing here says they hold in any other. |
| `default` | 53 | Holds no searched value. Expected to hold at the default settings. |
| `option-list` | 2 | Holds the full option list. Superseded by a successor once the option is listed. |
| `historical` | 1 | `hash/handshake.uci`. Not live: no session test plays it. |

The coordinator counted 131 and 55. The counts agree: 55 is `default` and
`option-list` together. They are apart here because the two `option-list`
sessions fail as soon as fisher lists an eighth option, whatever its value.

### How a session is sorted

Blank lines and lines starting with `#` are left out. Then the first rule that
fits decides:

1. The file is outside `sessions/`: `historical`.
2. It has the record `< option name SyzygyProbeLimit type spin default 7 min 0 max 7`:
   `option-list`. No other live session holds any `option name` record.
3. It has a searched info record at a positive depth, `< info depth D ` with D
   above 0 (cause `searched`), or a repeated record, `<* ` (cause `repeated`
   when it has no literal one): `exact`.
4. Anything else: `default`. The cause says why no depth finishes:
   - `no-go` (40): it sends no `go`.
   - `no-legal-move` (9): every `bestmove` is `0000`, so no root has a legal
     move (D41).
   - `no-finished-depth` (4): a limit ends each search before depth 1 finishes
     (D20). `go-nodes-movetime` allows 19 nodes, and depth 1 from the starting
     position needs 20 (published perft).

A `go` is found as UCI finds it: unknown words before the first command are
skipped.

`depth_1_only` marks 26 `exact` sessions in which every `go` says `depth 1`.
D201 leaves the search as it is at the root, at the horizon and past it, and
a depth-1 search has no other node. Their values should therefore hold in
either search. That holds for iteration 18 alone, the search D201 describes. It
says nothing about a technique of a later iteration, which may change a depth-1
search. They stay in `exact`: the class says what a value was derived for, not
that it will change.

`searched` and `repeated` count the records of each kind, 1,495 and 69 in all.

## The two successors

Outside its comments each successor is its original plus the option line,
right after the `SyzygyProbeLimit` line. Every blank line is kept, the one
after the comments included.

| Successor | Original | SHA-256 of the original |
|---|---|---|
| `handshake.uci` | `multipv/sessions/handshake.uci` | `1bc4b30051bfff72d6850baa84b090ccb4e69b4e9a71ee8c63dd85b7a7f3a18d` |
| `option-line-after-value.uci` | `pondering/sessions/option-line-after-value.uci` | `827d769353fa4f78eb7247c6534506de9e155d6d1ab4154911e4d378039ac5fc` |

Sources of the added line, read on 2026-12-23:

- D201 for the line and its place, and D202 (Q1) for the owner's approval of
  the option and its default.
- The [April 2006 UCI specification](https://backscattering.de/chess/uci/),
  `option`: a check is "a checkbox that can either be true or false". SHA-256
  of the page:
  `357b2dc6944376d730055e2182ba5273ee67df6052cceadb911fab4d79a2c7d6`.
- D155 for the spelling: Stockfish 19's own. `operator<<` in
  [`src/ucioption.cpp`](https://github.com/official-stockfish/Stockfish/blob/edb0d9db6731067ec50ce619ff372b463bc4dd5d/src/ucioption.cpp#L187-L213)
  at `edb0d9db` writes `option name`, the name, `type`, the type, and for a
  check `default` and the default value. SHA-256 of the file:
  `5d699e2fa1d57cfa5f3169412dc8fc5d26685563be38c221cdbfde7237305e8a`.

## The other suites

`other-suites.tsv` has one row for each file. `other-tests.tsv` has one row for
each test declaration, because the tests of one file can differ: in
`crates/uci/tests/session.rs` some search for real and most do not.

A test declaration is a `#[test]` function in the source. Each is one Cargo test
except `$test` in `crates/fisher/tests/transcripts.rs`. That one stands in the
body of the `register_transcripts!` macro, so `$test` is a parameter and not a
name Cargo can run. The macro generates 178 Cargo tests from it, which play the
186 live sessions of `sessions.tsv`: 170 have one session and 8 have a pair.
That file sorts the sessions one by one, and `other-tests.tsv` does not repeat
them.

Each of the 178 holds fisher to the records of its sessions. Ten also compare
results with each other, which no record shows. The handler that the macro
names for a test decides this:

| Handler | Tests | What it compares |
|---|---|---|
| `play_transcript`, `play_colon_separated_transcript` | 168 | Nothing. The second does not play on Windows. |
| `compare_best_moves` | 1, `equal_scores` | The `bestmove` of two processes that each play `uci/sessions/equal-scores`. |
| `compare_tied_searchmoves` | 1, `searchmoves_tied_list_order` | The two `bestmove`s of `searchmoves/sessions/tied-list-order`, whose searches list the same tied moves in opposite orders. |
| `compare_pondering_searches` | 1 pair | The searched info lines and `bestmove` of a search with and without `ponder`, apart from time and node rate. |
| `compare_responses` | 7 pairs | Every reply of two sessions, apart from time and node rate. |

The two single sessions say `bestmove {legal}`, so any legal move fits the
record. Playing them with `play_transcript` would keep all 186 paths and lose
both comparisons without a failure.

| Column | Meaning |
|---|---|
| `group` | `d200`: brought, changed or run again by fisher-3awv or fisher-18i8. `binary`: runs fisher outside the session tests, or belongs to the session runner. `option-list`: holds or judges the option lines. `uci-library`: the session as a library. `game`: runs `Game` or the bench. `tool`: runs fisher for a match, a measurement or a comparison. `reader`: reads live session files. `other`: found by a rule below and does none of these. |
| `search` | What the test starts. `default`: a real search that enters a node, as a game, a session or a process at its default settings, so D201 gives it selective search. `direct`: a search entered through the `search` crate, which D201 keeps exact. `scripted`: the real session with a scripted search. `none`: no search enters a node, because there is no search, no `go`, a zero limit, an interrupt before the first node or a root with no legal move. |
| `expects` | What the test judges of a real search or of the option list. `literal`: a staged or published value, a rule, or an independent replay, such as a legal move, the number of variations or no `bestmove` before `stop`. `relation`: the results of two searches compared. A row has both when the test does both, and its note says which is which. `list`: the option lines. `none`: neither. |
| `listed` | `all`: every test the file declares has a row. `named`: only the tests that belong to the group. `no`: none has, and the file's row says what it does itself. |
| `tests` | How many rows the file has in `other-tests.tsv`. |

A cell can hold several words. For a file with listed tests, `search` and
`expects` are those of its tests together.

Every row was read from the code; nothing was run. `derive.py` checks that the
names are the exact names in the declarations at 984e3b24, that the two files
agree, and that nothing these rules find is left out:

1. Every test declared in the `bench`, `deepening`, `fisher` and `uci` crates.
2. Every test of a file that a D200 commit (`79253639`, `e55e9c0c`) adds, and
   every test that the two D200 `controls.py` run, in either way:
   - By name. Both run most of their tests one at a time with `--exact`.
   - By module. A filter runs every test whose path holds it, named elsewhere or
     not. The `metadata` mode of `halfmove_clock/controls.py` runs
     `aspiration_windows::` without the one test it skips, and requires 16 to
     pass. No other rule asks for 13 of the 16, among them the comparison of
     every finished depth with plain minimax. `check_previous_suite` in
     `probing_below_root/controls.py` runs `tests::syzygy::probing_below_root::`.
     At 984e3b24 that is 25 tests, the number its last fault requires, and
     `e55e9c0c` added the files of all 25.
3. Every program under `verification/` that starts a process.
4. The tests and tools that reviews found missing or wrongly sorted. For these
   the script also pins the sort.
5. Every Rust file, script or tool that matches the script's `DRIVER` pattern.

**These rules find files and names, not meaning.** Apart from rule 4, a wrong
`search` or `expects` passes them, so a reviewer has to judge those two columns
from the code. The other tests of the `search` crate are not listed. They enter
it directly, and D201 keeps them exact. The listed ones marked `direct` stay
exact too. Recorded output, Markdown and manifests are also left out.

**A sort names kinds of judgement. It does not account for every assertion.**
`literal,relation` says that a test holds at least one judgement of each kind.
It does not count them, and the note gives the main ones only. What a test or
tool asks of the process itself, such as its exit status or an empty stderr, is
no part of the sort. Neither is a check that the replies parse. Read the code
before you decide to keep, change or replace a test.

## Gaps for fisher-d4k.2

1. **The option list is also held outside sessions.** In
   `crates/uci/tests/session.rs`,
   `answers_the_handshake_and_quits_before_a_later_command` holds the seven
   lines, and `reports_a_flush_failure_on_each_protocol_response` counts them
   among 24 responses. The second also counts the info lines of two real
   searches to depth 4, so it follows the default as well. The session
   checker, its tests, and `HANDSHAKE` in `piece-square-tables/restage.py` hold
   the list too. No successor is staged for any of these.
2. **The historical handshake test needs a change.**
   `the_active_handshake_retains_the_historical_hash_transcript` drops only
   the `Ponder` and `Syzygy` lines, so a `SelectiveSearch` line fails it.
3. **No file shows the default after a `false`.** The second successor never
   sets `SelectiveSearch`, as its original could not. D110 needs that case.
4. **The bench follows the default.** `crates/bench/tests/signature.rs` and
   `an_empty_directory_leaves_the_bench_at_275187_nodes` hold 275187, counted
   in exact search.
5. **Some D200 checks follow the default.** The six tests that run fisher
   (`halfmove_clock.rs` and `probing_below_root.rs` under
   `crates/fisher/tests/support/`) would leave exact search, and so would
   `halfmove-clock-reuse/reproduce.py`. The tests in the `search` crate would
   not.
6. **Two tests compare the two kinds of search.** Both are in `deepening`, and
   each compares a default `Game` with the `search` crate entered directly.
   `advances_table_age_once_per_go` in `tests/table_age.rs` does it at depth 8.
   `reports_the_selective_depth_of_each_finished_depth` in `src/tests.rs` does
   it at depths 1 and 2. D202's present default tries the null move only at a
   remaining depth of 3 or more, so the second test may still pass. It would
   then pass because of that number, not because both sides search alike, and a
   lower number or another technique could break it. Both need the same kind of
   search on each side.
7. **Relations between two runs are listed, not judged.** The verifier's list
   is every row with `default` and `relation` in `other-tests.tsv`, every such
   row marked `no` in `other-suites.tsv`, and the ten session tests that
   compare: the 8 pairs, `equal_scores` and `searchmoves_tied_list_order`. The
   last two have one session each, so a list of pairs misses them. When a
   session test or its session is replaced, check that its handler still
   compares: a complete list of paths does not show it. The kinds below are
   examples, not that list. In a row that also has `literal`, only the
   comparison is in question here. What the test judges on its own is a separate
   requirement, and changing the comparison is no reason to drop it.
   - `first_variation_matches_setting_one_when_root_moves_tie` needs the same
     first variation from different MultiPV settings. D202 lets selective
     search give another one. At each setting it also needs the finished depths
     1 and 2, the right number of variations, and the first two moves of the
     first variation as `bestmove` and `ponder`. Nothing in D202 relaxes these.
   - Three tests in `crates/deepening/src/tests/syzygy.rs`, one in
     `crates/deepening/tests/game.rs`, and `staged/hash.rs` and
     `staged/new_game.rs` in `fisher` compare a kept or cleared table with a
     fresh one. Some first need the two to differ. Not every reference is
     fresh: `ucinewgame_during_a_search_waits_for_the_next_go` holds the
     interrupted search to one in a process that has already searched the
     position once, and only the next `go` to a fresh process.
   - `ordering`, `parallel-ordering`, `puzzles` and the match tools compare two
     builds or two runs, and none sets the option. A comparison across the
     change of default compares two kinds of search. `outside_match.py` and
     `measure`, through `summarise.py`, also check that every move is legal.
     That holds for either kind of search, and so does what
     `check-clock-match` and `check-ponder-match` judge, legal moves among it.
     Those two play one build against itself and compare nothing. A normal run
     of `run-ponder-match` is a run of `check-ponder-match`. With `--fixtures`
     it tests that tool on a stand-in engine and starts no fisher.
   - `series` does not check that every move is legal. Its reader needs a PGN
     that parses without errors, the recorded number of moves, and a final
     position that gives the recorded result. python-chess 1.11.2 also parses
     the null move `0000`, so two games of null moves drawn by repetition pass,
     with `--identical-games` too. Only the join of a recorded series sends its
     games through `summarise.py`, which refuses a null move.

After this change 189 `.uci` files are tracked. The 187 is the count at
984e3b24.

## Reproducing

With git and Python 3.9 or newer, from this directory:

```sh
python3 -I derive.py sessions | cmp - sessions.tsv
python3 -I derive.py check
python3 -I derive.py self-test
```

`derive.py` reads its inputs from 984e3b24 through git, which must hold the
history up to it, and never starts fisher. `self-test` changes the staged files
in memory in 89 ways, and each must be refused for its own reason:

- 6 of `sessions.tsv`: a session dropped, repeated, misclassed or with another
  digest, an unknown path, and the historical handshake counted as live.
- 10 of each successor: the option line missing, misplaced, doubled or with
  another default; another record changed or added; the leading blank line lost
  or doubled; the last newline lost; another digest of the original.
- 18 of the other suites: a regular expression, part of a name or an unknown
  name in place of a test; a test or a file dropped, repeated or missorted;
  `$test` counted as 186 Cargo tests or without the two sessions compared
  alone. Four of them change a copy of the session runner instead: each of those
  two sessions moved to `play_transcript` with every path kept, and each of
  their handlers without its comparison.
- 45 more of the other suites, in which a row is dropped or missorted and the
  two files still agree. They include each reviewed test and tool, the 13 tests
  that only a control's module filter finds, the four `threaded_session/` files
  and `self-play.py`. For each, `self-test` first shows that every check but the
  five rules accepts the copy, and then that one of the five refuses it.

Run on 2026-12-23 with Python 3.9.6 and git 2.50.1.

## Claims

| Claim | Proved wrong by | Expected value from | Result | Revision |
|---|---|---|---|---|
| The manifest accounts for every live session exactly once | A tracked `.uci` file is missing, listed twice, or carries a wrong path, digest or class, or the counts do not add up to the tracked files | `git ls-files` and SHA-256 at the staged parent, derived again by a reviewer without the stager's script | 187 files, 186 live: 131, 53 and 2, and one historical. The second derivation is the reviewer's | 984e3b24 |
| Each successor is its original plus the one approved line | Outside comment lines, a byte comparison shows any difference other than `option name SelectiveSearch type check default true` added directly after the `SyzygyProbeLimit` line | D201 for the line and its place, D202 (Q1) for the owner's approval of the option and its default, the April 2006 UCI option passage and D155 for the form of a check option, and the two originals at 984e3b24 | One added line in each, and every other byte outside comments is the original's | 984e3b24 |
| The two live handshake lists are the only ones a successor is owed | Another live session advertises the full list, or the historical handshake is counted as live | The tracked files and the session tests at the staged parent | Two live sessions hold any `option name` record, and both hold the full list. The lists outside sessions are gap 1 | 984e3b24 |
| Prior evidence stays active and nothing migrates | An existing file changes, an active check or harness reads the new directory, or the retained engine needs a staged file to pass | The parent tree, the diff and `scripts/check` | Only this directory is added. The commit and the pull request record the runs | 984e3b24 |
| No test that the five rules under "The other suites" find is missing from `other-tests.tsv` | A test declared in the four crates, a test the D200 controls run by name or by module, or a reviewed test has no row, or a row names no declaration | The Rust sources, the two D200 commits and their controls at 984e3b24, and the reviews. The sorts themselves are this author's reading | 495 test declarations of 53 files. Whether each sort is right is for a reviewer | 984e3b24 |
| Every generated session test that compares results is named | A handler that asserts that two results are equal is counted as plain playback, or one of the two single sessions moves to plain playback and the check still passes | The handlers and registrations in `transcripts.rs` at 984e3b24, and the review that found the two single sessions | Two single sessions and 8 pairs. The other 168 tests compare nothing | 984e3b24 |
