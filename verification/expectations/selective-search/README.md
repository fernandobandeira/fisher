# Selective search

**Dormant.** Staged on 2026-12-23 by fisher-d4k.2.1 for fisher-d4k.2, from
main at `984e3b24dfb5cd1bca746cb51f2ef4951d375468`. No test or check reads
this directory, and it sits outside every `sessions/` directory. The author
writes no verifier, test or production code for fisher-d4k.2 (fisher-r6y
D192).

D201 (fisher-r6y, 2026-12-23) adds one UCI option, listed right after
`SyzygyProbeLimit`:

```text
option name SelectiveSearch type check default true
```

An explicit `false` selects exact search. **The name, the default and the
place are proposed values. The owner has not yet disposed of them, and must
before this lands.** If any of them changes, both successors below change too.
"Selective search" and "exact search" are D201's own descriptions; neither is
in the glossary, and this directory adds no entry.

These files are an inventory. They approve and migrate nothing, and every
original keeps its bytes and its test.

| File | What it holds |
|---|---|
| [`sessions.tsv`](sessions.tsv) | Every tracked `.uci` file, sorted, with its SHA-256. |
| [`handshake.uci`](handshake.uci) | The successor of `multipv/sessions/handshake.uci`. |
| [`option-line-after-value.uci`](option-line-after-value.uci) | The successor of `pondering/sessions/option-line-after-value.uci`. |
| [`other-suites.tsv`](other-suites.tsv) | What drives fisher, its session or its game outside the ordinary session tests, the D200 checks first. |
| [`derive.py`](derive.py) | Sorts the sessions and checks the four files above. |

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
either search. They stay in `exact`: the class says what a value was derived
for, not that it will change.

`searched` and `repeated` count the records of each kind, 1,495 and 69 in all.

## The two successors

Outside its comments each successor is its original plus the option line,
right after the `SyzygyProbeLimit` line. Blank lines are kept.

| Successor | Original | SHA-256 of the original |
|---|---|---|
| `handshake.uci` | `multipv/sessions/handshake.uci` | `1bc4b30051bfff72d6850baa84b090ccb4e69b4e9a71ee8c63dd85b7a7f3a18d` |
| `option-line-after-value.uci` | `pondering/sessions/option-line-after-value.uci` | `827d769353fa4f78eb7247c6534506de9e155d6d1ab4154911e4d378039ac5fc` |

Sources of the added line, read on 2026-12-23:

- D201 for the name, the default and the place.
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

One row of `other-suites.tsv` is one file, or some tests of one file.

| Column | Meaning |
|---|---|
| `group` | `d200`: brought by fisher-3awv or fisher-18i8. `binary`: runs fisher outside the session tests. `option-list`: holds or counts the option lines. `uci-library`: runs the real search behind the session. `game`: runs `Game` or the bench. `tool`: runs fisher for a match or a measurement. `reader`: reads live session files. `other`: matches the search below and does none of these. |
| `search` | `default`: some test searches a positive depth as a game or a process at its default settings, so D201 gives it selective search. `direct`: enters the `search` crate itself, which D201 keeps exact. `none`: no real search to a positive depth. |
| `expects` | `literal`: staged values. `relation`: two runs of fisher compared. `list`: the option lines. `none`: judges no search value. |
| `tests`, `entries` | The tests meant: `*` is every `#[test]` in the file. |

The rows were read from the code; nothing was run. `derive.py` checks that each
digest and test name exists, and that no Rust file, script or tool matching its
`DRIVER` pattern is left out. The pattern finds files, not meaning: a reviewer
has to judge `search` and `expects` from the code. Files of recorded output,
Markdown, manifests and other `verification/` programs that read sessions to
derive values are outside it.

## Gaps for fisher-d4k.2

1. **The option list is also held outside sessions.** Two tests in
   `crates/uci/tests/session.rs`, the session checker with its tests, and
   `HANDSHAKE` in `piece-square-tables/restage.py` hold or count seven options.
   No successor is staged for them.
2. **The historical handshake test needs a change.**
   `the_active_handshake_retains_the_historical_hash_transcript` drops only
   the `Ponder` and `Syzygy` lines, so a `SelectiveSearch` line fails it.
3. **No file shows the default after a `false`.** The second successor never
   sets `SelectiveSearch`, as its original could not. D110 needs that case.
4. **The bench follows the default.** `crates/bench/tests/signature.rs` and
   `an_empty_directory_leaves_the_bench_at_275187_nodes` hold 275187, counted
   in exact search.
5. **Some D200 checks follow the default.** The two that run fisher
   (`halfmove_clock.rs` and `probing_below_root.rs` under
   `crates/fisher/tests/support/`) would leave exact search. The direct ones
   would not.
6. **One test compares the two kinds of search.** `table_age.rs` in
   `deepening` compares a default `Game` with the `search` crate entered
   directly.
7. **Relations between two runs are listed, not judged.** This covers the
   paired sessions as well as the `relation` rows.

After this change 189 `.uci` files are tracked. The 187 is the count at
984e3b24.

## Reproducing

With git and Python 3.9 or newer, from this directory:

```sh
python3 -I derive.py sessions | cmp - sessions.tsv
python3 -I derive.py check
python3 -I derive.py self-test
```

`derive.py` reads its inputs from 984e3b24 through git and never starts
fisher. `self-test` changes a staged file in memory in 23 ways, and each must
be refused for its own reason: a session dropped, repeated, misclassed or with
another digest; the option line missing, misplaced, doubled or with another
default; another record changed; a suite dropped or misnamed. Run on 2026-12-23 with
Python 3.9.6 and git 2.50.1.

## Claims

| Claim | Proved wrong by | Expected value from | Result | Revision |
|---|---|---|---|---|
| The manifest accounts for every live session exactly once | A tracked `.uci` file is missing, listed twice, or carries a wrong path, digest or class, or the counts do not add up to the tracked files | `git ls-files` and SHA-256 at the staged parent, derived again by a reviewer without the stager's script | 187 files, 186 live: 131, 53 and 2, and one historical. The second derivation is the reviewer's | 984e3b24 |
| Each successor is its original plus the one approved line | Outside comment lines, a byte comparison shows any difference other than `option name SelectiveSearch type check default true` added directly after the `SyzygyProbeLimit` line | D201 for the line and its place, the April 2006 UCI option passage and D155 for the form of a check option, and the two originals at 984e3b24 | One added line in each. The owner's disposition of the line is open | 984e3b24 |
| The two live handshake lists are the only ones a successor is owed | Another live session advertises the full list, or the historical handshake is counted as live | The tracked files and the session tests at the staged parent | Two live sessions hold any `option name` record, and both hold the full list. The lists outside sessions are gap 1 | 984e3b24 |
| Prior evidence stays active and nothing migrates | An existing file changes, an active check or harness reads the new directory, or the retained engine needs a staged file to pass | The parent tree, the diff and `scripts/check` | Only this directory is added. The commit and the pull request record the runs | 984e3b24 |
