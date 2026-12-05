"""The six requirements on restaging sessions with the tables, as tests.

Written by fisher-b2e.3 on 2026-12-05. The fisher-b2e.2 comments on
fisher-b2e.3 list six ways ../past-the-horizon/sessions.py wrote values it
had not established. Each case below gives restage.py a session in that
shape and checks that it refuses the session and writes nothing, or writes
the value the tables give. Run from this directory with python-chess 1.11.2:

    python3 -I test-restage.py
    python3 -I test-restage.py --broken

--broken runs the cases against broken copies of restage.py, one for each
requirement, in a scratch copy of the files it reads; each must fail a case.
It needs python-chess, which scripts/check does not install, so it is run by
hand; the README records its output.
"""

import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
INFO = "nps {nps} time {time}"


def run(session, evaluation="tables"):
    """(exit status, output, the written session or None)."""
    with tempfile.TemporaryDirectory() as directory:
        root = Path(directory) / "uci"
        out = Path(directory) / "out"
        root.mkdir()
        path = root / "case.uci"
        path.write_text(session, encoding="utf-8")
        done = subprocess.run(
            [sys.executable, "-I", str(HERE / "restage.py"), f"--evaluation={evaluation}",
             f"--write={out}", f"--sessions={root}", str(path)],
            capture_output=True, text=True)
        written = out / "case.uci"
        text = written.read_text(encoding="utf-8") if written.exists() else None
        if any(out.rglob("*")) and text is None:
            raise AssertionError("something other than the session was written")
        return done.returncode, done.stdout + done.stderr, text


FAILURES = []


def case(name, session, refused=None, written=None, absent=None):
    status, output, text = run(session)
    try:
        if refused is not None:
            assert status == 1, f"exit status {status}, not 1"
            assert "REFUSED" in output and refused in output, f"no refusal naming {refused!r}"
            assert text is None, "a refused session was written"
        else:
            assert status == 0, f"exit status {status}"
            assert "ACCEPTED" in output
            for line in written or []:
                assert text is not None and line in text.split("\n"), f"not written: {line!r}"
            for line in absent or []:
                assert text is None or line not in text.split("\n"), f"still written: {line!r}"
        print(f"ok   {name}")
    except AssertionError as error:
        FAILURES.append(name)
        print(f"FAIL {name}: {error}\n{output}")


START = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1"
PAWNS = "4k3/8/8/p7/P7/8/8/4K3 w - - 0 1"


def main():
    # 1. A record the parser does not read is never copied through: tbhits
    # between nps and time.
    case("1 tbhits record", f"""> position startpos
> go depth 1
< info depth 1 multipv 1 score cp 0 nodes 20 nps {{nps}} tbhits 0 time {{time}} pv {{pv}}
< bestmove {{legal}}
""", refused="a reply this script does not read")

    # 2. A position the engine may have rejected while searching is never
    # adopted; neither are go and stop behind unknown words.
    case("2 go infinite", f"""> position startpos
> go infinite
> isready
< readyok
> stop
< bestmove {{legal}}
""", refused="a go other than go or go depth N")
    case("2 prefixed go", f"""> unknown go infinite
> isready
< readyok
""", refused="a command this script does not follow")
    case("2 position while searching", f"""> position startpos
> go depth 2
> position fen 7k/8/5K1Q/8/8/8/8/8 b - - 0 1
< info depth 1 multipv 1 score cp 0 nodes 20 {INFO} pv {{pv}}
< info depth 2 multipv 1 score cp 0 nodes {{nodes}} {INFO} pv {{pv}}
< bestmove {{legal}}
""", refused="a command sent while a search runs")
    case("2 info string", f"""> position fen 7k/8/5K1Q/8/8/8/8/7 b - - 0 1
< info string position rejected
> go depth 1
< info depth 1 multipv 1 score cp 0 nodes 20 {INFO} pv {{pv}}
< bestmove {{legal}}
""", refused="python-chess rejects the FEN")
    case("2 info string after a position python-chess reads", f"""> position fen 7k/8/5K1Q/8/8/8/8/8 b - - 0 1 moves h8g8
< info string position rejected: illegal move
> go depth 1
< info depth 1 multipv 1 score cp 0 nodes 20 {INFO} pv {{pv}}
< bestmove {{legal}}
""", refused="an info string reply")

    # 3. A node total that depends on the order of cutoffs under the tables
    # becomes {nodes}; a depth-1 total of a quiet horizon stays; a node limit
    # is refused.
    case("3 cutoff-order nodes", f"""> position fen {PAWNS}
> go depth 2
< info depth 1 multipv 1 score cp 0 nodes 5 {INFO} pv {{pv}}
< info depth 2 multipv 1 score cp 0 nodes 19 {INFO} pv {{pv}}
< bestmove {{legal}}
""", written=[f"< info depth 1 multipv 1 score cp 42 nodes 5 {INFO} pv {{pv}}",
              f"< info depth 2 multipv 1 score cp 0 nodes {{nodes}} {INFO} pv {{pv}}"])
    case("3 go nodes", f"""> position fen {PAWNS}
> go nodes 19
< info depth 1 multipv 1 score cp 0 nodes 5 {INFO} pv {{pv}}
< bestmove {{legal}}
""", refused="a go other than go or go depth N")

    # 4. A rejected `position startpos Moves e2e4` is never played.
    case("4 Moves", f"""> position startpos Moves e2e4
> go depth 1
< info depth 1 multipv 1 score cp 0 nodes 20 {INFO} pv {{pv}}
< bestmove {{legal}}
""", refused="where the exact word moves stands")
    case("4 uppercase move", f"""> position startpos moves E2E4
> go depth 1
< info depth 1 multipv 1 score cp 0 nodes 20 {INFO} pv {{pv}}
< bestmove {{legal}}
""", refused="is not lowercase UCI")

    # 5. A literal bestmove is judged at the last depth of its go, whatever
    # the records before it hold. At this root the tables pick a5a4 alone at
    # depth 1 (964) and c7e6 alone at depth 2 (967).
    case("5 bestmove at the last depth", f"""> position fen 3r4/2n2k2/7p/r6P/P7/4K3/1B6/8 b - - 2 68
> go depth 2
< info depth 1 multipv 1 score {{score}} nodes {{nodes}} {INFO} pv {{pv}}
< info depth 2 multipv 1 score {{score}} nodes {{nodes}} {INFO} pv {{pv}}
< bestmove a5a4
""", written=["< bestmove c7e6"], absent=["< bestmove a5a4"])
    case("5 a missing depth", f"""> position startpos
> go depth 2
< info depth 1 multipv 1 score cp 0 nodes 20 {INFO} pv {{pv}}
< bestmove {{legal}}
""", refused="the go's records are depth, multipv")

    # 6. Record shapes the parser does not read, and records after bestmove.
    case("6 seldepth placeholder with a literal pv", f"""> position startpos
> go depth 1
< info depth 1 seldepth {{seldepth}} multipv 1 score {{score}} nodes 20 {INFO} pv b1a3
< bestmove {{legal}}
""", written=[f"< info depth 1 seldepth {{seldepth}} multipv 1 score {{score}} nodes 20 {INFO} pv g1f3"])
    case("6 literal seldepth", f"""> position startpos
> go depth 1
< info depth 1 seldepth 1 multipv 1 score cp 0 nodes 20 {INFO} pv {{pv}}
< bestmove {{legal}}
""", refused="a literal seldepth")
    case("6 record after bestmove", f"""> position startpos
> go depth 1
< info depth 1 multipv 1 score cp 0 nodes 20 {INFO} pv {{pv}}
< bestmove {{legal}}
< info depth 1 multipv 1 score cp 0 nodes 20 {INFO} pv {{pv}}
""", refused="a searched record outside a search")
    case("6 repeated record", f"""> position startpos
> go depth 1
<* info depth {{depth}} seldepth {{seldepth}} multipv 1 score cp 0 nodes {{nodes}} {INFO} pv {{pv}}
< bestmove {{legal}}
""", refused="a repeated record")

    # And a value that holds: material is reproduced.
    status, output, text = run(f"""> position startpos
> go depth 1
< info depth 1 multipv 1 score cp 0 nodes 20 {INFO} pv {{pv}}
< bestmove {{legal}}
""", evaluation="material")
    if status == 0 and text is None and "0 records change" in output:
        print("ok   material reproduces the starting position")
    else:
        FAILURES.append("material")
        print(f"FAIL material: {output}")

    if FAILURES:
        raise SystemExit(f"{len(FAILURES)} failed: {', '.join(FAILURES)}")
    print("all cases pass")


# Each broken copy undoes one requirement: (text of restage.py, replacement).
BROKEN = {
    "1 copies a reply it does not read": (
        '            raise Refused(number, f"a reply this script does not read: {raw!r}")', "            continue"),
    "2 reads on while a search runs": (
        '                raise Refused(number, "a command sent while a search runs")', "                search = None"),
    "3 keeps every node total": (
        "            settled = (depth == 1 or (depth == 2 and single)) and all(", "            settled = True or all("),
    "4 reads Moves as moves": ('        if rest[0] != "moves":', '        if rest[0].lower() != "moves":'),
    "5 judges bestmove at depth 1": ("    ranked = at(search.depth)\n    top", "    ranked = at(1)\n    top"),
    "6 leaves the search open after bestmove": (
        "                search.best = (number, best)\n                search = None",
        "                search.best = (number, best)"),
    "6 reads a literal seldepth": ('                    raise Refused(number, "a literal seldepth")', "                    pass"),
}


def broken():
    missed = []
    for name, (old, new) in BROKEN.items():
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory) / "expectations"
            (root / "piece-square-tables").mkdir(parents=True)
            (root / "searchmoves").mkdir()
            for file in ("restage.py", "test-restage.py", "pesto.py", "pesto.tsv"):
                shutil.copy(HERE / file, root / "piece-square-tables" / file)
            shutil.copy(HERE.parent / "searchmoves" / "reference.py", root / "searchmoves" / "reference.py")
            copy = root / "piece-square-tables" / "restage.py"
            text = copy.read_text(encoding="utf-8")
            if text.count(old) != 1:
                raise SystemExit(f"{name}: the text to break is not in restage.py once")
            copy.write_text(text.replace(old, new), encoding="utf-8")
            done = subprocess.run([sys.executable, "-I", str(root / "piece-square-tables" / "test-restage.py")],
                                  capture_output=True, text=True)
            failed = [line.split(":")[0][5:] for line in done.stdout.splitlines() if line.startswith("FAIL")]
            print(f"{name}: {'fails ' + ', '.join(failed) if done.returncode else 'PASSES'}")
            if not done.returncode:
                missed.append(name)
    if missed:
        raise SystemExit(f"{len(missed)} broken copies pass")
    print("every broken copy fails")


if __name__ == "__main__":
    if sys.argv[1:] == ["--broken"]:
        broken()
    elif sys.argv[1:]:
        raise SystemExit("usage: test-restage.py [--broken]")
    else:
        main()
