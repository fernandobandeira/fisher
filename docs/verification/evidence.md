# Evidence

A change is not done when its author says it works. It is done when each claim it makes has survived an observation that could have proved it wrong.

## The rule

For every claim that matters, write three things down before the code exists:

1. The claim, in one sentence.
2. The observation that would prove it wrong.
3. Where the expected value comes from. It must not come from the agent that writes the code.

The human decides which claims matter. Agents do most of the work of testing them.

## Where an expected value can come from

Best first:

1. **A published result.** Perft counts for the standard positions; the solutions to a mate or tactics suite.
2. **An independent implementation.** Another engine or library is asked the same question: which moves are legal here, what is the perft count at this depth.
3. **An invariant the human approved.** "Unmaking a move restores the position exactly", checked over many generated positions.
4. **A statistical test with SPRT bounds fixed before play.** The gain and no-loss tests for claims of strength.
5. **An example the human approved**, written from the requirement by someone who has not seen the patch.

These are not evidence:

- A test whose expected value the implementer got by running its own code.
- A second model reading the same patch and agreeing with it.
- A check that has never been seen to fail. Show a new check failing once, against the old code or against a deliberately broken copy, before relying on it.

Values of kinds 1 and 5 live in [`verification/expectations/`](../../verification/expectations/README.md), are committed before the code that has to meet them, and are not edited by the implementer. For [a case first found in review](#a-case-first-found-in-review), follow the steps below.

## A case first found in review

If a case first comes to light in review and the code under review already handles it correctly, the regression test may be staged after that code. Record the new case and its source when review uncovers it. The change’s original claims table and every other evidence rule still apply.

1. Someone other than the implementer derives the expected value from a published result, an independent implementation or an external tool. Never use fisher's own output for this case.
2. That same person commits the case and its expected value in a separate commit before activation.
3. Before activation, show the staged test failing for the intended reason on a deliberately broken copy of fisher and record the run in the ticket or pull request. Do not commit the broken copy.

Activate the staged case unchanged and compare it with the staged file.

This permission does not cover cases known or planned before review. Commit planned values before implementation. If review uncovers incorrect behaviour, commit the expected value before the fix.

## When a reference disagrees

An independent implementation is a witness, not the judge. When fisher and the reference give different answers:

1. The test fails and work stops. Do not change fisher to match the reference.
2. Settle the position against the rules of chess, with a third implementation as the tie-breaker.
3. If the reference is wrong, the position goes into `verification/expectations/` as an example the human approved, and the comparison skips it by name.

Two implementations can also be wrong in the same way, and a comparison cannot see that. Published results cover it, because they come from neither.

## What this looks like for a chess engine

These are the starting examples. The grilling for each feature settles the real list.

| Claim | Proved wrong by | Expected value from |
|---|---|---|
| Move generation is correct | A perft count differs from the published count for a standard position | Published tables |
| It stays correct on positions nobody picked | The legal moves differ from a reference engine's on a random reachable position | Independent implementation |
| Making then unmaking a move loses nothing | The position after unmake differs from the one before make | Invariant |
| The incremental hash is right | It differs from the hash computed from scratch | Invariant |
| A canonical FEN survives a round trip | Parsing then formatting changes the canonical string | Invariant |
| This change does not alter behaviour (a refactor, a speedup) | The bench signature changes: the total node count of iterative deepening to depth 5 over fixed positions | The previous revision |
| This change plays the same games under a node limit | Any two games in an opening pair differ in the [identical games check](../../strength/README.md#identical-games-under-a-node-limit-d80) | The previous revision, playing the same opening with the colors exchanged |
| This change plays stronger | The gain test does not pass | SPRT bounds of 0 and 10 Elo |
| This change does not play weaker | The no-loss test does not pass | SPRT bounds of -10 and 0 Elo |
| It never plays an illegal move, crashes or loses on time | A match of many games reports one | The match runner |
| It speaks UCI | A scripted session differs from the expected transcript, or a match runner cannot finish a game | The protocol specification |

Choosing the right observation is the part to argue about. A test that passes under the wrong conditions answers a different question: a perft run that never reaches an en passant capture says nothing about en passant.

## Claims of strength

The gain test settles "this change plays stronger". The no-loss test settles "this change does not play weaker". Both run on a clock against the revision the change is based on. Only a pass accepts the claim. If the test reaches 10,000 pairs without a verdict, the result is inconclusive.

The node-limited series is the repeatable record and judges no claim of strength. See [Clocked SPRT](../../strength/README.md#clocked-sprt) for how to run or replay the test.

## The claims table

Every ticket lists its claims when it is written. The report or pull request that closes it fills in the last two columns.

```markdown
| Claim | Proved wrong by | Expected value from | Result | Revision |
|---|---|---|---|---|
| Legal moves are generated correctly from the six standard positions | Any perft count to depth 5 differs | verification/expectations/perft/perft.epd | 6 of 6 match | 3f2a91c |
```

Below the table, list anything still undecided: a claim nobody could test, a finding the human has to accept or reject. An empty list is stated as "Nothing open".

## What is worth its cost here

- **Always:** perft against published counts, comparison with a reference engine on random positions, invariants as property tests. `scripts/check` also runs, once in release, fourteen ignored checks against or of the plain minimax that looks past the horizon, which are too slow to run once per mutant: every form of it on every line of `verification/expectations/past-the-horizon/iteration-17/active/root-scores.tsv`, its forms with and without cutoffs on its small corpus, agreement with the plain minimax before it on the whole comparison corpus when the walk uses the evaluation at the horizon, the comparison on its small corpus with it standing in for the search, as it is and broken, its form with cutoffs inside the depth against the two slower forms on the small corpus, that form's two broken copies failing against each, and that form on two cases of the checks of `table_positions` and `draws`: the tie that follows the previous variation and the staged root scores of the two openings. It checks that the staged draw scores hold with the second occurrence and compares the published perft roots with Syzygy enabled against that third form. It also runs the reference-only MultiPV corpus and empty-table Syzygy comparisons, and checks every row of `verification/expectations/syzygy/options/past-the-horizon/root-scores.tsv` against the reference with the Syzygy options. The default tests check the rows to depth 2.
- **For every change to search, evaluation or time management:** the [bench signature](../process.md#recording-the-bench-signature), and an SPRT result when the claim is strength.
- **Pull requests:** Run the [mutation proof check](guardrails/mutation.md) on every ready pull request's test merge commit, including prose-only changes. Require per-crate region coverage at or above the [reviewed floors](../../.cargo/coverage-floors.json).
- **Main pushes:** Run the mutation proof check on each pushed commit.
- **Daily and manual:** Mutation-test the whole workspace on the sampled `main` commit. Recheck every reviewed equivalent mutant and require a current proof for each survivor.
- **Weekly:** Run the [published suite](../../scripts/checks/check-published-suite) in release mode at the approved deep perft depths, with all 100 published mates, the four-ply node test for plain minimax, and the comparisons against plain minimax on the six perft positions, three seeded walk endpoints and all 100 published mates. The plain minimax that looks past the horizon must find all 100 published mates at depth 3, and its form with cutoffs inside the depth must score every root move of the comparison corpus as its form with cutoffs past the horizon does, where that form finishes; it judges the search on the comparison corpus and the retained depths, including the weekly transposition-table checks. Run the [real-clock match](../../strength/tools/check-clock-match) at `10/1`.

Mutation and coverage judge each crate using only its unit and integration tests.

`scripts/check` has to stay fast enough to run on every commit and at the end of every agent turn. Slow evidence (deep perft, matches, SPRT) runs separately. When a change relies on a run for evidence, record the result and revision in its claims table.
