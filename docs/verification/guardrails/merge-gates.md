# Merge gates

This page explains what GitHub blocks on `main`.

GitHub blocks pull requests without passing required checks for their head, force-pushes to `main`, and deletion of `main`. A branch may be behind `main` when it merges. Nobody is on a bypass list. See the [merge process](../../process.md#pull-requests).

- **CI.** The owner can inspect check results from a fresh checkout.
- **Pre-commit hook.** A failed local check catches a broken intermediate commit before Git records it.
- **Claude Code stop hook.** The agent gets a chance to fix a failed check before handing the work back.
