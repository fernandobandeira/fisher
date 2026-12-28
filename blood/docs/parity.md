# Parity checklist

Every claim the experiment makes about the candidate, against the control at `8deb2807e876d4f432a8ace03ba0bf291c396149`.

This is the only place a result is stated. It lists what was checked and what was not. It does not claim that the two engines are equivalent: a line shows agreement on the inputs its check uses, and the [open gaps](#open-gaps) name what no check covers.

`Pending` means no run is recorded. It does not mean a run passed or failed.

## What was tested

The results below were taken before the port had a commit, so they name source snapshots. The candidate is the engine in snapshot E: the seven packages at these Git trees, and the release executable `blood build fisher.main --release` makes from them.

| Package | Git tree at snapshot E |
|---|---|
| `bench` | `0ed829ece4e22acba838d30c8a838edd580af428` |
| `deepening` | `1d7b952c9ba151e57ceced6acc0a8465856e2dc9` |
| `fisher` | `b17cd9c4d4ec0f7ffbe53335e301ee539c5c4a11` |
| `rules` | `18f267d76f35d528d0e3366097923682182c1aad` |
| `search` | `632674a2284f69669b7b03e78170a17ed5419e6a` |
| `tablebase` | `4ac71831a824bb895d0f390fee5a98d5c0ff84a6` |
| `uci` | `51a2eb7e0d189740dc04b51ad200c668004da3a2` |

`git rev-parse <commit>:blood/<package>` prints the same value for a commit that holds the same package. A result here covers a later commit only for the packages whose trees still match, and only when the executable built there has the same SHA-256.

| Snapshot | Whole-repository tree | Release executable SHA-256 | Differs from the one before in |
|---|---|---|---|
| A | `0d48552b3998602ecc31f31f03ac2c5b632705b2` | `780ec0eadb2b0018a44080b260d6bf61d16ff7244527a9893850daf590822377` | |
| B | `cc6b54b8e0e7ab8df085afe5e064677fa73fbb74` | `b11f4af829a99850da59d647afa3b1cbaae436223786c2e028a603fdfced77ff` | The tablebase cache |
| C | `29fef04edd425e964165b629f2958c47fb041b3b` | The same as B | Evaluation, exchange, history and move order declarations of `search` made private |
| D | `32b6009e5c8d40b92f14eb935cbfdadb357afdd9` | `b07c35bbab42cd7adaf6053a7089b2dcb026d971e251742a974033fdca9af289` | The game owns the open tablebase files and closes them. New and changed tests in `bench`, `deepening` and `tablebase`. New guard controls |
| E | `216afd4f245d96fa6bffb692a525bdadc0096884` | The same as D | One more tablebase test, and tool and documentation edits |

All runs were on one arm64 macOS 26.5.1 machine with Blood 0.0.25 (store vintage `e480e909`) and Rust 1.99.1, while other work used the machine. The control executable was built from the pin and has SHA-256 `b2a56abbcc81f3114b21755008032a241d6c0e1dc89c68bd21ba5fa25b784cc4`. Apart from `blood/` and the workflow, snapshot E is the pin. The raw logs stayed on that machine. The tickets hold the summaries.

### The integrated candidate

These runs used the game-owned tablebase cache and executable `b07c35bb…`. Snapshot D failed the lint check because a test could skip all its assertions. Snapshot E corrected that test and passed the full gate.

| Check | Result | Snapshot |
|---|---|---|
| `blood/check self-test` | Passed. Every planted fault rejected, including a lint settings file and a deleted or replaced required test | E |
| `blood/check` | Passed. 78 tests executed, none cached: bench 3, deepening 26, fisher 1, rules 14, search 19, tablebase 11, uci 4. The release build answered `isready` | E |
| Every test in release, with the 224 downloaded tables and the weekly perft depths | 78 of 78 executed and passed | E |
| `blood/oracles/check rules` and `search` | 1 of 1 and 2 of 2 executed and passed | D |
| `blood/oracles/transcripts` | All 338 registrations ran and passed. See B13 for what that covers | D |
| `blood/oracles/pondering` | 130 of 130 trials in 13 cases, slowest 0.2 ms | D |
| `blood/oracles/tablebase-timing` | 20 of 20 trials within 250 ms, slowest 3.2 ms. A table replaced by one with a bad magic number was rejected with exit status 1 | D |
| Open tablebase files, watched by hand with `lsof` | Both KNNvKP tables stayed open across `ucinewgame` after the files were replaced, unlinked or renamed, the search returned `g2f3` before and after, and no table was open once tablebases were disabled | D |
| `blood/fisher/check-input` | 3 of 3 groups passed | D |
| FEN comparison with `--binary` | 174,000 of 174,000 commands agree on seeds 1 and 2 | D |
| Ponder match, 4 games | 4 of 4 ended normally. Longest wait after `stop` 72.8 ms | D |
| `compare.py check --samples 7` | Passed: six perft counts at depth 3, 380 staged positions, bench counts equal in all seven samples, 12 of 12 UCI searches | E |
| `blood/check coverage`, default sample | 18 of 19 probed function entries observed, of 330 eligible. Only `fisher.main` was not entered | E |
| `blood/check mutation`, default sample | 15 of 15 sampled mutants killed, of 360 eligible | E |

### Follow-up checks with the same executable

Four extra tests in `uci` brought the total to 82. The UCI package tree became
`2c4fb3f042714f01c24a4a0bdd00254fbd8217c5`. The release executable kept
the same SHA-256 as E. All 82 tests ran and passed with the weekly perft depths
and 224 additional verified tables. The ordinary package checks also ran all 82
tests without cached verdicts.

An additional sample exposed a blind spot in the default selection. Using Python
3.12.15, shuffle the list from `candidates` for each package with
`random.Random("8deb2807/mutants/" + package)` and take the first six, or
all if fewer. On E, 26 of 30 edits failed tests. The four survivors changed
move length, the `moves` marker, quoting of Unicode whitespace and detection
of a regular file on stdin. After adding the tests, all six UCI edits in the
same sample failed. Shuffling the function list independently with
`8deb2807/entries/` and the package name reached 29 of 34 sampled entries.
These samples do not establish a coverage floor.

The timed tablebase check now also uses `random-5:1242` from the staged
root ranks. Both engines passed 40 trials each across the two positions.
A copy that skipped DTZ on the second position returned `f2e1`, outside the
staged best moves. The control and the candidate also played identical games
on opening 1 with colors exchanged at 1,000,000 nodes per move. Repeating
the first opening on a new build still covers only one of the 100 D80 pairs.

## Filling in a line

A line gets a Result only when all of this is true:

1. The Result names what was tested: a commit of `blood`, or a snapshot from the table above.
2. The run [executed](gates.md#a-run-that-executed). Copy its counts into Result, such as `6 of 6 match` or `picked=41 executed=41 failed=0`.
3. The check has been [shown failing](gates.md#showing-a-check-fail) on a broken copy, and the ticket in the Check column records that run.
4. The command in the Check column is the command that was run.

A failed run is a Result too. Write what failed and leave the line open. A run on part of the engine, or on a snapshot before A, is a [pilot report](#pilot-reports) and does not fill a line.

In "Expected value from", **outside** means a witness from outside both engines, **control** means the control's own output, and **mixed** means both. [Independent assets](assets.md) explains why the difference matters.

## Behaviour

Run commands from the repository root. `compare.py` stands for `python3 -B blood/compare/compare.py`. `$C` is the absolute path of the release executable. `$D` is a new directory outside the checkout.

| # | Claim | Proved wrong by | Expected value from | Check | Result | Tested |
|---|---|---|---|---|---|---|
| B1 | Legal moves are generated as published | A perft count differs for any of the six positions | Outside: `perft.epd` | `blood/check` (`.1`). `compare.py check $D` (`.8`). The rules test with `FISHER_PERFT_DEPTHS=6,5,7,5,5,5` | rules 14 of 14. Six of six counts match at depth 3 in both engines. The weekly depths passed. Depth 5 through `compare.py` matched on C, before the last tablebase change | E |
| B2 | Legal moves, resulting positions, check and hashes agree on positions nobody picked | A missing or extra move, or a FEN, check or hash mismatch on a seeded game | Outside: shakmaty 0.30.3 | `blood/oracles/check rules` (`.11`) | 1 of 1: 41 games, 5,202 positions, 154,459 successors | D |
| B3 | Legal moves come in the control's order | A move, resulting position or hash differs at any of the 380 staged positions | Control: `legal-move-order/moves.tsv` | `compare.py check $D` (`.8`) | 380 of 380 match in both engines | E |
| B4 | The position hash is the published one | A hash differs from a Polyglot key, or a staged pair compares wrongly | Outside: `position-hash/` | `blood/check` (`.1`) | Passed within the 14 rules tests | E |
| B5 | FEN is accepted, rejected and written as staged, and as the control's reference readers read it | A verdict, a diagnostic or a round trip differs, or the three readers disagree on a generated command | Mixed: the staged FEN verdicts, the FEN transcripts, and the [FEN comparison](gates.md#what-must-pass) | `blood/check` (`.1`). `blood/oracles/transcripts $C` (`.10`). `scripts/checks/fen-comparison/run.py <manifest> --binary $C` | Rules tests and transcripts passed. 174,000 of 174,000 generated commands agree | D, E |
| B6 | Evaluation, static exchange evaluation and move order match | A different evaluation, exchange value or order on a staged case | Mixed: `piece-square-tables/`, `static-exchange-evaluation/`, `losing-captures/` | `blood/check` (`.2`) | search 19 of 19 | E |
| B7 | Tablebase probes give the published results and reject broken tables | A WDL or DTZ value differs, or a bad file is accepted | Outside: `syzygy/` | `blood/check` (`.3`, `.14`). The tablebase tests with `FISHER_BLOOD_SYZYGY_DOWNLOAD` set to the 224 downloaded tables, each checked against the manifest | tablebase 11 of 11, and the run with the download passed. On A the run with the download failed at `tablebase_tests.blood:81`: largest piece count 5 where 7 was expected | E. Failed on A |
| B8 | Exact search gives the staged root scores | Any of the 625 root move scores at the 42 staged depths differs | Outside: `past-the-horizon/iteration-17/active/root-scores.tsv` | `blood/oracles/check search` (`.11`) | Executed and passed | D |
| B9 | Exact search finds the published mates | Any of the 100 mates in two is missed at depth 4 | Outside: `mate-in-two.tsv` | `blood/oracles/check search` (`.11`) | Executed and passed | D |
| B10 | The search reaches the same nodes | Any of the six bench counts differs from 13017, 102899, 3617, 25108, 47000, 73100, or the total from 264741 | Control: `crates/bench/tests/signature.rs` | `blood/oracles/transcripts $C` (`.10`). `compare.py check $D` (`.8`) | Both bench tests passed. The six counts and the total matched the control in all seven samples | D, E |
| B11 | Search reports match the control line for line | A reply to `go depth 5` or `go nodes 1000` differs on any of the six bench positions, with `nps` and `time` values left out, or a reply is duplicated or unasked | Control | `compare.py check $D` (`.8`, `.15`) | 12 of 12 searches match, and the depth-5 node counts equal bench | E |
| B12 | Depths, limits, clocks and reports are scheduled as in the control | A wrong depth, time reading, admitted node, mate score or delivered move | Mixed: the tests and fixtures named on `.5` | `blood/check` (`.5`) | deepening 26 of 26 | E |
| B13 | The executable passes the control's executable tests | Any of the 2 bench tests or 336 registered transcript tests fails or does not run | Mixed: the control's tests and transcripts, from the pinned commit | `blood/oracles/transcripts $C` (`.10`) | All 338 registrations ran and passed: 2 bench tests, 335 transcript tests, and the FEN reference reader. They are not 338 checks of the candidate. A stand-in that only exits with status 77 failed both bench tests and 228 of the 335 transcript tests. The other 107 pass without a working engine, and the FEN reference reader never starts it | D. Also A and B |
| B14 | `stop`, a due `ponderhit`, `quit` and end of input release the move in time | A `bestmove` later than 250 ms after the command, an early or extra line, or a process that does not exit | Control: the 250 ms limit of the [ponder match](../../docs/verification/guardrails/README.md#evidence-of-behaviour) guard | `blood/oracles/pondering $C` (`.12`, `.15`). `blood/oracles/tablebase-timing $C <tables>` (`.14`) | 130 of 130 trials in 13 cases, slowest 0.2 ms. On the tablebase root, 20 of 20 trials, slowest 3.2 ms | D |
| B15 | The session follows the pondering model | A `bestmove` that is early, missing, repeated or out of order on any of the 24 schedules | Outside: the model's schedules in `verification/fixtures/pondering-replays.tsv` | `blood/check`, through `blood/uci/pondering_tests.blood` (`.12`) | uci 4 of 4 | E |
| B16 | The two engines play the same games under a node limit | The two games of an opening pair differ, over 100 opening pairs at 1,000,000 nodes per move | Control: the [identical games check](../../strength/README.md#identical-games-under-a-node-limit-d80) | `compare.py series --first 1 --count 100 --nodes 1000000 $D` (`.8`) | Pending. Shorter pilots are listed below | Pending |
| B17 | Redirected input, input diagnostics and end of input are handled as in the control | A stall or wrong reply on a regular file or `/dev/null`, a diagnostic that differs, or no single `bestmove` at end of input while pondering | Control: replies of the pinned executable | `blood/fisher/check-input $C` (`.6`) | 3 of 3 groups passed | D |
| B18 | Ponder games finish without a protocol fault | An illegal move or ponder move, a loss on time, a `bestmove` while pondering, a late answer to `stop`, an engine error or an unclean exit | Control: the ponder match guard | `python3 -I strength/tools/run-ponder-match $C $D --games 4 --concurrency 1` | 4 of 4 games ended normally, with 359 `ponderhit` and 139 `stop` sent while pondering. Longest wait after `stop` 72.8 ms. The candidate played itself | D. Also C |
| B19 | The game keeps tablebase files open between searches and releases them when tablebases are replaced or disabled, as the control does | A table is opened again for each probe, a replaced file is read through old offsets, or a file stays open after tablebases are disabled | Control | The tablebase and deepening tests in `blood/check` (`.14`). By hand: `lsof` on the running engine | Tests passed (E). By hand, as in [the table above](#the-integrated-candidate) (D). No tool in the repository repeats the `lsof` observation | D, E |

The search claims need care. B8 and B9 judge exact search only: selective search off, an empty transposition table, no tablebase. Search with default options is judged by B10, B11, B13 and B16, and all four rest on the control.

## Guards

| # | Claim | Proved wrong by | Expected value from | Check | Result | Tested |
|---|---|---|---|---|---|---|
| G1 | The experiment leaves the control unchanged | `git diff --stat 8deb2807e876d4f432a8ace03ba0bf291c396149 -- . ':!blood' ':!.github/workflows/blood.yml'` prints anything | The pin | That command, and step 1 of `blood/check` | Prints nothing | E |
| G2 | The repository is still green | `scripts/check` fails | The control's check | `scripts/check` | Pending | Pending |
| G3 | Each source guard rejects its negative control | Any of the faults listed under [showing a check fail](gates.md#showing-a-check-fail) is accepted | The control's guard inventory | `blood/check self-test` (`.7`) | Passed: every listed fault rejected | E |
| G4 | A cached verdict never counts as a run | A report with a cached verdict is accepted, or a test still passes after the file it reads changes | Fault injection | `blood/check self-test` (`.7`). The `fault` and `unchanged-default` stages of `compare.py development $D` (`.8`) | Self-test passed (E). In 3 of 3 pairs the unchanged Blood run was reported as a cached verdict and not counted, and both engines ran and failed the wrong assertion (B) | B, E |
| G5 | The candidate passes its own check | Any step of `blood/check` fails | `blood/check` | `blood/check`, and the `blood-check` job | Passed: 78 tests in seven packages, none cached, and the release build answered `isready`. Failed on A, where `blood lint` warned of a discarded failure in `tablebase.make_handle_slot`. The CI job has not run | E. Failed on A |
| G6 | Each package's own tests detect changes to its code | A surviving mutant | Each package's tests | `blood/check mutation --limit-per-package 0` (`.7`). Record killed, survived and unresolved for each package | Pending for the full set. The default sample killed 15 of 15, out of 360 eligible. `bench` and `fisher` have no eligible mutant | Sample on E |
| G7 | Each package's own tests reach its code | An unobserved function entry | Each package's tests | `blood/check coverage --limit-per-package 0` (`.7`). Record observed of probed for each package | Pending for the full set. The default sample observed 18 of 19, out of 330 eligible | Sample on E |
| G8 | Every control guard has a counterpart that rejects the same faults | A line of the [counterpart table](gates.md#guard-counterparts) with no counterpart, or a counterpart with no negative control | The control's guard inventory | Read the table against G3 and G4 | Not met. Gaps 5 to 9 name the guards with no counterpart | E |

G6 and G7 describe a sample of three candidates per package. They are not a measure of test strength and are not comparable with the control's mutation results or coverage floors.

## Strength and speed

| # | Claim | Proved wrong by | Expected value from | Check | Result | Tested |
|---|---|---|---|---|---|---|
| S1 | The candidate does not play weaker than the control | The no-loss test does not pass | SPRT bounds of -10 and 0 Elo | [`blood/strength/clocked-sprt`](../strength/README.md#clocked-sprt) (`.13`) | Pending. The adapter needs a committed candidate | Pending |
| S2 | The candidate searches at a known speed relative to the control | The bench counts differ, or the timed runs were taken under load | Control | `compare.py check --scope bench --samples 5 $D` on an idle machine (`.8`) | Pending. The counts matched in every sample. The timings were taken under load and settle nothing: the ratio of median nodes per second, candidate over control, was 0.93, 1.30 and 1.15 in three runs on the same day | Pending |
| S3 | The candidate never loses on time or plays an illegal move in real-clock play | A match reports one | The match runner | [`blood/strength/check-clock-match`](../strength/README.md#real-clock-match) (`.13`) | Pending. The match has not been played | Pending |

## Effort

| # | Claim | Proved wrong by | Expected value from | Check | Result | Tested |
|---|---|---|---|---|---|---|
| E1 | The wait for a verdict after the same test edit is known for both engines | A stage that did not execute counted as a run, or a fault that passed | The same edit and recorded commands | `compare.py development --pairs 3 $D` (`.8`) | Three pairs passed. The stage medians are in [measurement](measurement.md#recorded-timings). They were taken under load and cover one edit to one test | B. `rules` is unchanged since |
| E2 | Agent effort for the same change is comparable | Unequal slices, a hidden retry, or a cached verdict presented as a run | The [agent effort protocol](measurement.md#agent-effort) | Paired slices under that protocol | Pending. One pilot slice is recorded in [measurement](measurement.md#the-pilot-slice) | Pending |
| E3 | The cost of the port is on record | A ticket of `fisher-38nd` without times, attempts, interventions, faults and gaps | The [ticket record](workflow.md#what-goes-on-the-ticket) | `bd comments <id>` for each child of `fisher-38nd` | Pending. Each of the fifteen children has an evidence comment. Nobody has read them against the record list | Pending |

## This documentation

| # | Claim | Proved wrong by | Expected value from | Check | Result | Tested |
|---|---|---|---|---|---|---|
| D1 | Evidence is reproducible | A Result above without a command and a tested snapshot or commit, a command that does not exist there, or a guard treated as equivalent without a negative control | The evidence rules, the guard inventory and the recorded runs | Read this file against the source. Run each command named in a filled line | Pending. Not yet read by anyone other than its writer | Pending |

## Pilot reports

Runs on snapshots before A, or on parts of the engine. They show a check working and are kept for the record. None of them fills a line above.

| What ran | Candidate | Outcome | Recorded on |
|---|---|---|---|
| First whole-engine pass of the control's executable tests | Executable `4f7da74b5a0ded61ba8e8d1bc41435725f49614ffe315a371714a6b3350ed7b4` | All 338 registrations passed. B13 says how many of them depend on the candidate | `fisher-38nd`, `.6` |
| Identical games, 4 opening pairs at 10,000 nodes per move | The same executable | Identical. Far short of the 100 pairs at 1,000,000 nodes the check requires | `fisher-38nd` |
| Identical games, 1 opening pair at 1,000 nodes | Executable `8b5c6990d00cb2e208a12b31099b76425339860f2cb6de4f7eac00d7cba17479` | Identical, 126 plies. A control copy with selective search off was rejected at ply 102 of opening 1 | `.8` |
| Identical games, 1 opening pair at 1,000,000 nodes | Executable `f92485e14b86f33503f1bfd1d4ad4d6a7bc59c3723db580b17722c7a458b83c6` | Identical | The coordinator's run |
| Release of the held move, 11 cases of 20 trials | Executable `4f7da74b…` | 220 of 220, slowest 8.6 ms. The control passed 220 of 220, slowest 22.4 ms | `.12` |
| Comparison binding and shutdown probes | Executable `cfa4d64f243dd46681ab4c38a9867eb73b7254b8cf9779da1c8763dc9f962944` | The revised checks rejected a duplicate `bestmove`, unasked output, bench counts on standard error, and a session that drops the owed move on `quit` or end of input. The candidate passed | `.15` |
| Tablebase root ranking, with tables reopened on every lookup and then with a cache for one probe | The second: executable `fd78f2ca4a52f29c38cbdb5c3c9e57575c7810074d96212b71b3d05e2c0b4de1` | Median release 109 to 118 ms before, 8 to 9 ms after, 22 ms for the control. 20 of 20 trials within 250 ms in each. A copy that read whole tables failed 20 of 20 | `.14` |
| Sampled mutation and function-entry measurement | A snapshot before the tablebase cache | 15 of 15 sampled mutants killed of 355 eligible. 16 of 19 probed entries observed of 314 eligible | `.7` |
| Strength adapters, on a frozen copy of the sources | Executable `ca073c344cda3fef1a4f0857d0a250b0bbcc4dc60cf13757cb50d791a6b076a9` | SPRT: one pair at 10+0.1, no verdict. Clock match, two games: the candidate lost one on time by 58 ms. In a retry with the same executables the control lost both on time. The cause was not found, so the trial shows nothing about time safety | `.13` |
| The same edit by two agents | `blood/rules` at the tree above | One slice. See [measurement](measurement.md#the-pilot-slice) | `.8` |

## Open gaps

Each gap says what would close it. None is closed by argument.

1. **No commit and no hosted run.** Results rest on local source snapshots. Closed when each filled line is repeated on a commit of `blood` and the `Blood experiment` workflow has run on it.
2. **One machine, under load.** Every run was on one macOS arm64 machine while other agents built on it. The CI jobs run on Linux x86_64. Closed for a line when its check has run on a second system, and for timings when they are taken on an idle machine.
3. **A refused table allocation ends the candidate differently.** The control reports the failure and exits with status 1. When the allocator refused during the port, the candidate stopped with status 101 and no message, because `Vec.filled` cannot report failure in Blood 0.0.25. The observation was not tied to a recorded snapshot. Closed by a fallible allocation and a test that provokes the refusal in both engines.
4. **Search with default options has no witness from outside both engines.** B8 and B9 judge exact search. Late move reduction, principal variation search, aspiration windows, null move and transposition table reuse are judged only against the control, so a fault the port shares with it is invisible. The control's in-crate search references are not ported. Closed by a witness from outside both engines for search with default options.
5. **Mutation is narrow and sampled.** `blood/check mutation` flips `==`, `!=` and constant boolean functions, and the recorded run tried three per package. There is no list of reviewed equivalent mutants. Closed by a mutant set that covers arithmetic, comparisons other than equality, and removed statements, run in full, with every survivor explained.
6. **Coverage counts function entries and is sampled.** A function entered once counts as covered whatever its branches do, and there is no floor. Closed by a branch or region measure, run in full, and a reviewed floor.
7. **Lints have no mapping, and visibility is unchecked.** No table pairs each Clippy lint the control enforces with a Blood rule. There is no formatter, no complexity limit and no counterpart to `unreachable_pub`. Closed by a negative control for each lint in the control's `Cargo.toml`, or a recorded decision to go without it.
8. **Nothing checks which files are compiled or read.** The control's source path guard has no counterpart. Closed by one, with its negative control.
9. **The guards are not guarded.** `blood/` is outside `.githooks/protected-paths`, no hook runs `blood/check`, and no ruleset requires the `Blood experiment` workflow. Closed by the owner's decision, since each of those is a change to the control.
10. **Types became integers, and `search` exports more.** Colors, pieces, squares and promotions are `i64` codes, and `search` has public functions and types the control keeps private. See [architecture](architecture.md#where-the-port-differs-from-the-control). Closed by tests that reject out-of-range codes at each public function, or by types, and by making private what no other package calls.
11. **Slow control evidence is partial.** The identical games check needs 100 opening pairs at 1,000,000 nodes and one pair was played. The weekly perft depths and the downloaded tablebases ran by hand. The ponder match played four games. The real-clock match has not been played. Closed for each when it has run in full on a commit and the run is recorded here.
12. **Open tablebase files are watched by hand.** B19's `lsof` observation has no tool. Probe speed across searches, concurrent use and timing on Linux are unmeasured. Closed by a check that counts open files on both engines.
13. **The pondering replay is scripted.** It shows the order in which the session handles scripted events. It does not exercise the input reader or the scheduling of the search worker. The process probe sees only UCI lines and elapsed time. Closed by a replay that drives the built executable through the model's schedules.
14. **No claim of strength is tested.** S1 is pending. Until it passes, nothing says the candidate plays as well as the control.
15. **Speed is unmeasured.** The three bench ratios recorded under load range from 0.93 to 1.30. Closed by S2 on an idle machine.
16. **Agent effort is unmeasured.** E1 times commands. E2 has one pilot slice.
17. **The toolchain is young.** Blood is pinned at 0.0.25 and installed from a release archive whose sha256 the workflow checks. Nothing checks the compiler or its standard library against an advisory list, and no second Blood version has built the candidate.
