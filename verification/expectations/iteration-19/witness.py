"""A second derivation of questions.tsv, moves.tsv, below-null.tsv and
origin.tsv, written apart from model.py. It imports nothing of this directory.

    python3 -I -B witness.py STOCKFISH     # exit 1 at the first disagreement

- Legal moves, their number and whether a move gives check come from Stockfish.
- Pieces, captures, promotions, the piece count and the side to move are read
  from the FEN's text.
- Which move is reduced follows from the rule as the ticket words it.
- Whether an attempt reaches beta comes from ../halfmove-clock-reuse/reference.py,
  a plain minimax that prunes, remembers and reduces nothing. It is asked where
  nothing in the selective search can depart from it: an attempt with less than
  3 remaining, with no score remembered at the reply or one move past it.
"""

from pathlib import Path
import subprocess
import sys

import chess

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "halfmove-clock-reuse"))
import reference  # noqa: E402

EXACT = reference.REFERENCE


def rows(name):
    lines = [line for line in (HERE / name).read_text(encoding="utf-8").splitlines() if line and line[0] != "#"]
    names = lines[0].split("\t")
    return [dict(zip(names, line.split("\t"), strict=True)) for line in lines[1:]]


class Engine:
    """Stockfish as a list of legal moves and a test for check."""

    def __init__(self, path):
        self.process = subprocess.Popen([path], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True)
        self.known = {}

    def ask(self, *lines, until):
        self.process.stdin.write("".join(line + "\n" for line in lines))
        self.process.stdin.flush()
        heard = []
        while not heard or not heard[-1].startswith(until):
            heard.append(self.process.stdout.readline().strip())
        return heard

    def position(self, fen, moves=()):
        """(legal moves, whether the side to move is in check)."""
        asked = fen, tuple(moves)
        if asked not in self.known:
            place = f"position fen {fen}" + (" moves " + " ".join(moves) if moves else "")
            check = self.ask(place, "d", until="Checkers:")[-1].removeprefix("Checkers:").strip()
            found = self.ask("go perft 1", until="Nodes searched")
            legal = [line.split(":")[0] for line in found if line.count(":") == 1 and line.split(":")[0][1:2].isdigit()]
            self.known[asked] = legal, bool(check)
        return self.known[asked]


def squares(fen):
    """square -> piece letter, from the text."""
    found = {}
    for rank, row in zip("87654321", fen.split()[0].split("/"), strict=True):
        file = 0
        for letter in row:
            if letter.isdigit():
                file += int(letter)
            else:
                found["abcdefgh"[file] + rank] = letter
                file += 1
    return found


def fail(row, what):
    sys.exit(f"{row['id']}: {what}")


def position_allows(question, in_check):
    """The conditions on a position, from the ticket's words."""
    pieces = squares(question["fen"])
    mine = str.isupper if question["fen"].split()[1] == "w" else str.islower
    alpha, beta = int(question["alpha"]), int(question["beta"])
    return (question["selective-search"] == "on" and int(question["ply"]) >= 1
            and question["below-a-null-move"] == "no" and not in_check and len(pieces) >= 8
            and any(mine(letter) and letter.lower() in "nbrq" for letter in pieces.values())
            and int(question["remaining"]) >= 3 and beta - alpha == 1 and -12_751 <= beta <= 12_751)


def move_allows(question, place, move, gives_check):
    """The conditions on a move."""
    pieces, passant = squares(question["fen"]), question["fen"].split()[3]
    source, target = move[:2], move[2:4]
    captures = target in pieces or (pieces[source].lower() == "p" and target == passant)
    entries = question["table-entries"].split("; ")
    remembered = [entry.split()[4] for entry in entries if entry.startswith("the question remaining")]
    previous, killers = question["previous-variation"].split()[:1], question["killer-moves"].split()
    return (place >= 4 and not captures and len(move) == 4 and not gives_check
            and move not in remembered + previous + killers)


def ordered(question, played):
    """What the order has to respect without knowing any exchange value: the
    remembered moves first, killer moves before history, history by its values,
    and legal order inside history's ties and the other quiet moves."""
    rank = {"table": 0, "previous": 1, "winning-capture": 2, "equal-capture": 3, "queening": 4, "killer": 5,
            "older-killer": 6, "history": 7, "quiet": 8, "losing-capture": 9}
    ranks = [rank[row["group"]] for row in played]
    if ranks != sorted(ranks):
        fail(question, "a group is out of order")
    for group in ("history", "quiet"):
        chosen = [row for row in played if row["group"] == group]
        values = dict(entry.split() for entry in question["history"].split(", ")) if question["history"] != "-" else {}
        keys = [(-int(values.get(row["move"], 0)), int(row["legal-place"])) for row in chosen]
        # Earlier questions with the same memory write history the row does not show.
        if question["asked-first"] == "-" and keys != sorted(keys):
            fail(question, f"the {group} moves are out of order")


def relation(score, beta):
    return "below" if score < beta else "equal" if score == beta else "above"


def judged(row, attempts, beta):
    """Whether the attempts are the ones the first one's result asks for."""
    first, band = row["first-to-beta"], row["first-band"]
    again = first in ("equal", "above") or band != "none" or row["first-origin"] == "tablebase"
    if len(attempts) != 1 + again:
        fail(row, f"{row['move']}: {len(attempts)} attempts after {first}, {band}, {row['first-origin']}")
    if row["retried-for"].split("+").count("at-least-beta") != (first in ("equal", "above")):
        fail(row, f"{row['move']}: beta is not among the reasons as it should be")


def compared(question, row, attempts):
    """An attempt's relation to beta against the plain minimax."""
    count = 0
    if question["moves-played"] != "-" or question["asked-first"] != "-" or question["tables"] != "none":
        return 0
    if int(question["fen"].split()[4]) + int(question["remaining"]) >= 100:
        return 0
    entries = [entry.split(" remaining ")[0] for entry in question["table-entries"].split("; ")]
    if any(entry.startswith(f"after {row['move']} ") for entry in entries):
        return 0  # A score one move past the reply can serve either attempt.
    seeded = f"after {row['move']}" in entries
    for turn, (attempt, column) in enumerate(zip(attempts, ("first-to-beta", "second-to-beta"))):
        remaining = int(attempt.split()[1])
        if remaining >= 3 or (seeded and turn == 0):
            continue
        board = chess.Board(question["fen"])
        board.push_uci(row["move"])
        score = -EXACT.negamax(board, remaining, int(question["ply"]) + 1)[0]
        beta = int(question["beta"])
        # The search keeps a score or a bound on the same side of beta, never its distance.
        if (score >= beta) != (row[column] in ("equal", "above")):
            fail(question, f"{row['move']} at {remaining}: {score} against {beta}, not {row[column]}")
        count += 1
    return count


def main():
    engine = Engine(sys.argv[1])
    played = {}
    for row in rows("moves.tsv"):
        played.setdefault(row["id"], []).append(row)
    checked = reduced = scored = 0
    for question in rows("questions.tsv"):
        fen = question["fen"]
        if question["moves-played"] != "-":
            fen = question["start"]
        line = question["moves-played"].split() if question["moves-played"] != "-" else []
        legal, in_check = engine.position(fen, line)
        found = played.get(question["id"], [])
        if len(squares(question["fen"])) != int(question["pieces"]):
            fail(question, "the piece count")
        if not set(row["move"] for row in found) <= set(legal) or len(found) > len(legal):
            fail(question, "a move is not legal")
        if len({row["move"] for row in found}) != len(found) or [int(row["place"]) for row in found] != list(
                range(1, len(found) + 1)):
            fail(question, "the places are not counted over every move")
        allowed = position_allows(question, in_check)
        ordered(question, found)
        for row in found:
            gives_check = engine.position(fen, (*line, row["move"]))[1]
            expected = allowed and move_allows(question, int(row["place"]), row["move"], gives_check)
            if (row["reduced"] == "yes") != expected:
                fail(question, f"{row['move']} at place {row['place']}: reduced {row['reduced']}")
            attempts = row["attempts"].split(" then ") if row["attempts"] != "-" else []
            if expected and not (row["drawn"] != "-" and not attempts):
                remaining = int(question["remaining"])
                wanted = [f"shorter {remaining - 2}", f"full {remaining - 1}"][:len(attempts)]
                low, high = -int(question["beta"]), -int(question["alpha"])
                if attempts != wanted or row["window"] != f"{low}..{high}":
                    fail(question, f"{row['move']}: {attempts} in {row['window']}")
                judged(row, attempts, int(question["beta"]))
                scored += compared(question, row, attempts)
                reduced += 1
            checked += 1
    kept = 0
    for row in rows("below-null.tsv"):
        low, high = map(int, row["window"].split(".."))
        asked = row | {"alpha": str(-high), "beta": str(-low), "selective-search": "on", "below-a-null-move": "no",
                       "table-entries": "-", "previous-variation": "-", "killer-moves": "-"}
        legal, in_check = engine.position(row["fen"])
        gives_check = engine.position(row["fen"], (row["move"],))[1]
        if row["move"] not in legal or not position_allows(asked, in_check) or not move_allows(
                asked, int(row["place"]), row["move"], gives_check):
            fail(row, f"{row['move']} at place {row['place']}: more than the null move above it forbids a reduction")
        if row["attempts"] != f"only {int(row['remaining']) - 1}":
            fail(row, f"{row['move']} at place {row['place']}: {row['attempts']} below a null move")
        kept += 1
    seen = 0
    for row in rows("origin.tsv"):
        board = chess.Board(row["start"])
        board.push_uci(row["previous-move"])
        if board.fen() != row["fen"]:
            fail(row, "the previous move does not reach the question")
        moves = row["line"].split()
        for place, move in enumerate(moves):
            captures = move[2:4] in squares(board.fen())
            if move not in engine.position(board.fen())[0] or captures != (place > 0):
                fail(row, f"{move} is not legal, or not a quiet move and three captures")
            board.push_uci(move)
        if board.fen() != row["table-position"] or len(squares(board.fen())) != 5 or board.halfmove_clock:
            fail(row, "the line does not end in five pieces with a clock of 0")
        seen += 1
    print(f"{len(rows('questions.tsv'))} questions, {checked} moves, {reduced} reduced, "
          f"{scored} attempts against the plain minimax, {kept} moves below a null move, "
          f"{seen} origin rows: all agree")


if __name__ == "__main__":
    main()
