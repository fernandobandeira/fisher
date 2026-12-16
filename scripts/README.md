# Scripts

- [`scripts/check`](check) is the local gate run by Git, Claude Code and the Check workflow.
- [`checks/`](checks/) holds the local gate's component checks and their tests.
- [`ci/`](ci/) holds workflow helpers for toolchain setup and mutation jobs.
- [`maintenance/`](maintenance/) holds commands for ticket closure, landing checks and fetching Syzygy tables.

[`check-guard-change`](check-guard-change) and
[`classify-prose-pr`](classify-prose-pr) keep stable paths so workflows can
load the trusted base revision's copy. See the
[strength guide](../strength/README.md) for match and measurement tools.
