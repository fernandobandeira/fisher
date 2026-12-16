# The cursed-win pair without its DTZ file

Staged on 2026-12-03 for fisher-a2q.11 (fisher-r6y D158, D159), after the
review of pull request #239. `KRBvKR.rtbw` is the same file as
[`../cursed-win/KRBvKR.rtbw`](../cursed-win/README.md), byte for byte
(sha256 in [`SHA256SUMS`](SHA256SUMS), the published one), with no
`KRBvKR.rtbz` beside it.

A `SyzygyPath` of `verification/fixtures/syzygy:verification/fixtures/syzygy/cursed-win-wdl` loads
36 WDL and 35 DTZ tables, up to 5 pieces: a root in KRBvKR then has no DTZ
for its quiet moves, so Stockfish's `root_probe` fails and
`root_probe_wdl` ranks the root moves instead
(`src/syzygy/tbprobe.cpp` lines 1929 to 1941 at `sf_19`). The sessions of
[`verification/expectations/syzygy/options/`](../../../expectations/syzygy/options/README.md)
whose names end in `-wdl-only` use it. It is a copy, not a link, because a
link would depend on how each checkout and each reader treats one.
