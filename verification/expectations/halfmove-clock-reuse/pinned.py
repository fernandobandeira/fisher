"""The Syzygy tables witness 4 reads, pinned by sources.sha256.

Written for fisher-3awv.1 on 2026-12-19 by an author who implements nothing in
fisher-3awv. Nothing here came from fisher.

`listed()` checks each listed table in verification/fixtures/syzygy against its
digest in sources.sha256, copies the ones asked for into a new directory that
holds nothing else, checks the copies again, and yields that directory. Any
missing, unlisted or changed table ends the run: nothing is derived from a
table that is not pinned.

KRvKR.rtbw and KRvK.rtbw are required. Without KRvKR.rtbw the largest table
has three pieces, nothing is probed below witness 4's root, and derive.py
gives other values (derive.py controls). Without KRvK.rtbw, five of the
nineteen probes rules.py asks after the seed root's legal moves fail, because
python-chess resolves a capture inside a KRvKR probe through KRvK (rules.py's
controls). KRvKR.rtbz is listed and pinned as the DTZ table of the material,
which fisher and Stockfish are given with the whole directory; every probe
here gives the same answer without it: each DTZ asked is 0 (a draw) or 1 (a
win whose zeroing move is a capture), which python-chess answers from the
WDL tables.
"""

import contextlib
import hashlib
import shutil
import tempfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
FIXTURES = Path("verification/fixtures/syzygy")
TABLES = ("KRvKR.rtbw", "KRvKR.rtbz", "KRvK.rtbw")
REQUIRED = ("KRvKR.rtbw", "KRvK.rtbw")


def digests():
    pinned = {}
    for line in (HERE / "sources.sha256").read_text().splitlines():
        digest, path = line.split(None, 1)
        pinned[path.strip()] = digest
    return pinned


def sha256(path):
    return hashlib.sha256(Path(path).read_bytes()).hexdigest()


@contextlib.contextmanager
def listed(names=TABLES):
    pinned = digests()
    with tempfile.TemporaryDirectory() as directory:
        for name in names:
            if name not in TABLES:
                raise SystemExit(f"{name} is not a listed table")
            key = str(FIXTURES / name)
            if key not in pinned:
                raise SystemExit(f"{key} has no digest in sources.sha256")
            source = ROOT / key
            if sha256(source) != pinned[key]:
                raise SystemExit(f"{key} does not match its digest in sources.sha256")
            copy = Path(directory) / name
            shutil.copyfile(source, copy)
            if sha256(copy) != pinned[key]:
                raise SystemExit(f"the copy of {key} does not match its digest")
        held = sorted(p.name for p in Path(directory).iterdir())
        if held != sorted(names):
            raise SystemExit(f"the table directory holds {held}, expected {sorted(names)}")
        yield directory
