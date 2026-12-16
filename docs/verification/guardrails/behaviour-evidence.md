# Evidence of behaviour

This page explains what each check can show about the engine.

- **Independent expected values.** A separate source can prove a claim wrong.
- **Published perft.** Published values check the engine independently.
- **Comparison with plain minimax.** The search is compared with fisher's own plain minimax, kept in the tests of `search`, on the published positions, seeded walks and examples reasoned by hand. Seeded walks exercise cases nobody selected by hand.
- **UCI transcripts.** The wired binary has to satisfy the GUI contract.
- **Bench signature.** A refactor has a stable observation the owner can check.
- **Strength record.** The owner can trace an improvement claim to a match.

The first ten published mates run in `scripts/check`. The weekly published suite runs in release mode and checks deep perft counts, all 100 published mates, plain minimax's four-ply node counts against sums of published perft counts, and that the plain minimax that looks past the horizon finds all 100 published mates at depth 3. Three parallel jobs check its form with cutoffs inside the depth against its form with cutoffs past the horizon, and run the comparisons moved to it and the checks of the transposition table with it standing in for the search. Run [`scripts/checks/check-published-suite`](../../../scripts/checks/check-published-suite) to repeat the suite locally.

Alpha-beta pruning retired the production search's exhaustive four-ply node-count comparison.

The suite also compares fisher's search with its test-only plain minimax on the six perft positions, the last position of each seeded walk, and all 100 published mate positions. It compares scores and best moves and checks bounds on the node count. Plain minimax checks that the score from the root's perspective holds after each move of the principal variation. A disagreement with plain minimax can occur even when the published checks pass. Independently, shakmaty replays the principal variation to verify that each move is legal and that the ending supports the reported score. On the mate positions, the suite also checks that the best move is the published move.

On the same positions, the suite checks that the interruptible search returns the same result as the ordinary search, including the node count, when its callback always returns `false`. This comparison can fail even when the ordinary search agrees with both the published values and plain minimax.

The weekly published suite is independent of the merge gates. GitHub notifies the account that last changed the workflow schedule if that account has Actions notifications enabled. No other action is taken on failure.

## Real-clock match

The weekly [real-clock match](../../../.github/workflows/clock-match.yml) plays 1,000 release games with one fisher binary as both engines at `10/1`. Two runners each play 250 complete color pairs in parallel. They share the same sequence through the 200 checked-in openings. The first part starts at opening 1 and covers game IDs 1–500. The second starts at opening 51 and covers game IDs 501–1,000. Each runner uses half its available cores rounded down (at least one) and gives fastchess a time margin of zero.

A hosted pass requires both parts, the exact 1,000 game IDs in the PGN and finish events, the expected starting position and colors for each pair, normal endings, and legal replay with matching ply counts and results. Each PGN record needs an explicit `Result` header and accepts the pinned writer's movetext. This consists of move numbers, standard algebraic notation for legal moves, brace comments and one matching final result. A console finish must agree with the JSON finish on the result. A loss on time, illegal move or abnormal reason fails the match even if the JSON termination says `normal`.

### Recognized JSON events

`tournament_started`, `game_started`, `move`, `game_finished`, `tournament_finished`, and `game_aborted`.

A `game_aborted` event fails the match and counts as an interruption. If its reason records a loss on time, it also counts as a loss on time. The other five kinds can contribute to a pass. Each part must have exactly one tournament finish, with reason `completed`.

### Diagnostics and evidence

The two admitted warnings cover a principal variation that continues after a draw by threefold repetition or the fifty-move rule. Each warning must match the pinned formatter and be followed immediately by `Info;`, `Position;`, and `Moves;`, in order. The position must be a valid ASCII FEN that round-trips through the reference parser. The pinned logger emits the group without colour escapes. An empty move list is `Moves;` followed by one ASCII space. Unknown output fails the match. Review the listed formats whenever the fastchess pin changes. [Pinned fastchess formatter](https://github.com/Disservin/fastchess/blob/d7b47e8dec6b564aaf4cbb2922ab37e6c6761e75/app/src/matchmaking/match/match.cpp#L785-L809)

The workflow runs Thursdays at 07:17 UTC and on manual dispatch, independently of the merge gates. GitHub notifies the account that last changed the schedule if that account has Actions notifications enabled. The maintainer triages scheduled failures using the summary and artifacts. Search Beads across all statuses and open pull requests first, then record the run, tested revision and failure evidence on the existing issue or file a bug labeled `needs-triage`. [Beads issue tracker](../../agents/issue-tracker.md)

At the play deadline the script interrupts fastchess, gives it time to save partial evidence, and kills any processes still in its group, including when fastchess has already exited. A local Ctrl-C also kills the group. Each runner uploads its PGN, log, command, fastchess version, runner details and summary even after failure. The other runner continues playing.

The aggregate artifact holds the joined PGN and summary for the evidence available. The join validates each part's assignment before translating fastchess's local PGN `GameId` and `Round` values to the original global sequence. The summary counts distinct games across both parts using the starting FEN and the legal moves in order. Clock readings, timestamps, engine names and other record metadata do not enter the count. The count has no pass threshold.

The summary reports the sum of the available play durations and the longest part's duration. When the runners start together, elapsed play is roughly the longer duration. Runner setup, verification, artifact transfers, queue delays and the final join add to the workflow elapsed time. The play duration can vary by about 10% with the runner's CPU, so a part can warn even when the engine has not changed.

After a loss on time, fastchess sends `stop` to a started engine and makes a second read of up to ten seconds if the first read yielded no usable `bestmove`. What consumed the full allowance in individual games remains unknown. [Pinned timeout handler](https://github.com/Disservin/fastchess/blob/d7b47e8dec6b564aaf4cbb2922ab37e6c6761e75/app/src/matchmaking/match/match.cpp#L738-L763) · [Delayed run](https://github.com/fernandobandeira/fisher/actions/runs/45683651168)

To repeat it locally, install the [pinned fastchess release](../../../strength/tools/install-fastchess) and install the replay library in a virtual environment with the same hash checks and build isolation settings as [the workflow](../../../.github/workflows/clock-match.yml). Run [the match script](../../../strength/tools/check-clock-match) with the path to fastchess and a new evidence directory to play all 1,000 games on one runner. To repeat the hosted layout, use `--part 1` and `--part 2` with evidence directories named `clock-match-1` and `clock-match-2` under the same parent. Run `strength/tools/check-clock-match --join PART_ARTIFACTS NEW_EVIDENCE_DIRECTORY`, where `PART_ARTIFACTS` is the parent directory. Put the new evidence directory outside that parent. The join checks the schedule and both parts. The single-runner command skips these checks.

### Real-clock match limits

Each play job has the limits below. The match step covers play, grace to save partial evidence, and build and replay. The job covers setup, the match step, evidence upload even after failure, and spare time.

| Work | Minutes | Seconds |
|---|---:|---:|
| Play deadline | 90 | 0 |
| Grace | 0 | 10 |
| Build and replay | 14 | 50 |
| Match step | 105 | 0 |
| Setup | 15 | 0 |
| Evidence upload | 3 | 0 |
| Spare time | 7 | 0 |
| Job | 130 | 0 |

The two play deadlines total 180 runner-minutes and run in parallel. The aggregate job has a separate 20-minute limit after both parts finish. The job limits allow up to 280 runner-minutes in all, with up to 150 minutes on the workflow's longest path before queue delays.

## Ponder match

fastchess has no setting for pondering, so [the ponder match](../../../strength/tools/check-ponder-match) uses python-chess as the GUI (D109 of fisher-r6y). It plays 1,000 self-play games at 2 seconds plus 0.05 a move, with pondering on for both colors. python-chess sends `go ponder` after each `bestmove` that names a ponder move. When the opponent plays that move it sends `ponderhit`, and otherwise `stop`. At the end of a game it sends `stop` to an engine that is still pondering. The games start from the checked-in openings, two games each with the colors swapped.

The script records every line python-chess writes to and reads from each engine, with the time it handled the line. It judges each game from that record and from the clocks it keeps itself. A game fails on:

- an engine error or exit
- an engine that does not answer: no `bestmove` 5 seconds past its clock or past the 250 ms after `stop`, judged as a loss on time or a late answer to stop as below; no `uciok` within 10 seconds of its start, or no `readyok` within 10 seconds of `isready`, judged by a fixed wait as below
- an illegal best move, or a ponder move that is not a legal move after the best move
- a loss on time
- a `bestmove` sent while the engine pondered: one python-chess handles before it writes `ponderhit` or `stop`, or one the script had read before it began to write that command
- a `bestmove` that answers no outstanding `go` (rule 1 of fisher-8ie): one read after every `go` had its `bestmove`, or one read in the same read from the engine as the line during which python-chess wrote the `go`, so that it was in the pipe before the `go` was
- a `bestmove` after `stop` while pondering that is not a legal move in the pondered position, with a legal ponder move after it, or `0000` when that position has no legal move (rule 5)
- a `bestmove` after `stop` that comes more than 250 ms after it (rule 3 with D10), or never comes

Every fault the record shows is judged. At the end of a game the script checks both engines again after the last one answers `isready`, because an engine checked first can send a line while the script waits for the other. A line sent after that fails the next game on the same engines. After the last game on two engines, the script sends `quit` and judges every line they send until they exit. A clean shutdown is part of the verdict: an engine that exits before the script sends it `quit`, exits with a status other than 0, or whose exit the script has not handled within 5 seconds of `quit` fails that game as exited before quit, non-zero exit status or hung on quit. The engines of a slot that started them and then found no game left to play are quit and judged the same way, and fail the run on their own. An engine that exits without a word, or with an `info string`, passes.

The run stops starting games after the first failed one. A run passes only when all 1,000 games end normally, every engine declares the `Ponder` option (D110: a GUI offers pondering only to an engine that declares it), and at least one `ponderhit` and one `stop` after a ponder move the opponent did not play were sent while an engine pondered. A `stop` that only ends a game does not count, so the path from `stop` to the next `go` is always tested. A run that never pondered cannot pass.

### The clock

An engine's clock runs from the `ponderhit` or the `go` of its move to the `bestmove` that ends the move, with no grace. After a `stop` the clock starts at the next `go`, because python-chess counts the time that way when it sets the clocks of its next `go ponder`. The time to answer `stop` is not charged to the clock. It is judged on its own against the 250 ms of rule 3, in the same way as the clock below.

The script can add time at both ends. At the start, the clock starts when python-chess begins to write the command, and the script stamps the moment the write returns. The difference bounds how late the engine can have received it. A write the pipe could not take at once leaves that moment unknown, and the bound becomes infinite. At the end, the script stamps the moment each pass of its event loop begins to poll the engines' pipes. A read of a pipe takes bytes that were not there when the poll of the pass before began: that poll found the pipe empty, or the read after it emptied the pipe. The script stamps that moment on the bytes as it reads them, and python-chess handles them in a later pass. The time from the stamp to the moment the line is handled is the most the script can have added to it, so a pause of the script after a poll is counted too. A read that fills the pipe transport's buffer may leave older bytes behind, so the bound is infinite for it and for every read after it up to and including the one that drains the pipe, and for any judgement of a missing answer made while such a read waits to be handled. A callback that schedules itself again at once keeps the loop from sleeping, so each pass, and with it the bound, stays short. An overrun larger than both bounds together is a loss on time, and a late answer to `stop` larger than both is a late answer to stop. An excess the bounds could cover fails the game as a clock not judged or a stop answer not judged, so the script's own delay is never reported as the engine's. A missing answer is judged the same way. When 5 seconds past the clock, or past the 250 ms after `stop`, pass with no `bestmove` handled, the engine lost on time or was late to answer `stop` only if it had not answered when the script last saw its pipe empty, later than its clock or the 250 ms ran out counted from the latest moment it can have received the command. Until the script can show that, it keeps waiting, looking again every 10 ms for at most 5 more seconds, because a pause of the script can outlast the wait while the answer waits in the pipe. An answer that comes is judged as any other. The spinning loop takes one core. The default concurrency is half the cores left after one for the script and one for the rest of the machine: 8 on 18 cores. The summary records the load average at the start and the end. Run the match on a machine with nothing else running.

### Fixed waits

Only the clock and the answer to `stop` are judged on time (rule 11, and rule 3 with D10). The other waits ask only whether the engine works at all, so they are fixed and generous, and take no account of the script's own delay: an engine hung if the script has not handled its `uciok` within 10 seconds of starting it, its `readyok` within 10 seconds of `isready` (at the start and at the end of a game), or its exit within 5 seconds of `quit`. Any answer the script handles within the wait is accepted, and one it handles later is not, whenever it arrived. An engine exited before `quit` when, just before the script writes `quit`, the script has handled its exit or the end of its output, or the operating system shows that its process has exited: the operating system knows before the script, paused, may have handled the notice. On macOS an engine is reaped as soon as it exits, so its process is gone; on Linux asyncio reaps it only when the script's event loop runs, so a paused script finds a zombie, which the script recognises without reaping it. The exit status comes from the process. The script's delays are milliseconds on a quiet machine, so a correct engine fails one of these only if the script stalls for seconds, and then the clock cannot be judged either.

### What a passing match does not prove

That no `bestmove` came early. The script fails a `bestmove` as one sent while pondering when python-chess handles it before it writes `ponderhit` or `stop`, or when the script had read it before it began to write that command, because then the order is proven. A `bestmove` the engine sends just before it receives `ponderhit`, and that the script reads after it writes `ponderhit`, looks the same as the answer to it. The staged sessions of fisher-2ha.1 test early release by rule 2 of fisher-8ie. Nor does it prove that no engine exited on its own: an engine that exits with status 0 just before it receives `quit`, but whose process is still there when the script writes `quit`, looks the same as a clean shutdown. The script fails an exit before `quit` only when it can prove the order.

### Stockfish and terminal positions

Stockfish 19 sends `bestmove (none)` at once when the ponder position is a terminal position. The UCI specification says not to leave pondering "even if it's mate", and fisher holds `0000` there (D107). The match therefore fails it by default. `--allow-release-on-terminal-position` counts such a `bestmove` instead of failing it, so that Stockfish can show that the script passes an engine that ponders. The script refuses the allowance, and fails the run without playing, unless the engine's `id name` starts with `Stockfish`. A run of fisher therefore always fails such a release.

### Running it

```sh
cargo build --locked --release -p fisher
python3 -I strength/tools/run-ponder-match target/release/fisher NEW_EVIDENCE_DIRECTORY
```

`run-ponder-match` installs the pinned python-chess in the clock match's cached virtual environment. `--games` and `--concurrency` change the number of games and the concurrency for a short run. The evidence directory holds the summary, the PGN, one JSON record per game, and the transcripts of a failed game.

The [fixtures](../../../strength/tests/test-check-ponder-match) run [planted stand-ins](../../../strength/tests/ponder-match-fixtures/stand-in) in `scripts/check`. Each stand-in breaks one thing: it answers `go ponder` at once, overruns its clock after `ponderhit`, names an illegal ponder move, exits in the middle of a game, sends an illegal best move, never names a ponder move, names a ponder move the other copy never plays or always one it plays, releases its move at once on a terminal position, answers `stop` with an illegal move or with `0000`, answers `stop` late or never, sends a `bestmove` twice (after one with no ponder move, after a checkmate, or after `stop`), or does not declare `Ponder`. Two stand-ins send their last `bestmove` again after their `readyok` at the end of a game: one while the script waits for the other engine, one after the script has judged the game. One fixture plants a 160 ms delay in the script's own write of a `go`, and the game fails as a clock not judged, not as a loss on time. Two fixtures pause the script for 350 ms right after a poll, while a stand-in answers a `go` in 85 ms or a `stop` in 30 ms: the games fail as a clock not judged and a stop answer not judged, not as a loss on time or a late answer to stop. Two more do the same with 600 bytes of `info string` ahead of the answer while the script reads at most 256 bytes at once, so the answer comes in the read that drains the backlog: the verdicts are the same. One pauses the script for 1.0 s, past the clock and the fixtures' 500 ms wait past it, while the stand-in answers in 85 ms: the game fails as a clock not judged; a stand-in that never answers its first `go` still loses on time. One has a stand-in release its held move just before the first `ponderhit` and the script read it before writing `ponderhit`: the game fails as a `bestmove` sent while pondering. Four stand-ins shut down badly: one exits right after its last `readyok`, before it is sent `quit`; one exits 100 ms after that `readyok` while the script pauses before its shutdown until it has exited (a zombie on Linux, reaped on macOS), so the script writes `quit` before it has handled the exit or the end of the output, and it fails as exited before quit too; one exits with status 17 on `quit`, and one exits 650 ms after `quit`, past a quit wait of 500 ms; it fails as hung on quit also when the script pauses for 900 ms after writing `quit` and handles the exit only then. Two more stand-ins never answer `uci`, or `isready` at the end of a game, and fail as hung. A stand-in that exits with status 17 on `quit` only when it played no game fails a run of two games in three slots, from the slot left without one. The fixed waits accept a correct engine whatever the script's own delay within them: the script waits 600 ms before it writes `uci`, or pauses for 600 ms after writing it while it reads the 2,000 bytes of `id author` before `uciok` 64 bytes at a time, or learns of a prompt exit 800 ms late, and the runs pass. A stand-in named Stockfish releases `bestmove (none)` on its terminal ponder position just before the `stop` that ends a game, and the script reads it before writing `stop`: with the allowance, the release is counted once and not judged again as the answer to `stop`. The stand-in that ponders correctly passes, and so does one that sends an `info string` on `quit`.
