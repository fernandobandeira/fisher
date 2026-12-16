"""Write the four value files of this directory. README.md describes them.

    python3 -I derive.py            # write them
    python3 -I derive.py --check    # exit 1 if any differs
    python3 -I derive.py --published see.epd   # compare published.tsv with Leorik's file

Written for fisher-qda.1 on 2026-12-16 on python-chess 1.11.2 by an author who
implements nothing in iteration 16. Nothing here came from fisher.
"""

import hashlib
from pathlib import Path
import sys

import chess

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE), str(HERE.parent / "searchmoves")]
import exchange  # noqa: E402
import reference  # noqa: E402

PUBLISHED_SHA256 = "24ea7758a41ec8cb3feeb6f9a1a4a5cce652f6e9c09ad00090466de81ba96ec6"
STAGED = "Staged for fisher-qda.1 on 2026-12-16 by an author who implements nothing in iteration 16."

# (what the row reaches, name, FEN, capture, the value counted by hand, the count)
CHOSEN = [
    ("a winning capture", "undefended-knight", "7k/8/8/3n4/4P3/8/8/7K w - - 0 1", "e4d5", 300, "300"),
    ("an equal capture", "bishop-for-bishop", "7k/8/4p3/3b4/4B3/8/8/7K w - - 0 1", "e4d5", 0, "300 - 300"),
    ("a bishop and a knight are worth the same", "bishop-for-knight", "7k/8/4p3/3n4/4B3/8/8/7K w - - 0 1", "e4d5", 0, "300 - 300"),
    ("a losing capture", "queen-for-rook", "7k/8/4p3/3r4/8/8/8/3Q3K w - - 0 1", "d1d5", -400, "500 - 900"),
    ("the first capture is made although it loses", "queen-for-pawn", "7k/8/2p5/3p4/8/8/8/3Q3K w - - 0 1", "d1d5", -800, "100 - 900"),
    ("the other color stops: taking the rook loses the queen", "other-color-stops", "3q3k/8/8/3p4/8/8/3R4/3R3K w - - 0 1", "d2d5", 100, "100"),
    ("the capturing color stops: taking the pawn loses the queen", "capturing-color-stops", "3r3k/8/4p3/3n4/4B3/8/8/3Q3K w - - 0 1", "e4d5", 0, "300 - 300"),
    ("the pawn takes back, not the queen", "least-valuable-takes", "3q3k/8/4p3/3p4/8/2N2B2/8/7K w - - 0 1", "c3d5", -200, "100 - 300, then White stops: 100 - 300 loses"),
    ("a piece revealed behind one that has taken, of the same color", "own-bishop-revealed", "7k/8/4p3/3n4/4P3/5B2/8/7K w - - 0 1", "e4d5", 300, "300, then Black stops or 100 - 100"),
    ("a piece revealed behind one that has taken, of the other color, on a file", "other-rook-revealed", "7k/8/8/3p4/8/8/3R2K1/3r4 w - - 0 1", "d2d5", -400, "100 - 500"),
    ("a piece revealed behind one that has taken, of the other color, on a diagonal", "other-bishop-revealed", "7k/8/8/3n4/4P3/8/6b1/K7 w - - 0 1", "e4d5", 200, "300 - 100"),
    ("a pinned piece that cannot take", "pinned-knight-cannot-take", "4k3/4n3/8/3p4/8/2N5/8/4R1K1 w - - 0 1", "c3d5", 100, "100"),
    ("a pinned piece that takes along the pin", "pinned-rook-takes-along-the-pin", "4k3/4r3/8/8/4p3/8/8/4R1K1 w - - 0 1", "e1e4", -400, "100 - 500"),
    ("a pin ends when the pinning piece is the one that takes", "pinning-queen-leaves-the-pin", "4k3/4n3/2p5/8/4Q3/8/8/6K1 w - - 0 1", "e4c6", -800, "100 - 900"),
    ("the first capture uncovers a check that the pawn cannot answer", "check-uncovered", "4k3/8/2p5/3p4/8/4N3/8/4R1K1 w - - 0 1", "e3d5", 100, "100"),
    ("a king that may take because the square is safe", "king-takes-back", "6k1/5p2/8/8/2B5/8/8/6K1 w - - 0 1", "c4f7", -200, "100 - 300"),
    ("a king that may not take", "king-may-not-take", "6k1/5p2/8/8/2B5/8/8/5RK1 w - - 0 1", "c4f7", 100, "100"),
    ("a king that may not take because of a revealed piece", "king-may-not-take-past-a-revealed-bishop", "6k1/5p2/8/3Q4/2B5/8/8/6K1 w - - 0 1", "d5f7", 100, "100"),
    ("a king that may not take where only a pinned piece defends", "king-may-not-take-past-a-pinned-knight", "3b2k1/5p2/8/6N1/2B4K/8/8/8 w - - 0 1", "c4f7", 100, "100"),
    ("the king takes last: the queen would have to take first and reveal the rook", "king-takes-last", "3R4/3q4/4k3/3p4/8/2N5/8/6K1 w - - 0 1", "c3d5", 100, "100, then Black stops: 300 - 900 + 500 loses"),
    ("the king makes the first capture", "king-takes-first", "7k/8/8/8/8/8/5n2/6K1 w - - 0 1", "g1f2", 300, "300"),
    ("en passant, winning", "en-passant-wins-a-pawn", "7k/8/8/3pP3/8/8/8/7K w - d6 0 1", "e5d6", 100, "100"),
    ("en passant, with the capturing pawn taken back", "en-passant-taken-back", "7k/2p5/8/3pP3/8/8/8/7K w - d6 0 1", "e5d6", 0, "100 - 100"),
    ("en passant reveals a rook behind the pawn taken", "en-passant-reveals-own-rook", "7k/2p5/8/3pP3/8/8/8/3R3K w - d6 0 1", "e5d6", 100, "100, then Black stops or 100 - 100"),
    ("en passant reveals a bishop behind the capturing pawn", "en-passant-reveals-own-bishop", "7k/2p5/8/3pP3/5B2/8/8/7K w - d6 0 1", "e5d6", 100, "100, then Black stops or 100 - 100"),
    ("en passant reveals the other color's rook behind the pawn taken", "en-passant-reveals-other-rook", "7k/8/8/3pP3/8/8/6K1/3r4 w - d6 0 1", "e5d6", 0, "100 - 100"),
    ("en passant by Black", "en-passant-by-black", "7k/8/8/8/3pP3/8/8/4R2K b - e3 0 1", "d4e3", 0, "100 - 100"),
    ("a first capture that promotes to a queen", "promotes-to-a-queen", "r7/1P5k/8/8/8/8/8/7K w - - 0 1", "b7a8q", 1300, "500 + 800"),
    ("a first capture that promotes to a rook", "promotes-to-a-rook", "r7/1P5k/8/8/8/8/8/7K w - - 0 1", "b7a8r", 900, "500 + 400"),
    ("a first capture that promotes to a bishop", "promotes-to-a-bishop", "r7/1P5k/8/8/8/8/8/7K w - - 0 1", "b7a8b", 700, "500 + 200"),
    ("a first capture that promotes to a knight", "promotes-to-a-knight", "r7/1P5k/8/8/8/8/8/7K w - - 0 1", "b7a8n", 700, "500 + 200"),
    ("the piece promoted to is the one taken back", "promoted-queen-taken-back", "r3r3/1P5k/8/8/8/8/8/7K w - - 0 1", "b7a8q", 400, "500 + 800 - 900"),
    ("a pawn takes back onto the last rank, before the bishop", "pawn-promotes-taking-back", "k7/8/8/8/6b1/4N3/2p3K1/3r4 w - - 0 1", "e3d1", -600, "500 - (300 + 800)"),
    ("a pawn that promoted taking back is taken as a queen", "pawn-promotes-and-is-taken", "7k/8/8/8/8/4N3/2p3K1/R2r4 w - - 0 1", "e3d1", 300, "500 - (300 + 800 - 900)"),
    ("equal bishops: e4 comes before c6, and reveals the bishop on f3", "equal-bishops-lower-rank-first", "7k/8/2b5/3p4/4b3/2N2B2/8/K2Q4 w - - 0 1", "c3d5", 100, "100, then Black stops or 300 - 300"),
    ("equal bishops: c4 comes before e4, and reveals the bishop on b3", "equal-bishops-same-rank", "3q3k/2n5/8/3P4/2B1B3/1b6/8/7K b - - 0 1", "c7d5", 100, "100, then White stops or 300 - 300"),
    ("the bishop on c4 takes before the knight on f4 and reveals the bishop on b3", "bishop-before-knight", "3q3k/2n5/8/3P4/2B2N2/1b6/8/7K b - - 0 1", "c7d5", 100, "100, then White stops or 300 - 300"),
    ("the knight on c3 takes before the bishop on c4, which still blocks b3", "knight-before-bishop", "3q3k/2n5/8/3P4/2B5/1bN5/8/7K b - - 0 1", "c7d5", -200, "100 - 300, then Black stops because taking with the queen loses material"),
    ("the rook takes back a promoted rook", "promoted-rook-taken-back", "r3r3/1P5k/8/8/8/8/8/7K w - - 0 1", "b7a8r", 400, "500 + 400 - 500"),
    ("the rook takes back a promoted bishop", "promoted-bishop-taken-back", "r3r3/1P5k/8/8/8/8/8/7K w - - 0 1", "b7a8b", 400, "500 + 200 - 300"),
    ("the rook takes back a promoted knight", "promoted-knight-taken-back", "r3r3/1P5k/8/8/8/8/8/7K w - - 0 1", "b7a8n", 400, "500 + 200 - 300"),
    ("Black takes en passant and removing the pawn on e4 reveals the rook on e8", "black-en-passant-reveals-rook", "4r2k/8/8/8/3pP3/8/5P2/7K b - e3 0 1", "d4e3", 100, "100, then White stops or 100 - 100"),
]

# Published rows left out. Nothing else of the file is left out.
NOT_A_CAPTURE = [*range(7, 15), *range(50, 61), 74]
LEFT_OUT = {
    19: "the published 0 lets the pawn on f6 take on e5, but the queen on h4 pins it to the king on e7; by the definition the value is 100",
    71: "the published 0 has the bishop on g4 take back before the pawn on c2, which would promote; by the definition the pawn takes first and the value is -800",
    72: "Nxd1 names two legal captures, from c3 and from e3; by the definition both are worth the published -800",
}
PUBLISHED = HERE / "published.tsv"

# (name, FEN, depth, the moves to the position where the capture is tried, the capture)
ALONE = [
    ("quiescence-search", "3q4/8/3p4/4p3/8/2Pk4/1K6/3QR3 b - - 0 1", 1, "d3c4", "e1e5"),
    ("inside-the-depth", "3q4/1B6/3p3K/4p3/8/8/P2k4/3QR3 b - - 0 1", 2, "d2c3", "e1e5"),
    ("at-the-root", "3q4/1B6/3p3K/4p3/8/2k5/P7/3QR3 w - - 0 1", 1, "", "e1e5"),
]
# (name, FEN, depth, the moves to the position where every move is tried)
ELIGIBLE = [
    ("quiescence-search", "5b2/2P5/8/1p6/b7/1B6/n7/4KQ1k b - - 0 1", 1, "h1h2"),
    ("quiescence-search-in-check", "8/8/K7/8/k1Q5/8/nP6/7n b - - 0 1", 1, "a2b4"),
    ("inside-the-depth", "8/8/P7/8/R1p5/8/R1b5/k3K3 b - - 0 1", 2, "a1b1"),
    ("two-captures-in-check", "8/p7/K7/8/k1Q5/8/nP6/7n b - - 0 1", 1, "a2b4"),
]


def row(name, board, move):
    worth = exchange.value(board, move)
    played = " ".join(capture.uci() for capture, _ in exchange.captures(board, move))
    return f"{name}\t{board.fen()}\t{move.uci()}\t{worth}\t{exchange.class_of(worth)}\t{played}"


def chosen():
    yield f"# {STAGED}"
    yield "# Positions chosen for the hard cases and valued by hand. exchange.py on python-chess 1.11.2"
    yield "# gives each value again. Written by derive.py. README.md describes the fields:"
    yield "# name, FEN, capture, value, class, captures when neither color stops"
    for case, name, fen, capture, by_hand, count in CHOSEN:
        board, move = chess.Board(fen), chess.Move.from_uci(capture)
        if not board.is_valid() or board.fen() != fen:
            raise SystemExit(f"{name}: {fen} is not a valid position written in full")
        if exchange.value(board, move) != by_hand:
            raise SystemExit(f"{name}: {exchange.value(board, move)}, but {by_hand} by hand")
        yield f"# {case[0].upper()}{case[1:]}. By hand: {count}."
        yield row(name, board, move)


def published_rows(text):
    """(line, board, SAN, value) for each line of see.epd."""
    for number, line in enumerate(text.splitlines(), 1):
        fields = line.split(";")
        board = chess.Board(" ".join(fields[0].split()[:4]) + " 0 1")
        yield number, board, fields[1].strip(), int(fields[2])


def published(text):
    yield f"# {STAGED}"
    yield "# Values published in Leorik's see.epd at 1768b138531261dc65c378f909085d5c49bc056c,"
    yield "# https://github.com/lithander/Leorik/blob/1768b138531261dc65c378f909085d5c49bc056c/Leorik.Test/see.epd"
    yield f"# (SHA-256 {PUBLISHED_SHA256}), taken 2026-12-16."
    yield "# Copyright (c) 2023 Thomas Jahn, MIT License: LICENSE.leorik."
    yield "# Position, capture and value are the file's. The class follows from the value. The captures come"
    yield "# from exchange.py on python-chess 1.11.2. Written by derive.py. README.md lists the rows left out."
    yield "# name (leorik-<line of see.epd>), FEN, capture, value, class, captures when neither color stops"
    for number, board, san, worth in published_rows(text):
        if number in LEFT_OUT:
            continue
        move = board.parse_san(san)
        if board.is_capture(move) == (number in NOT_A_CAPTURE):
            raise SystemExit(f"line {number}: wrongly listed as a capture or as none")
        if number in NOT_A_CAPTURE:
            continue
        if exchange.value(board, move) != worth:
            raise SystemExit(f"line {number}: published {worth}, {exchange.value(board, move)} by the definition")
        yield row(f"leorik-{number}", board, move)


def again(text):
    """published.tsv with every derived field worked out again and compared."""
    for line in text.splitlines():
        if line.startswith("#"):
            yield line
            continue
        name, fen, capture, worth, _, _ = line.split("\t")
        board, move = chess.Board(fen), chess.Move.from_uci(capture)
        if exchange.value(board, move) != int(worth):
            raise SystemExit(f"{name}: published {worth}, {exchange.value(board, move)} by the definition")
        yield row(name, board, move)


def reached(fen, depth, moves):
    """The position `moves` lead to, its ply and its remaining depth."""
    board = chess.Board(fen)
    if not board.is_valid() or board.fen() != fen:
        raise SystemExit(f"{fen} is not a valid position written in full")
    for move in moves.split():
        if [legal.uci() for legal in board.legal_moves] != [move]:
            raise SystemExit(f"{fen}: {move} is not the only legal move")
        board.push_uci(move)
    ply = len(moves.split())
    return board, ply, depth - ply


def eligible(board, remaining):
    """The moves the search may not leave out, by the rules of chess and D142."""
    moves = list(board.legal_moves)
    if remaining == 0 and not board.is_check():
        moves = [move for move in moves if board.is_capture(move) or move.promotion == chess.QUEEN]
    return moves


def root_score(fen, depth, moves, left_out=None):
    """The root's score by ../searchmoves/reference.py, with one move left out
    where `moves` lead. Each move to there is the only legal one, so the root's
    score is that position's, its sign changed once a ply."""
    board, ply, remaining = reached(fen, depth, moves)
    scores = []
    if remaining == 0 and not board.is_check():
        scores.append(reference.evaluation(board))  # Standing pat.
    for move in eligible(board, remaining):
        if move == left_out:
            continue
        board.push(move)
        scores.append(-reference.negamax(board, max(remaining - 1, 0), ply + 1)[0])
        board.pop()
    score = max(scores) * (-1) ** ply
    if left_out is None:
        whole = max(result[0] for result in reference.root(chess.Board(fen), depth, set())[0])
        if score != whole:
            raise SystemExit(f"{fen} at depth {depth}: {score}, but the reference scores {whole}")
    return reference.uci_score(score)


def alone():
    yield f"# {STAGED}"
    yield "# A losing capture that alone reaches the score of ../searchmoves/reference.py"
    yield "# --past-the-horizon --evaluation=tables, on python-chess 1.11.2. Written by derive.py."
    yield "# name, root FEN, depth, moves to the position where it is tried or -, losing capture, its exchange value,"
    yield "# the root's score, the root's score with that capture left out there"
    for name, fen, depth, moves, capture in ALONE:
        board, _, _ = reached(fen, depth, moves)
        move = chess.Move.from_uci(capture)
        worth = exchange.value(board, move)
        score, without = root_score(fen, depth, moves), root_score(fen, depth, moves, move)
        if worth >= 0 or score == without:
            raise SystemExit(f"{name}: {capture} is worth {worth}; {score} with it and {without} without")
        yield "\t".join([name, fen, str(depth), moves or "-", capture, str(worth), score, without])


def eligible_moves():
    yield f"# {STAGED}"
    yield "# Every move the search must try in one position when no cutoff ends it, and no other. The moves are"
    yield "# python-chess 1.11.2's, the scores those of ../searchmoves/reference.py --past-the-horizon"
    yield "# --evaluation=tables. Written by derive.py. The order of the rows means nothing."
    yield "# name, root FEN, depth, moves to the position, the root's score, move, class or - for no capture,"
    yield "# exchange value or -, the root's score with that move alone left out there"
    for name, fen, depth, moves in ELIGIBLE:
        board, _, remaining = reached(fen, depth, moves)
        score = root_score(fen, depth, moves)
        unseen = False
        for move in eligible(board, remaining):
            worth = exchange.value(board, move) if board.is_capture(move) else None
            without = root_score(fen, depth, moves, move)
            unseen = unseen or (worth is not None and worth < 0 and without == score)
            kind = "-" if worth is None else exchange.class_of(worth)
            yield "\t".join([name, fen, str(depth), moves, score, move.uci(), kind,
                             "-" if worth is None else str(worth), without])
        if not unseen:
            raise SystemExit(f"{name}: leaving out each losing capture changes the score")


def main():
    reference.EVALUATION = "tables"
    reference.PAST_THE_HORIZON = True
    if len(sys.argv) == 3 and sys.argv[1] == "--published":
        source = Path(sys.argv[2]).read_bytes()
        if hashlib.sha256(source).hexdigest() != PUBLISHED_SHA256:
            raise SystemExit(f"{sys.argv[2]} is not the pinned see.epd")
        lines = list(published(source.decode()))
        if "\n".join(lines) + "\n" != PUBLISHED.read_text():
            raise SystemExit("published.tsv differs from see.epd")
        print(f"published.tsv has {sum(not line.startswith('#') for line in lines)} rows of see.epd, unchanged")
        return
    if sys.argv[1:] not in ([], ["--check"]):
        raise SystemExit(__doc__)
    files = {
        "chosen.tsv": chosen(),
        "published.tsv": again(PUBLISHED.read_text()),
        "alone.tsv": alone(),
        "eligible.tsv": eligible_moves(),
    }
    different = False
    for name, lines in files.items():
        text = "\n".join(lines) + "\n"
        path = HERE / name
        if not sys.argv[1:]:
            path.write_text(text)
        elif not path.exists() or path.read_text() != text:
            print(f"{name} differs")
            different = True
        else:
            print(f"{name} unchanged")
    raise SystemExit(different)


if __name__ == "__main__":
    main()
