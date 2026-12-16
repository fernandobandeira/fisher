"""Produces every staged file in verification/expectations/draws/ except README.md.

Written by fisher-01c.1 on 2026-11-29 on python-chess 1.11.2, by an author
who implements none of fisher-01c.2, fisher-01c.4 or fisher-01c.5
(fisher-r6y D123). Every verdict comes from python-chess or shakmaty and
every score from reference.py; nothing comes from fisher. Run from this
directory:

    python3 -I draws.py games <artifacts>   # games.tsv from the recorded PGNs
    python3 -I draws.py verdicts            # verdicts.tsv from games.tsv
    python3 -I draws.py insufficient <probe>  # insufficient-material.tsv
    python3 -I draws.py sessions            # the sessions, root-scores.tsv
                                            # and reference.txt

<artifacts> is the directory `gh run download 45876884742 -R
fernandobandeira/fisher -D <artifacts>` fills, while GitHub keeps the
artifacts. games.tsv keeps the moves, so the other three commands need only
this directory. <probe> is the shakmaty-probe binary built from
shakmaty-probe/ (see README.md).

--evaluation=tables (fisher-b2e.2, 2026-12-05) is passed to reference.py: every
score then comes from PeSTO's evaluation where it came from material
(../piece-square-tables/README.md). It may stand anywhere among the
arguments. --evaluation=material, the default, changes nothing.
"""

import hashlib
import subprocess
import sys
from pathlib import Path

import chess
import chess.pgn

HERE = Path(__file__).resolve().parent
# python3 -I leaves this directory off the path; reference.py lives here.
sys.path.insert(0, str(HERE))
import reference  # noqa: E402
SOURCE = (
    "# Written by fisher-01c.1 on 2026-11-29 with draws.py on python-chess "
    f"{chess.__version__}.\n"
)

# The recorded games: Actions run 45876884742, conditions 3, d15ccc2
# (measured) against 8b9c254, 1,000,000 nodes per move. (artifact, index of
# the game in its games.pgn counting from 1, why it is here).
RECORDED = [
    ("series-range-01", 9, "opening 4, fisher-d15ccc2 Black: drawn when 26...Qb1 makes the third occurrence"),
    ("series-range-01", 13, "opening 7, fisher-d15ccc2 White: drawn by the third occurrence at a lead of 900"),
    ("series-range-01", 17, "opening 8, fisher-d15ccc2 White: drawn by the third occurrence at a lead of 1000"),
    ("series-range-01", 1, "a castling right tells two positions apart: the pieces and side to move of plies 18 and 19 occur a third time at plies 26 and 27, but Black lost its queenside castling right at ply 20, so neither is a third occurrence"),
    ("series-range-05", 72, "an en passant square in the FEN with no legal en passant capture: a third occurrence at ply 23 although the FEN fields differ"),
    ("series-range-02", 188, "ends in checkmate: no draw by rule anywhere"),
]

# Games written for cases no recorded game reaches: (id, start, moves, why).
WRITTEN = [
    (
        "written-en-passant",
        chess.STARTING_FEN,
        "e2e4 g8f6 e4e5 d7d5 g1f3 f6g8 f3g1 g8f6 b1c3 b8c6 c3b1 c6b8 "
        "g1h3 b8a6 h3g1 a6b8 b1a3 b8d7 a3b1 d7b8",
        "a legal en passant capture tells two positions apart: the pieces and "
        "side to move of ply 4 (exd6 legal) recur at plies 8, 12 and 16; ply 12 "
        "is not a third occurrence, ply 16 is",
    ),
    (
        "written-fifty-moves",
        "8/8/8/4k3/8/8/8/R3K3 w - - 94 60",
        "a1a2 e5e4 a2a3 e4e5 a3a4 e5e6 a4a5 e6e7",
        "the halfmove clock reaches 100 at ply 6 with legal moves left, then 101 and 102",
    ),
    (
        "written-fifty-moves-checkmate",
        "7k/8/5K2/8/8/8/8/R7 w - - 97 70",
        "f6g6 h8g8 a1a8",
        "the hundredth ply of the halfmove clock is checkmate: no draw by the fifty-move rule",
    ),
    (
        "written-insufficient-bishop",
        "8/8/8/8/8/2k5/2r5/1B2K3 w - - 0 1",
        "b1c2 c3c2 e1e2 c2c3",
        "a king and bishop against a king after ply 1, a king against a king after ply 2",
    ),
    (
        "written-insufficient-knight",
        "8/8/8/8/4k3/3N4/4n3/6NK w - - 0 1",
        "g1e2 e4d3 e2c3 d3c3 h1g2",
        "two knights against a king after ply 1 (not insufficient), a king and "
        "knight against a king after ply 2, a king against a king after ply 4",
    ),
    (
        "written-insufficient-bishops-one-color",
        "2b1k3/8/8/8/8/8/5n2/4KB2 w - - 0 1",
        "e1f2 c8h3 f1h3 e8e7",
        "bishops on light squares only, one each, after ply 1; a king and bishop "
        "against a king after ply 3",
    ),
]

# Chosen positions for insufficient material: (id, case, FEN, article 5.2.2's verdict).
CHOSEN = [
    ("king-king", "king against king", "8/8/4k3/8/8/3K4/8/8 w - - 0 1", "dead"),
    ("knight-white", "king and knight against king", "8/8/4k3/8/8/3K4/5N2/8 w - - 0 1", "dead"),
    ("knight-black", "king against king and knight", "8/1n6/4k3/8/8/3K4/8/8 b - - 0 1", "dead"),
    ("bishop-white", "king and bishop against king", "8/8/4k3/8/8/3K4/5B2/8 w - - 0 1", "dead"),
    ("bishop-black", "king against king and bishop", "6b1/8/4k3/8/8/3K4/8/8 b - - 0 1", "dead"),
    ("bishops-light-both", "bishops on light squares only, one each", "8/8/2b1k3/8/8/3K4/4B3/8 w - - 0 1", "dead"),
    ("bishops-dark-one", "bishops on dark squares only, two for White", "8/8/4k3/8/8/2BK4/8/4B3 w - - 0 1", "dead"),
    ("bishops-dark-both", "bishops on dark squares only, two for White and one for Black", "8/8/3bk3/8/8/2BK4/8/4B3 w - - 0 1", "dead"),
    ("bishops-both-colors-two-sides", "bishops on both colors, one each", "8/8/3bk3/8/8/3K4/4B3/8 w - - 0 1", "not dead"),
    ("bishops-both-colors-one-side", "bishops on both colors, both White's", "8/8/4k3/8/8/3K4/3BB3/8 w - - 0 1", "not dead"),
    ("knight-knight", "king and knight against king and knight", "8/8/2n1k3/8/8/3K4/5N2/8 w - - 0 1", "not dead"),
    ("two-knights", "two knights against a king", "8/8/4k3/8/8/3K4/4NN2/8 w - - 0 1", "not dead"),
    ("bishop-knight", "king and bishop against king and knight", "8/8/2n1k3/8/8/3K4/4B3/8 w - - 0 1", "not dead"),
    ("pawn-white", "a white pawn left", "8/8/4k3/8/8/3K4/4P3/8 w - - 0 1", "not dead"),
    ("pawn-black", "a black pawn left", "8/4p3/4k3/8/8/3K4/8/8 b - - 0 1", "not dead"),
    ("pawns-locked", "pawns locked and out of the kings' reach: dead, but left out by D120", "k7/8/p1p1p1p1/P1P1P1P1/8/8/8/K7 w - - 0 1", "dead"),
    ("rook", "king and rook against king", "8/8/4k3/8/8/3K4/8/7R w - - 0 1", "not dead"),
]

# The sessions: (file, title, start FEN, moves, MultiPV, depth, claim).
OPENING_4_START = "1nb1k1nr/1pp2pp1/4p2p/8/3p1P2/5N2/2qPPKPP/5BR1 b k - 1 22"
OPENING_4_MOVES = "c2b1 g1h1 b1a2 h1g1 a2b1 g1h1 b1a2 h1g1"
OPENING_4_ROOT = "1nb1k1nr/1pp2pp1/4p2p/8/3p1P2/5N2/q2PPKPP/5BR1 b k - 9 26"
SESSIONS = [
    ("opening-4-moves", OPENING_4_START, OPENING_4_MOVES, 36, 4),
    ("opening-4-fen", OPENING_4_ROOT, "", 36, 4),
    ("fifty-moves", "8/8/8/4k3/8/8/2r5/2R1K2Q w - - 99 80", "", 22, 3),
    ("insufficient-material", "8/8/8/4k3/8/2p5/3B4/4K3 w - - 0 1", "", 10, 2),
]
INFO = "< info depth {d} multipv {k} score {s} nodes {{nodes}} nps {{nps}} time {{time}} pv {pv}"

COMMON = """
Searched info spelling: fisher-r6y D41. MultiPV: D12, D13; one variation per
legal root move, so every root move is shown. Ties leave the moves open (D48);
a literal pv only where one root move holds the score and one variation
reaches it. {nodes} at every depth, as for MultiPV above 1 in uci/multipv/.
Scores: reference.py (plain minimax, fisher-2aj rules 1 to 7, with the draws of
D119 decided by python-chess 1.11.2), its output in reference.txt.
No position of this search's tree is a draw on one path and not on another
(reference.txt), so a remembered score (D117) cannot change a value here.
Produced by draws.py sessions; do not edit by hand.
"""

HEADERS = {
    "opening-4-moves": """
Staged by fisher-01c.1 on 2026-11-29 for fisher-01c.4 and fisher-01c.5.
Opening 4 of Actions run 45876884742 (games.tsv, range-01-game-9), fisher
Black, at the root before 26...Qb1, reached with the moves of the game.
The position after a2b1 occurs for the third time, counting the earlier
positions (python-chess board.is_repetition(3); FIDE Laws article 9.2.2, and
9.2.1 for the player about to make it): D119 scores it 0 at every depth, and
its variation ends there. Every other root move keeps its score from the FEN
alone (opening-4-fen.uci). a2d2 (26...Qxd2) is the capture after which no
claim exists. a2b1 is the one root move at cp 0, last at every depth, so
bestmove is not a2b1.
""" + COMMON,
    "opening-4-fen": """
Staged by fisher-01c.1 on 2026-11-29 for fisher-01c.4 and fisher-01c.5.
The same root as opening-4-moves.uci, loaded from its FEN alone, with no
earlier positions: nothing is a draw by rule within four plies, so every
score is the one fisher gives at 2e40154, the revision before the draw rules
(fisher-01c, claim 4; D122). fisher at 2e40154 printed exactly these
scores, and these principal variations where they are literal, on
2026-11-29 (README.md, The revision before). bestmove is open: at depth 4,
34 root moves tie at cp 1300, a2b1 among them. With the moves, a2b1 falls
to cp 0 and 33 remain tied (opening-4-moves.uci).
""" + COMMON,
    "fifty-moves": """
Staged by fisher-01c.1 on 2026-11-29 for fisher-01c.4 and fisher-01c.5.
White, a queen ahead, to move with the halfmove clock at 99. Every root move
but c1c2 is neither a capture nor a pawn move: it makes the clock 100 with
a legal move left and no checkmate (python-chess board.is_fifty_moves();
FIDE Laws articles 9.3.1 and 9.3.2), so D119 scores it 0 at every depth and
its variation ends there. c1c2 (Rxc2) is a capture, resets the clock
(article 9.3) and keeps the material.
""" + COMMON,
    "insufficient-material": """
Staged by fisher-01c.1 on 2026-11-29 for fisher-01c.4 and fisher-01c.5.
White to move with a bishop against a pawn. d2c3 (Bxc3) leaves a king and
bishop against a king: neither color can checkmate (python-chess
board.is_insufficient_material() and shakmaty 0.30.3 agree; FIDE Laws article
5.2.2; D120), so D119 scores it 0, at the horizon too (depth 1). Every other
root move keeps the pawn on the board. d2c3 is the one root move at cp 0 at
depths 1 and 2; at depth 3, e1e2 and e1d1 reach cp 0 as well, so the
session stops at depth 2.
""" + COMMON,
}


def recorded_games(artifacts):
    rows = []
    for artifact, index, why in RECORDED:
        path = Path(artifacts) / artifact / "games.pgn"
        digest = hashlib.sha256(path.read_bytes()).hexdigest()
        with path.open() as handle:
            for _ in range(index):
                game = chess.pgn.read_game(handle)
        moves = [m.uci() for m in game.mainline_moves()]
        measured = "White" if game.headers["White"].startswith("measured") else "Black"
        source = (
            f"run 45876884742 {artifact}/games.pgn (sha256 {digest[:16]}) game {index}, "
            f"Round {game.headers['Round']}, fisher-d15ccc2 {measured}, "
            f"Result {game.headers['Result']}"
        )
        rows.append((f"{artifact.removeprefix('series-')}-game-{index}", game.headers["FEN"], moves, source, why))
    return rows


def command_games(artifacts):
    rows = recorded_games(artifacts)
    rows += [(gid, start, moves.split(), "written for this staging", why) for gid, start, moves, why in WRITTEN]
    lines = [
        "# Games for the draw verdicts: one game per data line, fields split at tabs:",
        "# id, start FEN, moves in UCI order separated by spaces, source, why it is here.",
        SOURCE.rstrip("\n"),
    ]
    for gid, start, moves, source, why in rows:
        board = chess.Board(start)
        for text in moves:
            move = chess.Move.from_uci(text)
            assert move in board.legal_moves, (gid, text)
            board.push(move)
        lines.append("\t".join([gid, start, " ".join(moves), source, why]))
    (HERE / "games.tsv").write_text("\n".join(lines) + "\n")


def read_games():
    for line in (HERE / "games.tsv").read_text().splitlines():
        if line and not line.startswith("#"):
            gid, start, moves, _, _ = line.split("\t")
            yield gid, start, moves.split()


def verdict_row(gid, ply, move, board):
    flags = [
        board.is_repetition(3),
        board.is_fifty_moves(),
        board.is_checkmate(),
        board.is_insufficient_material(),
    ]
    fen = board.fen(en_passant="fen")
    return "\t".join([gid, str(ply), move, fen] + ["yes" if f else "no" for f in flags])


def command_verdicts():
    lines = [
        "# Draw verdicts for every position of every game in games.tsv, ply 0 being",
        "# the start. Fields split at tabs: game id, ply, the move that reached the",
        "# position (- at ply 0), its FEN (en passant square written after every",
        "# two-square pawn move), then python-chess's answer, yes or no, to:",
        "# board.is_repetition(3), board.is_fifty_moves() (halfmove clock of 100 or",
        "# more with a legal move left), board.is_checkmate() and",
        "# board.is_insufficient_material().",
        SOURCE.rstrip("\n"),
    ]
    for gid, start, moves in read_games():
        board = chess.Board(start)
        lines.append(verdict_row(gid, 0, "-", board))
        for ply, text in enumerate(moves, 1):
            board.push(chess.Move.from_uci(text))
            lines.append(verdict_row(gid, ply, text, board))
    (HERE / "verdicts.tsv").write_text("\n".join(lines) + "\n")


def command_insufficient(probe):
    fens = [fen for _, _, fen, _ in CHOSEN]
    expected_false = {"pawns-locked"}
    for fen in fens:
        assert chess.Board(fen).is_valid(), fen
    out = subprocess.run([probe], input="\n".join(fens) + "\n", capture_output=True, text=True, check=True)
    shakmaty = dict(line.split("\t") for line in out.stdout.splitlines())
    lines = [
        "# Chosen positions for insufficient material (fisher-r6y D120). Fields split",
        "# at tabs: id, case, FEN, python-chess board.is_insufficient_material(),",
        "# shakmaty 0.30.3 Position::is_insufficient_material() through",
        "# shakmaty-probe/, and the verdict of FIDE Laws article 5.2.2: dead when no",
        "# series of legal moves can checkmate, not dead otherwise. The libraries",
        "# answer true exactly on the dead rows except pawns-locked, which D120 leaves",
        "# out: there fisher's expected answer is shakmaty's, false.",
        SOURCE.rstrip("\n"),
    ]
    for cid, case, fen, laws in CHOSEN:
        ours = "true" if chess.Board(fen).is_insufficient_material() else "false"
        theirs = shakmaty[fen]
        if ours != theirs:
            raise SystemExit(f"python-chess and shakmaty disagree on {fen}: stop and settle it by the laws")
        if (ours == "true") != (laws == "dead" and cid not in expected_false):
            raise SystemExit(f"{cid}: the libraries and the laws differ outside D120's exclusion")
        lines.append("\t".join([cid, case, fen, ours, theirs, laws]))
    (HERE / "insufficient-material.tsv").write_text("\n".join(lines) + "\n")


def tree_verdicts(board, remaining, seen):
    """Every position in the tree below a root: key -> set of draw verdicts.

    A remembered score is reused on the position hash alone (D117); the
    staged values hold with the table in use only if no position of the
    tree is a draw by rule on one path and not on another.
    """
    for move in list(board.legal_moves):
        board.push(move)
        drawn = reference.draw_by_rule(board)
        # python-chess's own sameness: pieces, side to move, castling rights
        # and the square of a legal en passant capture (article 9.2.3).
        seen.setdefault(board._transposition_key(), set()).add(drawn)
        if not drawn and remaining > 1:
            tree_verdicts(board, remaining - 1, seen)
        board.pop()


def literal_slots(results):
    """Per slot: (score, literal variation or "{pv}")."""
    slots = []
    for score, move, unique in results:
        tied = sum(1 for s, _, _ in results if s == score) > 1
        pv = " ".join(m.uci() for m in unique) if unique and not tied else "{pv}"
        slots.append((score, pv, move))
    return slots


def command_sessions():
    scores = [
        "# Every root move's exact score from reference.py, for a search test given",
        "# the earlier positions. Fields split at tabs: session, start FEN, moves",
        "# (the earlier positions; - for none), depth, root move, score as UCI writes",
        "# it, and the principal variation when exactly one reaches the score ({pv}",
        "# otherwise).",
        SOURCE.rstrip("\n"),
    ]
    if reference.EVALUATION == "tables":
        # fisher-b2e.3: say how a table scored by the tables was written.
        scores.append("# Restaged by fisher-b2e.3 on 2026-12-05 with draws.py sessions --evaluation=tables "
                      "(PeSTO's tables, ../piece-square-tables/README.md).")
    text = []
    for name, start, moves, multipv, depth in SESSIONS:
        board = reference.board_after(start, moves.split())
        assert board.legal_moves.count() == multipv, (name, board.legal_moves.count())
        seen = {}
        tree_verdicts(board, depth, seen)
        mixed = sum(1 for verdicts in seen.values() if len(verdicts) > 1)
        text.append(f"session {name}\nstart {start}\nmoves {moves or '(none)'}\nroot {board.fen()}")
        text.append(f"legal root moves {multipv}; positions in the tree to depth {depth}: {len(seen)}; drawn on one path and not another: {mixed}")
        session = [f"> setoption name MultiPV value {multipv}"]
        session.append(f"> position fen {start}" + (f" moves {moves}" if moves else ""))
        session.append(f"> go depth {depth}")
        best = None
        for d in range(1, depth + 1):
            results = reference.root_scores(board, d)
            text.append(f"depth {d}")
            for k, (score, pv, move) in enumerate(literal_slots(results), 1):
                session.append(INFO.format(d=d, k=k, s=reference.uci_score(score), pv=pv))
                full = " ".join(m.uci() for m in results[k - 1][2]) if results[k - 1][2] else "{pv}"
                text.append(f"    {k:2} {move.uci()} {reference.uci_score(score)} pv {full}")
                scores.append("\t".join([name, start, moves or "-", str(d), move.uci(), reference.uci_score(score), full]))
            top = [m for s, m, _ in results if s == results[0][0]]
            best = top[0].uci() if len(top) == 1 else "{legal}"
        session.append(f"< bestmove {best}")
        session += ["> quit", "! exit"]
        corner = reference.CHECKMATE_AT_CLOCK_100[0]
        text.append(f"checkmated at a halfmove clock of 100 or more: {corner} nodes\n")
        assert corner == 0 and mixed == 0, name
        header = "".join(f"# {line}\n" if line else "#\n" for line in HEADERS[name].strip("\n").split("\n"))
        (HERE / f"{name}.uci").write_text(header + "\n" + "\n".join(session) + "\n")
    (HERE / "root-scores.tsv").write_text("\n".join(scores) + "\n")
    (HERE / "reference.txt").write_text(
        "# reference.py's output for every session, written by draws.py sessions.\n"
        + SOURCE + "\n" + "\n".join(text)
    )


def main():
    sys.argv[1:] = reference.evaluation_switch(sys.argv[1:])
    command = sys.argv[1]
    if command == "games":
        command_games(sys.argv[2])
    elif command == "verdicts":
        command_verdicts()
    elif command == "insufficient":
        command_insufficient(sys.argv[2])
    elif command == "sessions":
        command_sessions()
    else:
        raise SystemExit(__doc__)


if __name__ == "__main__":
    main()
