# Verification files

- [Expectations](expectations/README.md) holds independent expected answers and their sources by feature. UCI transcripts live in each feature's `sessions/` directory or in [general UCI sessions](expectations/uci/sessions/).
- [Fixtures](fixtures/README.md) holds shared inputs for the tests.
- [Pondering model](models/pondering/README.md) holds the TLA+ model, TLC configurations and replay generator.

The [evidence rules](../docs/verification/evidence.md) explain what counts as
an expected answer. The [strength guide](../strength/README.md) covers the
games, timing and strength results recorded after runs.
