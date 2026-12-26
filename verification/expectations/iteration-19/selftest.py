"""Checks of the tools here, so that agreement means something.

    python3 selftest.py [STOCKFISH]

- model.py gives the published position keys and the staged pairs, PeSTO's
  evaluation, and, with the reduction off, the node counts of depth 5 that
  crates/bench/tests/signature.rs keeps. Those counts are fisher's. They test
  the model and are no expected value of iteration 19.
- proof.py finds the published mates in two and refuses them one move sooner,
  and refuses a mate that the defender's draw by repetition stops.
- audit.py refuses a mate against the side to move at the first place when
  another move escapes it, and accepts it at a lower place.
- transcripts.py follows a session through refused commands, and stops when a
  refusal is taken out of the file or put in.
- unreadable.py takes the second reader's word for a table error only when its
  WDL field says so at the position. It refuses six false readers.
- witness.py, given Stockfish, refuses each of nine wrong rows.
"""

import random
import shutil
import subprocess
import sys
import tempfile
import textwrap
from pathlib import Path

import chess

import audit
import model
import pesto
import proof
import transcripts
import unreadable
from model import HERE
from tables import rows

EXPECTATIONS = HERE.parent
COUNTS = (13017, 105796, 3617, 25108, 48023, 73100)


def expect(what, holds):
    if not holds:
        sys.exit(f"FAILS: {what}")
    print(f"holds: {what}")


def lines(path):
    return [line.rstrip("\n").split("\t") for line in open(EXPECTATIONS / path, encoding="utf-8")
            if line.strip() and not line.startswith("#")]


def model_holds():
    keys = [row for row in lines("position-hash/polyglot-keys.tsv") if any("/" in part for part in row)]
    for row in keys:
        fen = next(part for part in row if "/" in part)
        published = next(part for part in row if part != fen)
        expect(f"the published key of {fen}", model.position_hash(chess.Board(fen)) == int(published, 16))
    pairs = [row for row in lines("position-hash/position-hash-pairs.tsv") if len(row) > 3 and "/" in row[2]]
    same = [(model.position_hash(chess.Board(row[2])) == model.position_hash(chess.Board(row[3]))) == (row[1] == "same")
            for row in pairs]
    expect(f"{len(pairs)} staged pairs of position hashes", pairs and all(same))
    chosen, board = random.Random(19), chess.Board()
    for _ in range(300):
        if board.is_game_over():
            board = chess.Board()
        board.push(chosen.choice(list(board.legal_moves)))
        if model.evaluate(board) != pesto.evaluate(board):
            sys.exit(f"FAILS: the evaluation of {board.fen()}")
    print("holds: 300 evaluations")
    fens = [row[0].split(";")[0].strip() for row in lines("perft/perft.epd")]
    for fen, count in zip(fens, COUNTS, strict=True):
        go = model.Go(chess.Board(fen), table=model.Table(audit.HASH_16), reduce=False)
        go.run(5)
        expect(f"{count} nodes at depth 5 without the reduction", go.nodes == count)


def proof_holds():
    mates = lines("mate-in-two/mate-in-two.tsv")[:20]
    for _, fen, move, *_ in mates:
        board = chess.Board(fen)
        if not proof.proves(board, move, "mate 2") or proof.proves(board, move, "mate 1"):
            sys.exit(f"FAILS: the published mate in two of {fen}")
    print(f"holds: {len(mates)} published mates in two, and none in one")
    # Only the staged game makes a2b1 a defence: ../fisher-wrmg/claims.tsv.
    root = next(row for row in rows(EXPECTATIONS / "fisher-wrmg/sessions.tsv") if row["name"] == "black-depth")
    words = root["position"].split()
    start, moves = " ".join(words[2:8]), words[9:]
    board, earlier = model.game(start, moves)
    after = board.copy(stack=False)
    after.push_uci("a2b1")
    game = earlier + [model.key(board), model.key(after)]
    expect("with the game counted a2b1 is not mated within 3 plies",
           not proof.forces(after, after.turn, 3, game, len(game) - 2))
    expect("with the game left out it is", proof.forces(after, after.turn, 3, [model.key(after)], 0))


def audit_holds():
    """h7h6 of the staged root is mated next move, and g8f8 is not."""
    fens = {row["id"]: row["fen"] for row in rows(EXPECTATIONS / "iteration-18/mates.tsv")}
    for name, move in (("mated-below-the-first-place", "h7h6"), ("mated-below-the-first-place-mirrored", "h2h3")):
        board = chess.Board(fens[name])
        expect(f"{name}: {move} mate -1 holds at the second place", audit.proved(board, 2, move, "mate -1"))
        expect(f"{name}: {move} mate -1 does not hold at the first", not audit.proved(board, 1, move, "mate -1"))
        expect(f"{name}: it holds there when {move} is the only eligible move",
               audit.proved(board, 1, move, "mate -1", (move,)))


def transcripts_hold():
    """uci/sessions/go-infinite.uci has a go after an unknown word, a go and a
    position refused while it runs, and a position obeyed after its stop."""
    text = (EXPECTATIONS / "uci/sessions/go-infinite.uci").read_text(encoding="utf-8")
    kept, other = "7k/8/5K1Q/8/8/8/8/8", "7k/8/5K2/6Q1/8/8/8/8"
    got = [(kind, " ".join(rest), why, board.board_fen()) for _, kind, rest, why, board, _ in transcripts.follow(text)]
    asked = f"fen {other} b - - 0 1"
    expect("go-infinite.uci refuses one go and one position, and keeps the board", got == [
        ("position", f"fen {kept} b - - 0 1", "", kept), ("go", "depth infinite", "", kept), ("go", "infinite", "", kept),
        ("go", "", "busy", kept), ("position", asked, "busy", kept), ("go", "", "", kept), ("go", "", "", kept),
        ("position", asked, "", other), ("go", "", "", other), ("go", "", "", other)])
    refusal = "< info string {message:position rejected: waiting for stop}\n"
    for what, changed in (("without a refusal", text.replace(refusal, "")), ("with one too many", text.replace(
            "< bestmove h8h7\n", "< bestmove h8h7\n" + refusal))):
        try:
            list(transcripts.follow(changed))
        except ValueError:
            print(f"holds: go-infinite.uci {what} is refused")
        else:
            sys.exit(f"FAILS: go-infinite.uci {what} is followed")


# A reader as the second one behaves, for one position, and one change to it each.
READER = """
import os, sys
folders, fens = sys.argv[1:], sys.stdin.read().splitlines()
cut, bad = (any(folder.endswith(name) for folder in folders) for name in ("wdl-truncated", "wdl-bad-magic"))
if cut or len(folders) == 1 and os.path.getsize(folders[0] + "/KRvKN.rtbw") == 63231:
    sys.stderr.write('Error: Custom { kind: InvalidData, error: "unexpected file size" }\\n')
    sys.exit(1)
for fen in fens:
    error = "error failed to probe wdl table KRvKN: invalid"
    wdl, dtz = (error, error) if bad else ("0", "0")
    CHANGE
    print(fen, wdl, dtz, sep="\\t")
"""
FALSE_READERS = (
    ("one that ends in a crash for any error", "sys.exit('error') if bad else None"),
    ("one with an error in the DTZ field alone", "wdl = '0'"),
    ("one with an error of another table", "wdl = wdl.replace('KRvKN', 'KRvK')"),
    ("one with other output", "print('error') if bad else None"),
    ("one that echoes another position", "fen = fen + ' ' if bad else fen"),
    ("one that fails with whole tables", "wdl = error"),
)


def second_reader_holds():
    """unreadable.py against readers that say something else than an error of
    the damaged table at the position."""
    question, copy, _ = next(case for case in unreadable.cases() if case[1] == "broken/wdl-bad-magic")
    found = []
    for copy in ("broken/wdl-bad-magic", "broken/wdl-truncated"):
        directories = [*unreadable.origin.DIRECTORIES, unreadable.origin.FIXTURES / copy]
        found.append((unreadable.row(question, copy, unreadable.Reader(*directories))[0], directories))
    with tempfile.TemporaryDirectory() as folder:
        def read_by(change):
            path = Path(folder) / "reader"
            path.write_text(f"#!{sys.executable}" + textwrap.dedent(READER).replace("CHANGE", change), encoding="utf-8")
            path.chmod(0o755)
            return list(unreadable.witnessed(found, path))

        expect("unreadable.py takes the word of a reader that errs as the second one does", len(read_by("pass")) == 3)
        for what, change in FALSE_READERS:
            try:
                read_by(change)
            except ValueError as refused:
                print(f"holds: unreadable.py refuses {what}: {str(refused)[:90]}")
            else:
                sys.exit(f"FAILS: unreadable.py believes {what}")


WRONG = (  # file, id, move or None, column, value
    ("moves.tsv", "control", "g1f1", "reduced", "no"),
    ("moves.tsv", "control", "h2h3", "reduced", "yes"),
    ("moves.tsv", "control", "g1f1", "attempts", "shorter 2"),
    ("moves.tsv", "control", "g1f1", "first-to-beta", "above"),
    ("moves.tsv", "equal-to-beta", "g1f1", "attempts", "shorter 1"),
    ("moves.tsv", "confirmed-at-beta", "b1c3", "second-to-beta", "below"),
    ("questions.tsv", "seven-pieces", None, "pieces", "8"),
    ("below-null.tsv", "below-a-null-move", "a2a3", "attempts", "shorter 1"),
    ("below-null.tsv", "below-a-null-move", "a2a3", "place", "3"),
)


def witness_holds(stockfish):
    for name, identity, move, column, value in WRONG:
        with tempfile.TemporaryDirectory() as folder:
            place = Path(folder) / "expectations"
            (place / "iteration-19").mkdir(parents=True)
            for needed in ("halfmove-clock-reuse", "searchmoves", "static-exchange-evaluation", "piece-square-tables"):
                (place / needed).symlink_to(EXPECTATIONS / needed)
            for needed in ("witness.py", "questions.tsv", "moves.tsv", "below-null.tsv", "origin.tsv"):
                shutil.copy(HERE / needed, place / "iteration-19" / needed)
            path = place / "iteration-19" / name
            text, columns, changed = [], None, 0
            for line in path.read_text(encoding="utf-8").split("\n"):
                parts = line.split("\t")
                if not line.startswith("#") and columns is None:
                    columns = parts
                elif columns and parts[0] == identity and (move is None or parts[columns.index("move")] == move):
                    parts[columns.index(column)] = value
                    changed += 1
                text.append("\t".join(parts))
            path.write_text("\n".join(text), encoding="utf-8")
            ran = subprocess.run([sys.executable, "-I", "-B", str(place / "iteration-19/witness.py"), stockfish],
                                 capture_output=True, text=True)
            told = ran.stderr.strip()
            expect(f"witness.py refuses {identity}, {column} {value}: {told}",
                   changed == 1 and ran.returncode == 1 and told.startswith(identity + ":"))


if __name__ == "__main__":
    model_holds()
    proof_holds()
    audit_holds()
    transcripts_hold()
    second_reader_holds()
    if len(sys.argv) > 1:
        witness_holds(sys.argv[1])
