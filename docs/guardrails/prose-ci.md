# Selective CI for prose edits

An unstacked pull request into the exact `main` branch can omit mutation and coverage work when every changed path is an edit to an existing, non-executable regular file on this list.

- `docs/guardrails/behaviour-evidence.md`
- `docs/guardrails/deferred.md`
- `docs/guardrails/research/fuzzing-and-formal-verification.md`

The exact list lives in [the classifier](../../scripts/classify-prose-pr). Additions, deletions, mode changes, renames, empty diffs, mixed changes, and any unlisted path get full checks. The xtask integration suite reads `GLOSSARY.md`, so glossary edits run both suites. Test source, expected values, manifests, and guard files, including the classifier and workflow, also get full checks. The [guard approval procedure](guard-change.md) applies to changes to the policy implementation.

The workflow first checks that the event targets the exact `main` ref in this repository and that its pull request has no [native stack metadata](https://docs.github.com/en/pull-requests/reference/stacked-pull-requests-apis-and-webhooks#webhooks). It then runs the classifier from the event's base commit with read-only repository access. It accepts only a checked-out GitHub test merge with the exact base and head parents from the event. It checks both what the PR contributes since its merge base and what the tested merge would change on `main`. Each diff must independently qualify. A missing classifier or Git object, ambiguous merge base, unexpected event data, or other classification failure selects full checks. In particular, the first PR adding the classifier runs the full suite. Native stack layers, including the bottom layer, pushes to `main`, and weekly runs always run both suites.

A retarget runs full Check CI on the new base. Title and body edits rerun Check CI on the same head and apply the same prose classification as code updates. All pull request events share one concurrency group, so the latest run cancels superseded runs. Merging waits for the latest required checks to pass.

The required job names stay `check`, `mutation`, `coverage`, and `guard-change`. The positive classification skips the four mutation shards and the expensive steps in `mutation` and `coverage`. Those required jobs still report the result. On a full run, `mutation` requires successful shards and reconciles their reports. [The Check workflow](../../.github/workflows/check.yml) still runs `scripts/check`, including the glossary checks. The independent [Guard-Change workflow](../../.github/workflows/guard-change.yml) continues to check PRs into `main` and pushes to `main`.

On its final run, [#147](https://github.com/fernandobandeira/fisher/pull/147) could have reached green 5m 41s earlier, based on the difference between the last required check and the last of `check` and `guard-change`. The glossary changes in [#151](https://github.com/fernandobandeira/fisher/pull/151) require the full suite. The pilot should measure from the last push or branch update to all required checks green, including the classifier's overhead.
