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
It needs python-chess, which scripts/check does not install, so
.github/workflows/restage.yml runs both forms on every pull request that
touches the restager, its tests, the reference, the tables or the D121
fixture. --broken first requires the unchanged suite to pass in a scratch copy,
so a suite that cannot run fails rather than passing.
"""

import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
INFO = "nps {nps} time {time}"


def run_many(sessions, evaluation="tables", plan=None):
    """(exit status, output, {name: written session}) for sessions given as
    {name: text or bytes}, run in one batch in that order. A plan is a list of
    rows (first, last, position, moves, multipv, bestmove depths) for the
    first session."""
    with tempfile.TemporaryDirectory() as directory:
        root = Path(directory) / "uci"
        out = Path(directory) / "out"
        root.mkdir()
        paths = []
        for name, session in sessions.items():
            path = root / name
            if isinstance(session, bytes):
                path.write_bytes(session)
            else:
                path.write_bytes(session.encode("utf-8"))
            paths.append(str(path))
        extra = []
        if plan is not None:
            rows = Path(directory) / "plan.tsv"
            first = next(iter(sessions))
            rows.write_text("".join("\t".join([first, *map(str, row), "a test"]) + "\n" for row in plan),
                            encoding="utf-8")
            extra = [f"--plan={rows}"]
        done = subprocess.run(
            [sys.executable, "-I", str(HERE / "restage.py"), f"--evaluation={evaluation}",
             f"--write={out}", f"--sessions={root}", *extra, *paths],
            capture_output=True, text=True)
        written = {p.name: p.read_text(encoding="utf-8") for p in out.rglob("*.uci")}
        if any(p.is_file() and p.name not in sessions for p in out.rglob("*")):
            raise AssertionError("something other than the sessions was written")
        return done.returncode, done.stdout + done.stderr, written


def run(session, evaluation="tables", plan=None):
    """(exit status, output, the written session or None)."""
    status, output, written = run_many({"case.uci": session}, evaluation, plan)
    return status, output, written.get("case.uci")


FAILURES = []


def case(name, session, refused=None, written=None, absent=None, plan=None):
    status, output, files = run_many({"case.uci": session}, plan=plan)
    text = files.get("case.uci")
    try:
        if refused is not None:
            assert status == 1, f"exit status {status}, not 1"
            assert "REFUSED" in output and refused in output, f"no refusal naming {refused!r}"
            assert not files, f"a refused session wrote {sorted(files)}"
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
""", refused="a FEN fisher rejects (each rank must have eight files)")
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

    # The review of #272 (GPT-6.2 Astra, a9a3468).
    # 1. A root with no legal move keeps its score, checked against check.
    stalemate, mate = "fen 7k/5K2/6Q1/8/8/8/8/8 b - - 0 1", "fen 7k/6Q1/5K2/8/8/8/8/8 b - - 0 1"
    case("review 1 terminal scores swapped", f"""> position startpos
> go depth 1
< info depth 1 multipv 1 score cp 0 nodes 20 {INFO} pv {{pv}}
< bestmove {{legal}}
> position {stalemate}
> go depth 1
< info depth 0 score mate 0
< bestmove 0000
> position {mate}
> go depth 1
< info depth 0 score cp 0
< bestmove 0000
""", written=[f"< info depth 1 multipv 1 score cp 36 nodes 20 {INFO} pv {{pv}}",
              "< info depth 0 score cp 0", "< info depth 0 score mate 0"])
    status, output, text = run(f"""> position {stalemate}
> go depth 1
< info depth 0 score mate 0
< bestmove 0000
> position {mate}
> go depth 1
< info depth 0 score cp 0
< bestmove 0000
""")
    lines = (text or "").split("\n")
    stalemate_first = ("< info depth 0 score cp 0" in lines and "< info depth 0 score mate 0" in lines
                       and lines.index("< info depth 0 score cp 0") < lines.index("< info depth 0 score mate 0"))
    if status == 0 and stalemate_first:
        print("ok   review 1 terminal scores written right")
    else:
        FAILURES.append("review 1 terminal scores written right")
        print(f"FAIL review 1 terminal scores written right: {output}")
    # 2. FEN counters past u64, and the other rules of fen.rs.
    big = (1 << 64) - 1
    for name, fen, refused in [
            ("review 2 fullmove u64::MAX", f"4k3/8/8/p7/P7/8/8/4K3 w - - 0 {big}", None),
            ("review 2 fullmove past u64", f"4k3/8/8/p7/P7/8/8/4K3 w - - 0 {big + 1}", "move counter"),
            ("review 2 halfmove u64::MAX", f"4k3/8/8/p7/P7/8/8/4K3 w - - {big} 1", None),
            ("review 2 halfmove past u64", f"4k3/8/8/p7/P7/8/8/4K3 w - - {big + 1} 1", "move counter"),
            ("review 2 fullmove 0", "4k3/8/8/p7/P7/8/8/4K3 w - - 0 0", "move counter"),
            ("review 2 adjacent kings", "8/8/8/8/8/8/8/3kK3 w - - 0 1", "adjacent kings"),
            ("review 2 castling without its rook", "4k3/8/8/8/8/8/8/4K3 w K - 0 1", "castling rights"),
            ("review 2 en passant without its pawn", "4k3/8/8/8/8/8/8/4K3 w - d6 0 1", "en passant")]:
        case(name, f"""> position fen {fen}
> go depth 1
< info depth 1 multipv 1 score {{score}} nodes {{nodes}} {INFO} pv {{pv}}
< bestmove {{legal}}
""", refused=refused)
    # 3. A CR byte: a lone CR in a comment, or a CRLF line ending.
    lone = f"# a comment\r> position fen 7k/8/5K1Q/8/8/8/8/8 b - - 0 1\n> position startpos\n> go depth 1\n" \
           f"< info depth 1 multipv 1 score cp 0 nodes 20 {INFO} pv {{pv}}\n< bestmove {{legal}}\n"
    case("review 3 lone CR", lone.encode(), refused="a CR byte")
    case("review 3 CRLF", lone.replace("\r", "\n").replace("\n", "\r\n").encode(), refused="a CR byte")
    # 4. Option values past fisher's limits.
    for name, option, refused in [
            ("review 4 MultiPV 255", "MultiPV value 255", None),
            ("review 4 MultiPV 256", "MultiPV value 256", "setoption"),
            ("review 4 Hash 33554432", "Hash value 33554432", None),
            ("review 4 Hash 33554433", "Hash value 33554433", "setoption"),
            ("review 4 Ponder TRUE", "Ponder value TRUE", "setoption"),
            ("review 4 SyzygyProbeDepth", "SyzygyProbeDepth value 1", "setoption")]:
        width = 20 if "MultiPV" in option and refused is None else 1
        records = "\n".join(f"< info depth 1 multipv {k} score {{score}} nodes {{nodes}} {INFO} pv {{pv}}"
                             for k in range(1, width + 1))
        case(name, f"""> setoption name {option}
> position startpos
> go depth 1
{records}
< bestmove {{legal}}
""", refused=refused)
    # 5. Replies tied to the command that asks, and nothing after input closes.
    for name, after, refused in [
            ("review 5 readyok after bestmove", "< readyok\n", "answers no command"),
            ("review 5 option after bestmove", "< option name stale tbhits 12\n", "answers no command"),
            ("review 5 go after quit", "> quit\n> go depth 1\n", "after quit or end of input"),
            ("review 5 go after end of input", "! eof\n> go depth 1\n", "after quit or end of input"),
            ("review 5 isready answered", "> isready\n< readyok\n! eof\n! exit\n", None)]:
        case(name, f"""> position startpos
> go depth 1
< info depth 1 multipv 1 score cp 0 nodes 20 {INFO} pv {{pv}}
< bestmove {{legal}}
""" + after, refused=refused)
    # Astra's second review of #272: a move fisher reads by its UCI text, and
    # fisher's whole handshake.
    rook = "fen 4k3/8/8/8/8/8/8/4K2R w K - 0 1"
    for name, move, refused in [("review2 e1h1 refused", "e1h1", "not one of fisher's legal moves"),
                                ("review2 e1g1 castles", "e1g1", None)]:
        case(name, f"""> position {rook} moves {move}
> go depth 1
< info depth 1 multipv 1 score {{score}} nodes {{nodes}} {INFO} pv {{pv}}
< bestmove {{legal}}
""", refused=refused)
    handshake = open(HERE.parent / "multipv/sessions/handshake.uci", encoding="utf-8").read()
    replies = [line for line in handshake.split("\n") if line.startswith("< ") and "readyok" not in line]
    search = f"> position startpos\n> go depth 1\n< info depth 1 multipv 1 score cp 0 nodes 20 {INFO} pv {{pv}}\n< bestmove {{legal}}\n"
    for name, lines, refused in [
            ("review2 the whole handshake", replies, None),
            ("review2 an invented option", replies[:3] + ["< option name Threads type spin default 1 min 1 max 1"] + replies[3:],
             "answers no command"),
            ("review2 a missing option", replies[:3] + replies[4:], "answers no command"),
            ("review2 a duplicated option", replies[:4] + replies[3:], "answers no command")]:
        case(name, "> uci\n" + "\n".join(lines) + "\n" + search, refused=refused)

    # 8. A bad move refuses its session alone; the next one is still read.
    status, output, written = run_many({
        "bad.uci": "> position startpos moves a1a1\n> go depth 1\n"
                   f"< info depth 1 multipv 1 score cp 0 nodes 20 {INFO} pv {{pv}}\n< bestmove {{legal}}\n",
        "good.uci": f"> position startpos\n> go depth 1\n"
                    f"< info depth 1 multipv 1 score cp 0 nodes 20 {INFO} pv {{pv}}\n< bestmove {{legal}}\n"})
    if status == 1 and "REFUSED" in output and "bad.uci: line 1" in output and "good.uci" in written:
        print("ok   review 8 a bad move, then a good session")
    else:
        FAILURES.append("review 8 a bad move, then a good session")
        print(f"FAIL review 8 a bad move, then a good session: {output}")
    # 7. The second occurrence of Rules against the D121 verdicts of
    # verification/fixtures/second-occurrence-fortress.tsv, written apart from it (D161).
    sys.path.insert(0, str(HERE))
    import restage
    import chess
    verdicts = 0
    for line in (HERE.parents[2] / "verification/fixtures" / "second-occurrence-fortress.tsv").read_text().splitlines():
        fields = line.split("\t")
        if line.startswith("#") or fields[0] != "verdict":
            continue
        _, name, fen, earlier, after, root, verdict = fields
        board = chess.Board(fen)
        for move in ([] if earlier == "-" else earlier.split()) + after.split():
            board.push_uci(move)
        mine = restage.Rules(int(root)).second_occurrence(board)
        verdicts += 1
        if mine != (verdict == "yes"):
            FAILURES.append(f"verdict {name}")
            print(f"FAIL verdict {name}: Rules says {mine}, the fixture {verdict}")
    print(f"ok   review 7 Rules gives the {verdicts} D121 verdicts of the fixture" if verdicts == 8
          else f"FAIL review 7: {verdicts} verdicts read")
    if verdicts != 8:
        FAILURES.append("review 7 verdicts")

    # A plan settles by hand the position of each search the grammar refuses.
    # It may not leave a literal uncovered, claim any depth at a root with
    # more than one legal move, or keep a literal bestmove without a depth.
    king = "fen 7k/8/5K1Q/8/8/8/8/8 b - - 0 1"
    infinite = f"""> position {king}
> go infinite
< info depth 1 multipv 1 score cp -900 nodes 1 {INFO} pv h8g8
> isready
<* info depth {{depth}} multipv 1 score {{score}} nodes {{nodes}} {INFO} pv {{pv}}
< readyok
> stop
<* info depth {{depth}} multipv 1 score {{score}} nodes {{nodes}} {INFO} pv {{pv}}
< bestmove h8g8
"""
    case("plan go infinite", infinite, plan=[(2, 9, king, "-", 1, "any")],
         written=[f"< info depth 1 multipv 1 score cp -1022 nodes 1 {INFO} pv h8g8", "< bestmove h8g8"])
    case("plan literal outside every row", infinite, plan=[(2, 8, king, "-", 1, "any")],
         refused="outside every row")
    case("plan any depth with several moves", f"""> position startpos
> go infinite
< info depth 1 multipv 1 score cp 0 nodes 20 {INFO} pv {{pv}}
> stop
< bestmove {{legal}}
""", plan=[(2, 5, "startpos", "-", 1, "any")], refused="more than one legal move")
    case("plan literal bestmove without a depth", infinite, plan=[(2, 9, king, "-", 1, "-")],
         refused="a literal bestmove where the plan names no depth")
    rook = "fen 3r4/2n2k2/7p/r6P/P7/4K3/1B6/8 b - - 2 68"
    # The values review of #273 to #276: a literal seldepth outside every row
    # is a literal too, even when score, nodes and pv are placeholders.
    case("plan literal seldepth outside every row", infinite + f"""> position {king}
> go infinite
< info depth 1 seldepth 7 multipv 1 score {{score}} nodes {{nodes}} {INFO} pv {{pv}}
> stop
< bestmove {{legal}}
""", plan=[(2, 9, king, "-", 1, "any")], refused="outside every row")
    case("plan terminal score inside a row", f"""> position fen 7k/5K2/6Q1/8/8/8/8/8 b - - 0 1
> go infinite
< info depth 0 score mate 0
> stop
< bestmove 0000
""", plan=[(2, 5, "fen 7k/5K2/6Q1/8/8/8/8/8 b - - 0 1", "-", 1, "-")], written=["< info depth 0 score cp 0"])
    # Astra's second review of #276: a terminal score needs a row; a row's
    # search ends at its bestmove; a plan's moves are fisher's UCI texts.
    mated = "fen 7k/6Q1/5K2/8/8/8/8/8 b - - 0 1"
    case("plan terminal score outside every row", infinite + f"""> position {mated}
> go depth 1
< info depth 0 score cp 0
< bestmove 0000
""", plan=[(2, 9, king, "-", 1, "any")], refused="outside every row")
    case("plan record after the row's bestmove", f"""> position startpos
> go depth 1
< bestmove {{legal}}
< info depth 1 multipv 1 score cp 0 nodes 20 {INFO} pv {{pv}}
""", plan=[(2, 4, "startpos", "-", 1, "1")], refused="after the row's bestmove")
    # Astra's third review of #276: a repeated record after the row's bestmove
    # ends the search too, and a root with no legal move answers bestmove 0000
    # alone, as check_shape requires outside a plan.
    case("plan repeated record after the row's bestmove", f"""> position startpos
> go depth 1
< info depth 1 multipv 1 score cp 0 nodes 20 {INFO} pv {{pv}}
< bestmove {{legal}}
<* info depth {{depth}} multipv 1 score {{score}} nodes {{nodes}} {INFO} pv {{pv}}
""", plan=[(2, 5, "startpos", "-", 1, "1")], refused="after the row's bestmove")
    for name, best in [("plan a move at a root with no legal move", "a1a2"),
                       ("plan a ponder move at a root with no legal move", "0000 ponder e2e4")]:
        case(name, f"""> position {mated}
> go depth 2
< info depth 0 score mate 0
< bestmove {best}
""", plan=[(2, 4, mated, "-", 1, "2")], refused="a root with no legal move needs bestmove 0000")
    for name, move, refused in [("plan e1h1 refused", "e1h1", "not one of fisher's legal moves"),
                                ("plan e1g1 castles", "e1g1", None)]:
        case(name, f"""> position fen 4k3/8/8/8/8/8/8/4K2R w K - 0 1 moves {move}
> go infinite
< info depth 1 multipv 1 score {{score}} nodes {{nodes}} {INFO} pv {{pv}}
> stop
< bestmove {{legal}}
""", plan=[(2, 5, "fen 4k3/8/8/8/8/8/8/4K2R w K - 0 1", move, 1, "1")], refused=refused)
    case("plan bestmove over a range of depths", f"""> position {rook}
> go infinite depth 2
< info depth 1 multipv 1 score {{score}} nodes {{nodes}} {INFO} pv {{pv}}
> stop
< bestmove a5a4
""", plan=[(2, 5, rook, "-", 1, "1-2")], written=["< bestmove {legal}"])

    # In a plan a literal seldepth stays only where the horizon is quiet and
    # every leaf lies at its ply; otherwise it reads {seldepth}.
    kings = "fen 7k/8/8/8/8/8/8/K7 w - - 0 1"
    case("plan settled seldepth", f"""> position {kings}
> go depth 3
< info depth 3 seldepth 1 multipv 1 score cp 0 nodes {{nodes}} {INFO} pv {{pv}}
< bestmove {{legal}}
""", plan=[(2, 4, kings, "-", 1, "3")])
    case("plan seldepth at the wrong ply", f"""> position {kings}
> go depth 3
< info depth 3 seldepth 3 multipv 1 score cp 0 nodes {{nodes}} {INFO} pv {{pv}}
< bestmove {{legal}}
""", plan=[(2, 4, kings, "-", 1, "3")], refused="every leaf lies at ply 1")
    pawns = "fen 4k3/8/8/3p4/4P3/8/8/4K3 w - - 0 1"
    case("plan seldepth past a capture", f"""> position {pawns}
> go depth 1
< info depth 1 seldepth 1 multipv 1 score {{score}} nodes {{nodes}} {INFO} pv {{pv}}
< bestmove {{legal}}
""", plan=[(2, 4, pawns, "-", 1, "1")],
         written=[f"< info depth 1 seldepth {{seldepth}} multipv 1 score {{score}} nodes {{nodes}} {INFO} pv {{pv}}"])

    # The plan was written before activation added the provenance header.
    # Align its first row with the first go depth 0 in the live session.
    session = (HERE.parent / "uci-depth-and-nodes/sessions/go-depth.uci").read_text(encoding="utf-8").split("\n")
    planned = [line.split("\t")[1:7] for line in (HERE / "plan.tsv").read_text(encoding="utf-8").splitlines()
               if line.startswith("uci-depth-and-nodes/sessions/go-depth.uci\t")]
    first, *_ = planned[0]
    offset = session.index("> go depth 0") + 1 - int(first)
    rows = [(int(first) + offset, int(last) + offset, *settings) for first, last, *settings in planned]

    # The second review of #276: a corrupted terminal score is corrected
    # with its plan row, and the session is refused without that row.
    mate = session.index("< info depth 0 score mate 0")
    bad_score = session.copy()
    bad_score[mate] = "< info depth 0 score cp 0"
    name = "review2 go-depth.uci terminal score written right"
    status, output, written = run_many({"go-depth.uci": "\n".join(bad_score)}, plan=rows)
    text = written.get("go-depth.uci", "").split("\n")
    if status == 0 and len(text) > mate and text[mate] == "< info depth 0 score mate 0":
        print(f"ok   {name}")
    else:
        FAILURES.append(name)
        print(f"FAIL {name}: {output}")

    name = "review2 go-depth.uci terminal score needs its row"
    uncovered = [row for row in rows if row[0] != mate]
    status, output, written = run_many({"go-depth.uci": "\n".join(bad_score)}, plan=uncovered)
    if status == 1 and f"line {mate + 1}: a literal searched value outside every row" in output:
        print(f"ok   {name}")
    else:
        FAILURES.append(name)
        print(f"FAIL {name}: {output}")

    # The third review of #276: the plan covers the terminal root, but
    # any bestmove other than 0000 is still refused.
    assert session[mate + 1] == "< bestmove 0000", session[mate + 1]
    for best in ("a1a2", "0000 ponder e2e4"):
        name = f"review3 go-depth.uci terminal bestmove {best}"
        bad_bestmove = session.copy()
        bad_bestmove[mate + 1] = f"< bestmove {best}"
        status, output, written = run_many({"go-depth.uci": "\n".join(bad_bestmove)}, plan=rows)
        if status == 1 and f"line {mate + 2}: a root with no legal move needs bestmove 0000" in output and not written:
            print(f"ok   {name}")
        else:
            FAILURES.append(name)
            print(f"FAIL {name}: exit status {status}, wrote {sorted(written)}\n{output}")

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


# Each broken copy undoes one requirement: (text of restage.py, replacement,
# the cases that must catch it).
BROKEN = {
    "1 copies a reply it does not read": (
        '            raise Refused(number, f"a reply this script does not read: {raw!r}")', "            continue",
        ["1 tbhits record"]),
    "2 reads on while a search runs": (
        '                raise Refused(number, "a command sent while a search runs")', "                search = None",
        ["2 position while searching"]),
    "3 keeps every node total": (
        "            settled = (depth == 1 or (depth == 2 and single)) and all(", "            settled = True or all(",
        ["3 cutoff-order nodes"]),
    "4 reads Moves as moves": ('        if rest[0] != "moves":', '        if rest[0].lower() != "moves":',
                               ["4 Moves"]),
    "5 judges bestmove at depth 1": (
        "        self.best_depths = [depth]  # the depths the bestmove may come from", "        self.best_depths = [1]",
        ["5 bestmove at the last depth"]),
    "6 leaves the search open after bestmove": (
        "                search.best = (number, best)\n                search = None",
        "                search.best = (number, best)", ["6 record after bestmove"]),
    "plan keeps every literal seldepth": ("            if quiet and low == high:", "            if True:",
                                          ["plan seldepth past a capture"]),
    "6 reads a literal seldepth": (
        '                    raise Refused(number, "a literal seldepth")\n                search.records.append',
        "                    pass\n                search.records.append", ["6 literal seldepth"]),
    "plan leaves a literal uncovered": (
        '            raise Refused(number, "a literal searched value outside every row of the plan")', "            pass",
        ["plan literal outside every row"]),
    "plan reads a literal seldepth as no literal": (
        '                or re.search(r" seldepth [0-9]", raw) or not raw.endswith(" pv {pv}"))',
        '                or not raw.endswith(" pv {pv}"))', ["plan literal seldepth outside every row"]),
    "plan exempts terminal scores": (
        '        return raw != "< bestmove {legal}"\n    if TERMINAL.match(raw):\n'
        "        # A terminal score says checkmate or stalemate, so it needs the\n"
        "        # position a row establishes (values review of #276).\n        return True",
        '        return raw not in ("< bestmove {legal}", "< bestmove 0000")\n    if TERMINAL.match(raw):\n'
        "        return False",
        ["plan terminal score outside every row"]),
    "plan reads a repeated record after the row's bestmove": (
        '                                            or raw.startswith("<* ")):\n                # The row\'s search ended',
        "                                            ):\n                # The row's search ended",
        ["plan repeated record after the row's bestmove"]),
    "plan takes any bestmove at a root with no legal move": (
        '                    raise Refused(number, "a root with no legal move needs bestmove 0000")',
        "                    pass",
        ["plan a move at a root with no legal move", "plan a ponder move at a root with no legal move",
         "review3 go-depth.uci terminal bestmove a1a2", "review3 go-depth.uci terminal bestmove 0000 ponder e2e4"]),
    "plan reads on after the row's bestmove": (
        '                raise Refused(number, "a searched record after the row\'s bestmove")',
        "                pass", ["plan record after the row's bestmove"]),
    "plan takes any depth at any root": (
        '                raise Refused(first, f"plan line {row[\'line\']}: any depth, but more than one legal move")',
        "                pass", ["plan any depth with several moves"]),
    "review 1 keeps the terminal score": ("            if new != old:\n                changes.append(Change(number, old, new, [f\"terminal",
                                          "            if False:\n                changes.append(Change(number, old, new, [f\"terminal",
                                          ["review 1 terminal scores written right"]),
    "review 2 takes any counter": ('        if not re.fullmatch(r"[0-9]+", text) or int(text) > U64_MAX or int(text) < least:',
                                   '        if not re.fullmatch(r"[0-9]+", text):',
                                   ["review 2 fullmove past u64", "review 2 halfmove past u64"]),
    "review2 takes any move python-chess reads": (
        "            if text not in legal:", "            if text not in legal and chess.Move.from_uci(text) not in board.legal_moves:",
        ["review2 e1h1 refused"]),
    "review2 takes any option line": (
        "                if not owed or owed[0][0] != raw:",
        "                if owed and raw.startswith(\"< option \"):\n                    continue\n"
        "                if not owed or owed[0][0] != raw:",
        ["review2 an invented option", "review2 the whole handshake"]),
    "review 3 reads a CR": ('    if b"\\r" in data:', '    if False:', ["review 3 lone CR"]),
    "review 4 takes any MultiPV": ("and MULTIPV_RANGE[0] <= number_value <= MULTIPV_RANGE[1]:", "and number_value > 0:",
                                   ["review 4 MultiPV 256"]),
    "review 5 copies any reply": (
        '                    raise Refused(number, f"{raw!r} answers no command sent (expected {expected})")',
        "                    continue", ["review 5 readyok after bestmove"]),
    "review 5 reads on after quit": ('                raise Refused(number, "a command after quit or end of input")',
                                     "                pass", ["review 5 go after quit"]),
}
FILES = [("piece-square-tables", "restage.py"), ("piece-square-tables", "test-restage.py"),
         ("piece-square-tables", "pesto.py"), ("piece-square-tables", "pesto.tsv"),
         ("searchmoves", "reference.py"), ("past-the-horizon", "second-occurrence.py"),
         ("multipv/sessions", "handshake.uci"), ("uci-depth-and-nodes/sessions", "go-depth.uci"), ("piece-square-tables", "plan.tsv")]


def scratch_copy(directory):
    root = Path(directory) / "verification/expectations"
    for folder, file in FILES:
        (root / folder).mkdir(parents=True, exist_ok=True)
        shutil.copy(HERE.parent / folder / file, root / folder / file)
    (Path(directory) / "verification/fixtures").mkdir()
    shutil.copy(HERE.parents[2] / "verification/fixtures" / "second-occurrence-fortress.tsv",
                Path(directory) / "verification/fixtures" / "second-occurrence-fortress.tsv")
    return root / "piece-square-tables"


def suite(folder):
    done = subprocess.run([sys.executable, "-I", str(folder / "test-restage.py")], capture_output=True, text=True)
    failed = {line.split(":")[0][5:] for line in done.stdout.splitlines() if line.startswith("FAIL")}
    return done, failed


def broken():
    # The unchanged copy must pass first: a suite that cannot run at all
    # (python-chess missing, a file not copied) would make every broken copy
    # "fail" (review of #272).
    with tempfile.TemporaryDirectory() as directory:
        done, failed = suite(scratch_copy(directory))
        if done.returncode or "all cases pass" not in done.stdout:
            raise SystemExit(f"the unchanged suite does not pass in a scratch copy:\n{done.stdout}{done.stderr}")
    print("the unchanged suite passes in a scratch copy")
    missed = []
    for name, (old, new, cases) in BROKEN.items():
        with tempfile.TemporaryDirectory() as directory:
            folder = scratch_copy(directory)
            copy = folder / "restage.py"
            text = copy.read_text(encoding="utf-8")
            if text.count(old) != 1:
                raise SystemExit(f"{name}: the text to break is not in restage.py once")
            copy.write_text(text.replace(old, new), encoding="utf-8")
            done, failed = suite(folder)
            caught = [c for c in cases if c in failed]
            print(f"{name}: {'caught by ' + ', '.join(caught) if caught else 'NOT CAUGHT'}"
                  f" (failing: {', '.join(sorted(failed)) or 'none'})")
            if not caught or "Traceback" in done.stderr:
                missed.append(name)
    if missed:
        raise SystemExit(f"{len(missed)} broken copies are not caught by their case: {', '.join(missed)}")
    print("every broken copy fails its case")


if __name__ == "__main__":
    if sys.argv[1:] == ["--broken"]:
        broken()
    elif sys.argv[1:]:
        raise SystemExit("usage: test-restage.py [--broken]")
    else:
        main()
