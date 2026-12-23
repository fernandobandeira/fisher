# From idea to merge

The human is in the loop at the start (what to build, which claims matter) and at the end (reading what only a human can judge). The middle runs unattended.

## The steps

| # | Step | Who | What it leaves behind |
|---|---|---|---|
| 1 | Size the change | Human | Go to step 3 with one ticket for a small change or to step 2 for a larger one. If the change needs more than one session, record the decisions to make in a [Beads epic](agents/issue-tracker.md#decisions-across-sessions). |
| 2 | Grill | Human and agent question the plan together | Glossary edits, ADRs, and the claims with the source of each expected value. |
| 3 | Spec and slice | Agent, human approves the slices | A Beads spec and one ticket per slice, each with its claims table. |
| 4 | Commit the expected values | Human, or an agent that will not implement | Files in `verification/expectations/`, in their own commit, before any code that has to meet them. For [a case first found in review](verification/evidence.md#a-case-first-found-in-review), follow the conditions for staging after the code. |
| 5 | Write tests, then implement | Agent, unattended | Code, a green `scripts/check`, the claims table filled in. |
| 6 | Review once | A different agent, using a second provider for a commitment | Concrete failure scenarios, each with a disposition. |
| 7 | Read | Human | A merge, or a decision. |
| 8 | Retro | Agent, human reads the list | Review comments turned into checks. See [CODING_STANDARDS.md](../CODING_STANDARDS.md). |

## Slices

A slice is thin and goes end to end. "The engine answers `go` with a legal move from the starting position" is a slice: it touches the position, move generation, search and the protocol, and it can be run. "All of move generation" is a layer, not a slice.

Merge each slice into `main` after `scripts/check`, the pull-request mutation proof and coverage jobs, and the review required by its tier pass. See [guardrails](verification/guardrails/README.md). Do not build a tall stack of dependent branches and review it at the end.

### Pull requests

GitHub enforces the `main gates` ruleset on `main`. The Actions `check`, `mutation`, `coverage`, and `guard-change` jobs must pass for the pull request head. The branch may be behind `main`. The ruleset blocks force-pushes and deletion of `main` and has no bypass list. The project also requires the review for the change’s tier. The Check workflow runs on pull requests, including stacked layers, pushes to `main`, the daily schedule, and manual dispatch. The [prose pilot](verification/guardrails/prose-ci.md) limits when coverage may be skipped. [Mutation proof checks](verification/guardrails/mutation.md) run on every ready PR and push to `main`. Full mutation samples `main` daily or on manual dispatch. The [Guard-Change workflow](../.github/workflows/guard-change.yml) runs on pull requests into `main` and pushes to `main`. The separate [Published suite workflow](../.github/workflows/published-suite.yml) runs weekly and on manual dispatch. It does not gate pull requests.

- **Review the draft.** Open it with `gh pr create --draft`. Keep the PR in draft through independent review and push each round of fixes there. Use `check`, `coverage`, and a [local mutation run on the diff](verification/guardrails/mutation.md#local-run-on-changed-lines).

  After opening, get the head with `gh pr view <number> --json headRefOid --jq .headRefOid`. Find the newest Check run for your PR on that head with `gh run list --workflow Check --commit <head>`. Watch it with `gh run watch <run-id>` or inspect it with `gh run view <run-id> --json status,conclusion,jobs`. Verify `mutation deferred (draft)` with zero numbered mutation parts. A skipped job named just `mutation-part` is expected. If the current draft run starts a numbered part or finishes without the deferral job, stop, record it on the ticket, and tell the owner.

  It is normal for the run to take a few minutes to appear. If it is still missing after 15 minutes, check [GitHub Status](https://www.githubstatus.com/), record the delay on the ticket, and keep the PR in draft while waiting. If a newer draft run superseded the first, inspect the newer run. While it has no jobs yet, `gh pr checks` can still show `check fail` from the older cancelled run. Use the newer run to judge the change.

  `scripts/maintenance/await-merge <number> --check` refuses a draft even when `gh pr checks --required` exits zero. GitHub CLI can omit the absent `mutation` check. The helper's refusal confirms the draft state. Inspect the hosted run to verify deferral.

- **Mark ready after review.** Run `gh pr ready <number>` once reviewers have no blocking findings and the newest draft Check run for this PR on the reviewed head has `mutation deferred (draft)` and green `check` and `coverage`. An older green run on the same head does not count. After a title or description edit in draft, wait for [the run that edit starts](#editing-a-draft-before-marking-it-ready) before `gh pr ready`. Do not edit and mark the PR ready back to back. Leave any other planned edit until the ready run has finished. Each one starts another ready run.

  Wait for the ready run's mutation proof check before adding `landing-ready`. If a draft run ran on the head beside the ready run, [read the jobs of both runs](#a-draft-run-beside-the-ready-run) first. If a run fails because of an Actions incident, use `gh run rerun <run-id>` on the newest ready Check on the same reviewed head. For a failure that needs a code change, reviewers confirm the fix diff before `landing-ready`, as in any other review round. A single fix push can stay ready. For work that needs more than one push, follow [the steps for returning to draft](#returning-to-draft-during-a-ready-run).
- **Squash-merge.** Squash is the only merge method. Each pull request becomes one commit on `main`. The repository's squash setting joins the commit messages, preserving their `Guard-Change:` lines. Leave the message as GitHub proposes it.
- **Check runs by PR state.** A newer event supersedes Check runs in the same draft or ready state. Separate concurrency groups keep a draft event or rerun from cancelling the ready run or blocking its group, so a draft run can keep running on the same head after the ready run starts. [Let both runs finish](#a-draft-run-beside-the-ready-run). Rerun only the newest Check for the current head and state.
- **Stack a slice that builds on one not merged yet.** Use GitHub's stacked pull requests through the `gh stack` extension (`gh extension install github/gh-stack`), not a base branch set by hand. `gh stack init` adopts existing branches, `gh stack link` joins pull requests that are already open, and `gh stack sync` rebases the layers above one that changed.
- **Mark layers ready one at a time.** Use `gh pr ready <number>` on the bottom layer once it meets the review conditions. Wait for that layer's ready run to finish before marking the next layer ready. Each layer that lands needs its own ready proof check on its reviewed head.
- **Title each layer by its place and its ticket.** A layer's title starts with its position from the bottom of the stack, its size and its ticket ID, as in `[1/4] (fisher-5sg.1) Add a transcript record for any number of info lines`. When a layer is added or removed, renumber the others with `gh pr edit <number> --title`. A title edit reruns CI on that head and blocks merging until the required checks pass.
- **Submit drafts without prompts.** Use `gh stack submit --auto` to create new layers as drafts. Omit `--open` and mark layers ready individually using the order above.
- **Merge from the bottom.** The coordinator lands a contiguous reviewed prefix using the [stack landing procedure](#landing-a-reviewed-stack-prefix).

#### Returning to draft during a ready run

While the PR is still ready, run `scripts/maintenance/await-merge <number> --cancel-ready-command`. If the helper has yet to see the `mutation` job, keep the PR ready and retry once it appears. Once it prints a command, run `gh pr ready <number> --undo`, then run the printed `gh run cancel <run-id> --force` before pushing the rework. Force cancellation also stops queued jobs guarded by `always()`. If the ready run has already finished, return to draft without a cancellation.

If you already converted to draft, find the latest conversion time in the PR's conversation timeline or with `gh api --paginate 'repos/{owner}/{repo}/issues/<number>/timeline?per_page=100' --jq '.[] | select(.event == "convert_to_draft") | .created_at'`. List earlier Check runs with `gh run list --workflow Check --branch <branch> --json databaseId,createdAt,headSha,url`. If you pushed since conversion, use the PR's commits in the conversation timeline to find the head at conversion, then filter the list with `--commit <head>`. The run ID is `databaseId` and also appears at the end of its URL.

For candidates created strictly before the conversion, read `gh api 'repos/{owner}/{repo}/actions/runs/<run-id>'`. This excludes a draft run created in the same second as the conversion. Require exactly one entry in `pull_requests`, with the PR's number and the base it targeted at conversion. Also match the head SHA, branch and repository. Inspect the newest matching run by creation time, then by run ID, with `gh run view <run-id> --attempt <run_attempt> --json status,jobs`, using `run_attempt` from the API response. Run `gh run cancel <run-id> --force` only if the run is still active and has the `mutation` job in that attempt. Leave it alone if the association is missing or ambiguous. If that job has yet to appear, inspect the attempt again once it appears. Cancel if the associated run is still active. Otherwise leave it alone.

#### Editing a draft before marking it ready

The Check workflow starts a run when a PR is opened or reopened, on a push, on an edit to the title, description or base, and on a change between draft and ready. A run can be listed late, and the runs API does not name the event that started it. On #327 and #359 the description was edited one or two seconds before `gh pr ready`. A draft run and the ready run were then created within a second of each other and ran [side by side](#a-draft-run-beside-the-ready-run).

Make one edit at a time. Change the title and the description in separate edits.

1. **List this PR's runs on the head and record their IDs.**

   ```sh
   gh api --paginate \
     'repos/{owner}/{repo}/actions/workflows/check.yml/runs?event=pull_request&head_sha=<head>&per_page=100' \
     --jq '.workflow_runs[] | {id, created_at, status, conclusion, pulls: [.pull_requests[].number]}'
   ```

   `--paginate` reads every page. `gh run list` stops at 20 runs unless `--limit` is raised, and does not show the PR. A run belongs to this PR when `pulls` holds its number and no other. A run that names only another PR belongs to that PR, even on the same commit. A run whose `pulls` is empty, or names this PR beside another, cannot be attributed.

2. **Check that no run is still due.** List [the events on the head](#the-events-on-a-head), which include what other people did. The newest of this PR's runs must have been created no earlier than the latest event. If it is older, a run may still be on its way. Do not edit yet. Follow the missing-run steps under **Review the draft**.

3. **Make the edit and find its run.** List the events and the runs again. Wait for a run that was not recorded and was created no earlier than the latest event now listed, whoever made it. Read it with `gh api 'repos/{owner}/{repo}/actions/runs/<run-id>'` and `gh run view <run-id> --json jobs`. It must have the PR's current head as `head_sha`, exactly one entry in `pull_requests`, with the PR's number, and the job `mutation deferred (draft)`. If it has no jobs yet, read it again later.

   If the edit left the text as it was and the events gained no entry, no run is due. If the text changed and the events do not show the edit, there is no time to compare a run with. The case is unresolved.

Repeat from step 1 for the next edit. Before `gh pr ready`, run steps 1 and 2 once more. Wait for the newest run they list. It must have the head, the PR and the job that step 3 names, and pass `check` and `coverage`.

Compare times, not counts. Events and runs do not pair off. On one head of #273 two runs followed a push, and a title edit came later. Until a third run was created three seconds after that edit, two runs stood beside two events. On another head of #273 one run followed a title edit and a description edit recorded in the same second. The steps do not show which event started which run, and they do not promise that no draft run turns up beside the ready run.

If the newest run is still older than the latest event after the missing-run steps, a run cannot be attributed, a new run does not meet step 3, or a case is unresolved, keep the PR in draft, record both lists on the ticket and ask the coordinator to settle which runs count.

##### The events on a head

No single read has them all. Each read shows who acted.

```sh
# Title edits, base changes, reopens, and changes between draft and ready.
gh api --paginate 'repos/{owner}/{repo}/issues/<number>/timeline?per_page=100' --jq '.[]
  | select(.event | IN("renamed", "base_ref_changed", "base_ref_force_pushed", "reopened", "ready_for_review", "convert_to_draft"))
  | {event, created_at, actor: .actor.login}'

# Description edits. GitHub lists them newest first and stores the original
# description as the oldest entry. The filter drops that entry.
gh api graphql --paginate -F owner='{owner}' -F repo='{repo}' -F number=<number> -f query='
  query($owner: String!, $repo: String!, $number: Int!, $endCursor: String) {
    repository(owner: $owner, name: $repo) {
      pullRequest(number: $number) {
        userContentEdits(first: 100, after: $endCursor) {
          pageInfo { hasNextPage endCursor }
          nodes { editedAt editor { login } }
        }
      }
    }
  }' --jq '.data.repository.pullRequest.userContentEdits
  | (if .pageInfo.hasNextPage then .nodes else .nodes[:-1] end)[]
  | {event: "description edit", created_at: .editedAt, actor: .editor.login}'

# The pushes that set this head.
gh api 'repos/{owner}/{repo}/activity?ref=<branch>&per_page=100' \
  --jq '.[] | select(.after == "<head>") | {event: .activity_type, created_at: .timestamp, actor: .actor.login}'
```

The third read gives the time this head was pushed. Leave out events and runs from before the newest push that set this head. The timeline lists a title edit as `renamed` and a force-push of the base branch, as in a stack sync, as `base_ref_force_pushed`.

#### A draft run beside the ready run

A draft Check run can be live on the head beside the ready run. Let both runs finish. Do not cancel the draft run, whichever run was created first.

Three pull requests show what can follow. They are observations, not a rule about how GitHub chooses between runs.

- **#251.** The draft run was created 216 seconds before the ready run, and both finished green. The ready run used 16 mutation parts under the older workflow, so the job table below covers a different set of jobs. After the ready run passed, the merge state was `CLEAN` and the helper passed, after one attempt that stopped on a GitHub 502.
- **#327.** Both runs were created in the same second, and the draft run had the higher run ID. The draft run was cancelled by hand. After the ready run passed, the merge state read `BLOCKED` on the one read taken, `scripts/maintenance/await-merge 327 --check` refused with `The newest Check suite is a draft suite`, and `gh pr checks 327 --required` listed `check` and `coverage` from the cancelled run. A description edit then started a fresh ready run. After it passed, the state was `CLEAN` and the PR merged.
- **#359.** The ready run was created one second after the draft run. The draft run was cancelled by hand. `gh pr checks 359 --required` listed the cancelled draft `coverage` job, which had started after the ready run's `coverage` job. After the ready run passed, the merge state was `CLEAN`, the helper passed, and the PR merged with no edit. The listing still showed the cancelled job.

Three reads answer different questions, and none of them shows every job.

- **The listing.** `gh pr checks <number> --required` shows one job for each check name. gh 2.101.0 picks the job that started last, so a job of one run can stand in for a failed or cancelled job of the other. The listing does not decide whether the PR can merge. On #359 it also exited zero while the ready run's `coverage` was still running.
- **The helper.** `scripts/maintenance/await-merge <number> --check` reads one Check run on the head: the one created last, and among runs created in the same second the one with the highest run ID. That is how the helper picks a run, not an order GitHub gives its suites. When that run has the deferral job, the helper prints the draft-suite message and stops without reading the other run.
- **The merge state.** `gh pr view <number> --json headRefOid,isDraft,mergeable,mergeStateStatus` gives GitHub's own answer for the head. GitHub's required checks decide at merge time.

Once both runs have ended, work through these steps on the reviewed head, before adding `landing-ready` and again before merging. Do not edit while the ready run is in progress. An edit on a ready PR starts a ready run that supersedes it.

1. **Read the jobs of both runs.** Read the ready run and the newest draft run. A run that a newer event superseded in the same state does not count.

   ```sh
   gh run view <run-id> --json headSha,jobs \
     --jq '{headSha, jobs: [.jobs[] | {id: .databaseId, name, conclusion, failed_steps: [.steps[] | select(.conclusion == "failure") | .name]}]}'
   ```

   Both runs must belong to this PR alone on the reviewed head, as `pulls` shows in [the list of runs](#editing-a-draft-before-marking-it-ready). Every job must match its row, and no job may be missing, repeated or unlisted.

   | Job | Ready run | Newest draft run |
   |---|---|---|
   | `mutation` | `success` | absent |
   | `mutation deferred (draft)` | absent | `success` |
   | `check`, `coverage` | `success` | `success`, or `cancelled` with an empty `failed_steps` list and an annotation naming who cancelled the run |
   | `classify` | `success`, or `skipped` after a base change | the same |
   | `mutation-part`, `mutation-main-ref`, `mutation (full workspace)` | `skipped` | `skipped` |

   - **`skipped` after a base change.** The workflow skips `classify` only for an edit that changes the PR's base, and `coverage` then runs in full. Accept the skip only when the timeline read under [the events on a head](#the-events-on-a-head) lists `base_ref_changed` as the latest event no later than the run's creation, and the run's one `pull_requests` entry has the PR's current base as `base.ref`.
   - **Cancelled draft jobs.** If `failed_steps` lists any step, stop both landing and recovery, even if an annotation names who cancelled the run. An empty list alone cannot explain the cancellation. Read all the annotations of each cancelled draft job by its `id`.

     ```sh
     gh api --paginate 'repos/{owner}/{repo}/check-runs/<job-id>/annotations?per_page=100' --jq '.[].message'
     ```

     The job matches only when an annotation says who cancelled the run, as `The run was canceled forcefully by @<login>.` did on #327 and #359, and no other annotation gives another cause. A time limit, a failure, `The operation was canceled.` with no named cause beside it, annotations that disagree, or no annotation at all does not match. On #257 a draft `coverage` job read `cancelled` with no failed step, and only its annotations showed that it had passed its time limit.

   A job that does not match stops both landing and the edit in step 3. A run's overall `cancelled` conclusion does not clear its jobs, and a passed job in the listing does not clear the job of the same name in the other run. Do not start a fresh run over it. For the ready run, inspect the failure under **Mark ready after review**. For the draft run, record the job IDs, the annotations and what you found on the ticket and ask the coordinator.

2. **Run the helper and read the merge state.** The helper passes when it prints the reviewed head and the ready run of step 1. Exactly one row applies.

   | The helper | Merge state | Then |
   |---|---|---|
   | Passes | `CLEAN` | Land as usual. Make no edit, even when the listing shows a cancelled draft job. This is #359. The helper and merge state also agreed on #251. |
   | Prints the draft-suite message | `CLEAN` or `BLOCKED` | Go to step 3. |
   | Passes | `BLOCKED` | Go to step 3. |
   | Passes or prints the draft-suite message | `UNKNOWN`, or no state read | Make no edit. Read both again. |
   | Passes or prints the draft-suite message | Any other, such as `UNSTABLE` | Make no edit. Find the reason, record the reads on the ticket and ask the coordinator. |
   | Prints anything else | Any | Do not land or edit, even if the helper suggests a description edit. Retry a failed read. If the problem persists, record the diagnostic on the ticket and ask the coordinator. |

3. **Read both again, then make one description edit if every condition holds.** Run the helper and read the merge state a second time. If the message, the state or the head differs from the first read, return to the table with the new reads. If all three repeat, check each condition. If one fails, make no edit. Find the reason, record the reads on the ticket and ask the coordinator.

   - The head is the reviewed head, the PR is not a draft and `mergeable` is `MERGEABLE`.
   - For a PR into `main`, the newest Guard-Change run on the head passed.
   - In `gh pr checks <number> --required --json name,state,link`, every check that is not `SUCCESS` links to the draft run. If the helper passes, at least one such check is `CANCELLED`. Otherwise the block has another cause.
   - No such edit has been made on this head. One is the limit.

   Record the listed run IDs and edit the description with `gh pr edit <number> --body-file <updated-description.md>`, which starts a fresh ready run on the same head. Find the run that was not recorded. It must belong to this PR alone on the same head, with a job named exactly `mutation` and no `mutation deferred (draft)`. When it ends, start again at step 1 with it as the ready run.

The edit is what was done on #327, after one recorded refusal. No read shows why the state then changed. Four cases have not been observed: a helper refusal with `CLEAN`, a `BLOCKED` state while the helper passes, a helper refusal after a draft run that finished instead of being cancelled, and a run that skipped `classify` and passed its other jobs. The third is read from the helper's code. On #186 a run created two seconds after `base_ref_changed` skipped `classify`, and its `mutation` failed under the workflow of that time.

### Coordinating final landing

Implementation, pushes for review, initial CI, and independent review proceed in parallel. Once a ready PR has settled its review and the required checks for its reviewed head have passed, its author records the reviewed head and any PRs or Beads tasks it unlocks in a PR comment and runs `gh pr edit <number> --add-label landing-ready`. If it is behind `main`, the last applicable green run on the reviewed head is enough to join the list. Remove the label if the PR returns to draft or needs changes, a re-review, or a resolution. Dependencies must be satisfied before landing.

Before adding `landing-ready` and again before merging, run `scripts/maintenance/await-merge <number> --check`. If a draft run ran on the head beside the ready run, [read the jobs of both runs](#a-draft-run-beside-the-ready-run) first, both times. The helper reads one run and never the other. The command verifies the current head and base, the newest ready Check suite's passing `mutation`, `check` and `coverage`, and the newest Guard-Change suite for a PR into `main`. The helper reports an older rerun as ignored and identifies the newest suite. If it cannot identify the current suite, it reports which workflow it could not identify and exits nonzero. If a GitHub read fails after retries, the verdict is unknown. When a draft run overlapped the ready run, [the overlap procedure](#a-draft-run-beside-the-ready-run) takes precedence over the helper's advice. Only step 3 permits an edit, once per head. If the runs did not overlap, follow the helper's diagnostic before trying to land. Compare the printed head with the reviewed head.

For `--check` and `--cancel-ready-command`, final confirmation is a short sequence of reads, each showing GitHub at the instant it was made, so changes between or after reads can go unseen. The helper restarts if a response contradicts its answer, and GitHub's required checks with `gh pr merge --match-head-commit` are the gate at merge time. The helper repeats its reads if confirmation encounters changing runs or a retryable API error, up to `--timeout` (one hour by default). If the jobs endpoint keeps failing and no draft run overlapped the ready run, a description edit with `gh pr edit <number> --body-file <updated-description.md>` starts a fresh Check run on the same head. A rerun keeps the existing run ID.

The owner designates one coordinator thread for all Fisher work until an explicit handoff. Record the thread in the Beads task for the landing batch and tell the participating threads. GitHub labels hold the shared state, including for threads in different checkouts. Create `landing-ready` and `landing-active` with `gh label create` once when starting the pilot.

1. **Read the list.** Use `gh pr list --state all --label landing-active` and `gh pr list --state open --label landing-ready`. Check open auto-merge requests with `gh pr list --state open --json number,autoMergeRequest` before the first claim, including any left from earlier work. Raise `--limit` if a list reaches the default 30. Include closed and merged PRs when looking for active claims so recovery can finish cleanup. Disable auto-merge outside the active claim. Only the coordinator sets auto-merge, runs a branch update for landing, or merges into `main`.
2. **Pick and claim one.** Finish or release an existing claim first. Among eligible PRs, pick one that unblocks waiting work before an independent PR. Within the same priority, use the oldest readiness comment for a still-reviewed head. Add `landing-active` and note the coordinator thread, reviewed head, and reason for the choice in the PR. Keep `landing-ready` on the claimed PR so a clean release returns it to the list. A label is a shared record. The owner's designation gives one thread authority to claim it.
3. **Land the claim.** Check the reviewed head, dependencies, and the Check run for the current tip of `main`. Follow [the procedure below](#when-main-is-red) to verify that run or recover a failure. Use the stack procedure below for native stacks, including the bottom PR. If an ordinary PR conflicts with `main`, send it back to parallel implementation and review. If it depends on a change that landed since its last green run, update the branch and wait for the required checks on the new head. Otherwise keep the branch as it is unless the workflow rule below applies. Send substantive updates and new findings back for implementation and review. Pin the green head when squash-merging with `gh pr merge <n> --squash --match-head-commit <sha>`. After each landing, wait for the Check run on the new tip of `main` to appear and finish green before starting another landing.

   Before landing a pull request that changes a path under `.github/workflows/`, check that `main` has not changed that path since the branch's merge base. `scripts/maintenance/await-merge --check` does not check this and passed on the head GitHub refused in #254.

   1. Run `git fetch origin`, then check each changed workflow path.

      ```sh
      git log --oneline $(git merge-base origin/main <head>)..origin/main -- <path>
      ```

      No output means the branch is up to date on that path. Otherwise the output lists the commits to bring in.

   2. If the command lists commits, merge `origin/main` into the branch locally and push with `git` (over SSH on #254). Wait for the ready run to pass on the new head before landing. Use the local update here because `gh pr update-branch`, which `scripts/maintenance/await-merge` also calls, uses the same token and is untested for this case.

   GitHub can refuse the squash with `refusing to allow an OAuth App to create or update workflow <path> without workflow scope`. Follow steps 1 and 2 above before retrying the squash. The token lacks `workflow` scope. In the merges observed, GitHub asked for that scope only when the squash would write workflow content that differed from both the branch's and `main`'s. Adding the scope to the token is the alternative and is the owner's choice.

4. **Release.** On merge, clear the landing labels and close the ticket through the [Beads closure procedure](agents/issue-tracker.md#specs-and-tickets). For an ordinary PR that stalls, fails, or is handed back, stop any running branch updater and disable auto-merge with `gh pr merge <number> --disable-auto` before removing `landing-active`. Record where it stopped and remove `landing-ready` if work is needed before another attempt. Check GitHub's current head and state before making these changes, since the PR might already have merged. For a stack, resolve its merge request before releasing the claim.
5. **Recover a stopped coordinator.** The owner confirms the previous thread has stopped updating and merging before designating its successor. The successor inspects any active label and its claim comments, recorded stack merge intent and result, open auto-merge requests, current head, and required checks before resuming or releasing the claim. Resolve multiple active labels or uncertain ownership with the owner before any final update or merge. A timeout or an old label alone does not transfer authority.

`scripts/maintenance/await-merge <number>` waits for squash auto-merge and stops on a conflict, a failed required check from the current suite, a closed PR, or a draft. If a ruleset requires an up-to-date branch and GitHub reports `BEHIND`, the script updates the branch. It waits up to one hour by default. `--timeout` and `--interval` take seconds.

Record approval-to-merge time, branch updates after approval, and time to all required checks green during the pilot. Start the CI clock at readiness or the last push or branch update while ready, whichever is later. Use [the mutation timing script](verification/guardrails/mutation.md#push-to-green-measure) to record push-to-green. Measure scheduled and manual full runs separately. Track implementation time separately.

#### When `main` is red

Fisher is owned by a personal GitHub account, so a merge queue is unavailable. The Check run triggered by the push to `main` always runs `check`, `coverage`, and the mutation proof check against the combined tree as it lands. It saves the check and coverage caches that pull requests read. See [GitHub's merge queue availability](https://docs.github.com/en/repositories/configuring-branches-and-merges-in-your-repository/configuring-pull-request-merges/managing-a-merge-queue#who-can-use-this-feature).

Look up the current tip on GitHub and list the Check run triggered by its push.

```sh
main_head=$(gh api 'repos/{owner}/{repo}/git/ref/heads/main' --jq .object.sha) &&
  gh run list --workflow Check --branch main --event push --commit "$main_head" --limit 1 \
    --json headSha,status,conclusion,url
```

Proceed with landing when that run reports `completed` and `success` for the tip. A run on an older commit does not count. A missing, queued, or running Check leaves the previous landing unconfirmed. Take no landing action while it waits. If the tip run is still missing after 15 minutes, record the delay in the landing task and tell the owner. If it is still queued or running 60 minutes after the push, report the delay to the owner with the run's link. Keep landings on hold until the tip's Check passes. If the tip run ends `cancelled` or `timed_out`, retry it with `gh run rerun <run-id>` and keep holding landings.

Any agent working on a PR that finds a completed failure on the current tip fixes `main` first in a PR that holds only the fix. Resume work on the original PR once the Check run on `main` is green again.

- Before opening a fix PR, run `gh pr list --state open --label main-fix`. If one is open, help with it or wait. Otherwise open a PR labelled `main-fix` and name the failed run in its description. Create the label once with `gh label create main-fix --description "Fixes a red Check run on main"` if it is missing.
- The fixing agent chooses a revert or a forward fix. When the cause is unclear, default to a revert.
- The fix PR needs a ticket, the review required for its tier, and passing required checks. Only `main-fix` PRs land while `main` is red. The coordinator lands the fix first and holds other landings until the Check run on `main` is green again.

#### Full mutation on `main`

Use [the scheduled and manual run procedure](verification/guardrails/mutation.md#check-the-full-run-or-start-a-fresh-one) to inspect full mutation or start a fresh run. Missing or incomplete results leave the outcome unknown. Continue ordinary work under the required checks and retry manually as needed. Fix a confirmed mutation finding before unrelated work and run full mutation again on the repaired `main`.

#### Landing a reviewed stack prefix

Queue the bottom open PR targeting `main` and put `landing-active` there. The whole prefix occupies one slot. Record the stack number and the exact ordered PR numbers and reviewed heads in the claim comment, ending at the top PR to land. Leave layers still in review out of the prefix. Participating threads coordinate changes to the claimed heads, bases, and stack membership with the coordinator until release.

1. Sync the stack for landing so the prefix is linear on current `main` for the asynchronous merge. Wait for the required checks on each final head. If sync changes a head, verify that the reviewed change was preserved and record the final head. Send substantive changes back for review. Check each layer with `scripts/maintenance/await-merge <number> --check`. If its draft and ready runs overlapped, [read both runs](#a-draft-run-beside-the-ready-run) first. Require the mutation proof check and full coverage on each layer's reviewed head under the current stack configuration. If the bottom PR only has a prose exemption from before it joined the stack, refresh CI with a new head under the stack configuration. See [GitHub's stack merge requirements](https://docs.github.com/en/pull-requests/how-tos/merge-and-close-pull-requests/merging-stacked-pull-requests#merge-requirements).
2. Immediately before submission, read the live stack with `gh api "repos/fernandobandeira/fisher/stacks/$stack_number" -H 'X-GitHub-Api-Version: 2026-03-10'`. Confirm that the stack targets the exact `main` ref and that the open prefix from the bottom through the selected top PR is contiguous and matches the recorded order, heads, and base chain. Stop on any discrepancy. Record the submission intent on the claim PR before issuing the request, including the top PR number and its final reviewed head.
3. Submit using the [asynchronous merge endpoint](https://docs.github.com/en/rest/pulls/pulls?apiVersion=2026-03-10#merge-a-pull-request-asynchronously) scoped to that PR. Set `top_pr` and `reviewed_head` from the verified claim. GitHub includes the open layers below that PR. The SHA condition pins the selected PR's head. The preflight and coordination above protect the rest of the prefix.

   ```sh
   gh api --hostname github.com --include --method PUT \
     -H 'X-GitHub-Api-Version: 2026-03-10' \
     "repos/fernandobandeira/fisher/pulls/$top_pr/merge-async" \
     -f sha="$reviewed_head" -f merge_method=squash -f merge_action=direct_merge
   ```

4. Record the response on the claim PR immediately. A `202` accepts the request. A `409` returns an existing pending request, whose options may differ. For either response, record the top PR number and `details.uuid` and retain `landing-active`. On `409`, compare the returned merge options with the intent and involve the owner if they differ. A `200` can report an already merged or queued PR. Record that result and verify the entire prefix. For a recorded UUID, read the result with `gh api "repos/fernandobandeira/fisher/pulls/$top_pr/merge-async/$uuid" -H 'X-GitHub-Api-Version: 2026-03-10'`.
5. Preserve the claim through `pending`, a timeout, or a handoff. For `merged`, verify that every recorded layer merged before cleanup. For `failed`, record the reason and verify the state of all claimed layers before retry or release. If GitHub reports `enqueued`, keep the slot until the claimed layers have merged or are confirmed out of the queue.
6. A successor uses the same top PR and UUID and reads the result before taking any landing action. If the submission outcome or UUID is missing, or GitHub's 24-hour result retention has expired, reconcile the recorded intent with the original command output, live PR states, and any queue entries. A missing response or a `404` alone is inconclusive. Keep the claim and involve the owner if the outcome remains uncertain.

When a later layer becomes the bottom PR, put it on the ready list once it qualifies on its current base.

## Tiers

Tier a change by how far it reaches, how easily a mistake in it would be noticed, and how hard it is to undo.

| Tier | Examples | Gate |
|---|---|---|
| **Local** | The inside of one crate, where existing evidence pins the behaviour: perft still matches, the bench signature is unchanged | Merge when the local and pull-request checks pass. The human does not read the code. |
| **Behaviour** | Search, evaluation, time management | The human reads the claims table and plays or watches a game. Not the code. |
| **Commitment** | A crate's public interface; how a position or a move is represented; what the engine says over UCI; a file format; a new dependency; `unsafe`; anything under a protected path | The human approves before merge. An ADR if it is hard to reverse. |

## Testing a claim of strength

When a ticket claims the change plays stronger, name the gain test in its claims table. When it claims the change does not play weaker, name the no-loss test. The ticket fixes the test before play.

Before merge, dispatch **Clocked SPRT** by hand from `main`. Play the changed revision against the revision on `main` it is based on. Put the result and the link to the run in the claims table. Editing the pull request description reruns CI on that head and blocks merging until the required checks pass. Save every printed row in `strength/records/sprt-records.tsv`. See [Clocked SPRT](../strength/README.md#clocked-sprt).

## Recording the bench signature

`fisher bench` runs iterative deepening to depth 5. A change to the bench depth gets its own commit with a new baseline (D63).

Run `fisher bench` for a change to search, evaluation or time management. Put `Bench: <total>` in the commit message and record the total and the revision in the Result column of the [claims table](verification/evidence.md#the-claims-table). No hook enforces this yet; a hook is a guard and would be proposed on its own.

A change that claims to preserve behaviour must keep the signature unchanged. A change intended to alter the search reports the old and new totals and explains why they differ.

### Requiring an unchanged bench signature

Before the work starts, the ticket's author picks one row by what the change does to the nodes the search reaches and the moves the engine plays.

| The change | Bench signature | The ticket also names |
|---|---|---|
| Cannot alter either. Nothing the `fisher` binary is built from changes: documentation, and tests, expected values or staged checks that are not built into it. Or the binary changes only where neither can be affected, such as UCI identification text alone. | No requirement and no report. `scripts/check` runs the signature test on every commit. | No identical games check. The tier and the checks of what does change still apply, such as the UCI transcripts. |
| Changes search, evaluation, time management, pondering or code they run on, and intends the same nodes and the same moves: a refactor, a faster representation of the position | Must stay unchanged | The [identical games check](#testing-that-a-change-preserves-behaviour) |
| Intends a difference in the nodes or the moves. A new move order, or a new rule for reusing transposition table scores that is meant to save nodes, belongs here even when it should keep the score at every finished depth: it changes the node counts, so its games under a node limit differ by design (D80). A refactor of the same code that intends the same nodes and moves is in the second row. | Report the old and new totals and explain them, also when they are equal | Evidence from outside the implementer for each intended difference: the [ordering sample](../strength/README.md#measuring-move-order-d64) for a change that should only save nodes (D64), a [gain or no-loss test](#testing-a-claim-of-strength) when the claim is strength. No identical games check, except as below. |

What the change does decides the row, not a label, a tier, a title, or a file's name or folder. The binary embeds the bench positions from a file under `verification/`, and a test hook, a dependency or a build setting can end up in it. A change to the binary takes the first row only for a stated reason a reviewer can check, such as a diff confined to the identification strings. When it is unclear whether a change can alter the nodes or the moves, use the second row. Before landing, compare the actual diff with the row and add any evidence it then lacks. A change to the bench depth still follows D63.

The bench searches six positions to a fixed depth, and the identical games are played under a node limit with default options. Neither uses a clock, pondering, Syzygy tables or a non-default option. In any row, a change to one of those paths also names evidence that exercises it: for time management, the `deepening` tests on a controlled clock and the real-clock match; for pondering, the ponder match and the pondering model; the Syzygy comparisons; or UCI transcripts that set the option. The [guardrails](verification/guardrails/README.md) and the [evidence rules](verification/evidence.md#what-is-worth-its-cost-here) say where each runs. A refactor of such a path stays in the second row.

Split a change that both preserves and alters play. The part that preserves it lands first under the second row, and the intended difference follows under the third. A change that cannot be split takes the third row, and its claims table names a separate observation for what it claims to leave alone.

A ticket in the third row also requires an unchanged signature only when three things hold: the bench total should not move, the identical games exercise code the change touches, and the ticket states why the intended difference cannot arise in them. A change to which remembered scores a search that probes Syzygy tables may use is an example: the games run the same transposition table code and load no tables. The identical games check then applies in full.

The two observations are different, and neither stands in for the other: the signature totals the nodes of six positions, and the identical games check compares the moves of 200 games. Both are samples. A pass does not show that an intended difference left everything else alone. Once a ticket names the identical games check, run all 100 opening pairs and record the verdict, pass or fail. Never mask a changed game: landing stops until its cause and disposition are recorded on the ticket. After the work starts, dropping a named check changes which claims matter, and that is the owner's decision.

These rows are the default for a new ticket. They change no ticket already written, which keeps every check it names.

## Testing that a change preserves behaviour

When a ticket requires the bench signature to stay the same, also name the
[identical games check](../strength/README.md#identical-games-under-a-node-limit-d80)
in its claims table (D80). Before merge, dispatch it by hand from `main` for the
changed revision and the revision it is based on. Selecting `main` runs the
reviewed judge independently of the branch under test. Ten jobs play the
opening ranges in parallel, then one job validates all 200 games and compares
every pair. Put the verdict and workflow run link in the claims table. GitHub
does not require this check on every pull request, and neither does the
process: only a ticket that
[requires an unchanged signature](#requiring-an-unchanged-bench-signature)
carries it.

## What the human reads, in order

1. **Intent and expected outcomes.** The claims, and where each expected value comes from. Only the owner can say what was meant.
2. **Commitments.** Whatever is hard to undo.
3. **Disputed claims and their experiments.** Whether the experiment tested the claim, not only whether it passed.
4. **Public interfaces and visible behaviour.** The exports of a crate, and a game played against the engine.

The human stops reading: implementation lines of a local change, formatter output, mechanical renames, generated code, and repeated review commentary.

## Reviewing new and split modules

For each new module or split, ask three questions.

- What responsibility does the module own?
- What information does its interface hide from callers?
- What change can stay inside the module?

Reconsider a split that exposes most of the former internals or depends heavily on private details of the parent. Keep a long file together when it still does one cohesive job.

The [search crate's evaluation module](../crates/search/src/evaluation.rs) takes a position and returns its evaluation from the side to move's view. Callers can use that result without knowing the piece-square tables, how squares map to those tables, or how the game phase mixes the opening and endgame totals. Tuning the tables can stay in the evaluation module and its private `pesto` module.

## When review stops

One independent pass. It names concrete failure scenarios, not preferences.

Every serious finding gets exactly one of:

- an experiment that settles it,
- a design guarantee that makes it impossible (a type, a constructor, a crate boundary),
- the human's written acceptance of the risk.

Then only the fixes are checked again. Review is over when every serious finding has one of those and `scripts/check` is green.

Style and naming comments do not get a second round. Each one either climbs the ladder in [CODING_STANDARDS.md](../CODING_STANDARDS.md) or is dropped.
