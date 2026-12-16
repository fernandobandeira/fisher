# Selective CI for prose edits

An unstacked pull request into the exact `main` branch can omit coverage work when every changed path is an edit to an existing, non-executable regular file on this list.

- `docs/verification/guardrails/behaviour-evidence.md`
- `docs/verification/guardrails/deferred.md`
- `docs/verification/guardrails/research/fuzzing-and-formal-verification.md`

The exact list lives in [the classifier](../../../scripts/classify-prose-pr). Additions, deletions, mode changes, renames, empty diffs, mixed changes, and any unlisted path get full coverage. The xtask integration suite reads `GLOSSARY.md`, so glossary edits run both suites. Test source, expected values, manifests, and guard files, including the classifier and workflow, also get full coverage. The [guard approval procedure](guard-change.md) applies to changes to the policy implementation.

The workflow first checks that the event targets the exact `main` ref in this repository and that its pull request has no [native stack metadata](https://docs.github.com/en/pull-requests/reference/stacked-pull-requests-apis-and-webhooks#webhooks). It then runs the classifier from the event's base commit with read-only repository access. It accepts only a checked-out GitHub test merge with the exact base and head parents from the event. It checks both what the PR contributes since its merge base and what the tested merge would change on `main`. Each diff must independently qualify. A missing classifier or Git object, ambiguous merge base, unexpected event data, or other classification failure selects full checks. In particular, the first PR adding the classifier runs the full suite. Native stack layers, including the bottom layer, always run full coverage. Pushes to `main` and the weekly Check also run full coverage.

A retarget selects full coverage on the new base. Title and body edits rerun Check CI on the same head and apply the same classification as code updates. Draft and ready events use separate concurrency groups per pull request. Each cancels superseded runs in its own group. Merging waits for the latest required checks to pass.

The required job names stay `check`, `mutation`, `coverage`, and `guard-change`. A positive prose classification skips the coverage steps and the coverage job reports the exemption as success. Every ready pull request and every push to `main` runs the [mutation proof check](mutation.md). Drafts report proof-check deferral under a separate job name. [The Check workflow](../../../.github/workflows/check.yml) still runs `scripts/check`, including the glossary checks. The independent [Guard-Change workflow](../../../.github/workflows/guard-change.yml) continues to check PRs into `main` and pushes to `main`.

On its final run, [#147](https://github.com/fernandobandeira/fisher/pull/147) could have reached green 5m 41s earlier, based on the difference between the last required check and the last of `check` and `guard-change`. The glossary changes in [#151](https://github.com/fernandobandeira/fisher/pull/151) require the full suite. The [push-to-green measure](mutation.md#push-to-green-measure) includes the classifier's overhead.
