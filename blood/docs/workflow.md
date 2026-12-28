# Workflow

How one piece of the port goes from a ticket to recorded evidence.

## Who does what

| Role | Does | Does not |
|---|---|---|
| Coordinator | Owns `fisher-38nd`, assigns tickets, runs `scripts/check` and the whole-engine gates, arranges review, commits and pushes | |
| Implementer | Owns the paths its ticket names and reports evidence to the coordinator | Edit another ticket's paths, stage, commit or push |
| Reviewer | Reads the work without having written it, and plants faults where a check looks weak | |
| Everyone | | Edit the control, `verification/expectations/` or `verification/fixtures/` |

## One ticket, in order

1. **Read.** `AGENTS.md`, the ticket (`bd show <id>`) and the epic's comments (`bd comments fisher-38nd`), which assign paths and interfaces.
2. **Declare the interface.** Write the public signatures to the package or to the ticket (`bd comments add <id> ...`) before implementing them, so dependent tickets can start.
3. **Name the observation.** Before any code, write on the ticket which of the control's tests, expected values and fixtures will judge the work, and what result would prove the claim wrong.
4. **Write the tests** against those [assets](assets.md).
5. **Show each test failing**, on a stub or a deliberately broken copy. See [showing a check fail](gates.md#showing-a-check-fail).
6. **Implement.**
7. **Run it, executed.** See [a run that executed](gates.md#a-run-that-executed). Keep the command, its summary and its wall time.
8. **Reconcile the interface.** Compare what was declared with the source (`blood map --sig <package>`) and tell the tickets that depend on it about any difference. Make private what no other package calls.
9. **Report** to the coordinator: the evidence, what failed on the way, and what was not measured.

The coordinator fills in the matching line of the [parity checklist](parity.md) from a run on the whole engine. A ticket stays open until its claims are measured and reviewed.

## Working beside an unfinished package

Packages are written at the same time, so the workspace often does not compile as a whole. Copy only the packages you need to a temporary directory and give them a workspace of their own:

```sh
work=$(mktemp -d)
cp -R blood/rules "$work/rules"
printf 'Workspace {\n    toolchain: "0.0.25",\n    members: ["rules"],\n}\n' > "$work/workspace.blood"
(cd "$work" && BLOOD_NO_VERDICT_CACHE=1 blood test)
rm -rf "$work"
```

A pass in a temporary workspace, or on a few packages, is a pilot report. It goes on the ticket. A line of the parity checklist is filled from a run on the whole workspace.

## Saying what was tested

Other sessions edit the same files while a check runs, so "the working tree" names nothing. A result names one of:

- A commit of `blood`.
- A source snapshot: the Git tree of the files as they were, and the SHA-256 of the release executable built from them.

To take a snapshot, copy the files to a directory outside the checkout and run the checks on the copy. At the same moment, name the tree without committing by writing it from a scratch index:

```sh
export GIT_INDEX_FILE=$(mktemp -u)
git read-tree HEAD && git add -A && git write-tree
unset GIT_INDEX_FILE
shasum -a 256 "$C"
```

The whole-repository tree changes with every edit, these pages included. A package's tree (`git rev-parse <tree>:blood/<package>`) changes only with that package, so it is what a later commit is compared with.

A result does not carry over. When a package changes, repeat the runs that depend on it before the checklist names the new source. A run that is not repeated stays recorded against the snapshot it was run on.

## What goes on the ticket

| Record | Detail |
|---|---|
| Times | When the work started and finished, in UTC |
| What was tested | The commit, or the snapshot's tree and executable digest |
| Commands | Each command a result rests on, as typed, with its exit status, its summary and its wall time |
| Attempts | How many times you edited and checked before the check passed |
| Retries | Each time you reran a command without an edit, and why |
| Interventions | Each message from the coordinator or the owner that changed what you did next |
| Faults | Each fault a check caught, and each one that a check missed and something later caught |
| Gaps | Each claim you could not test, and why |
| Review | Who reviewed the work and what the review changed |

[Measurement](measurement.md) defines these terms.

## Committing

- The coordinator commits.
- No path under `blood/` is a protected path. A workflow added under `.github/workflows/` is, and its commit needs a `Guard-Change: <why>` line.
- fisher is a public repository. Keep private paths, names and material from other projects out of tickets, commits and these documents. Raw logs stay on the machine that made them: the ticket and the checklist carry the command, the counts and what was tested.

## Decisions so far

| Decision | Recorded on |
|---|---|
| The experiment lives on the `blood` branch and does not merge to `main` | `fisher-38nd` |
| The control is fisher at `8deb2807e876d4f432a8ace03ba0bf291c396149`. The control and the expected values stay unchanged | `fisher-38nd` |
| Tests come first, each is shown failing on a broken copy, and results come from executed runs | `fisher-38nd` |
| One package for each engine crate, named after it, with the control's permitted dependencies. Blood 0.0.25, seven packages | `fisher-38nd`, comment of 2026-12-28 |
| Each producer declares its signatures before implementing them | `fisher-38nd`, comment of 2026-12-28 |
| The candidate does not call the control, and no expected value is invented | `fisher-38nd`, comment of 2026-12-28 |
| The candidate is built with `blood build fisher.main --release -o <path>` | `fisher-38nd.8`, comment of 2026-12-28 |
| The control's own executable tests run unchanged against the candidate under `fisher-38nd.10`. `fisher-38nd.8` keeps its own differential comparison | `fisher-38nd.8`, comment of 2026-12-28 |
| Where the UCI specification leaves a point open, the port does what the control does at the pin | `fisher-38nd.6`, comment of 2026-12-28 |
| No coverage floor is adopted for Blood without reviewed evidence. A bounded measurement is taken | `fisher-38nd.7`, comment of 2026-12-28 |
| The witness and comparison sources are separate workspaces, outside the engine's boundary check | `fisher-38nd.7`, comment of 2026-12-28 |
| The strength judges are the control's, unchanged. The adapters under `blood/strength/` only supply the two builds | `fisher-38nd.13`, comment of 2026-12-28 |
