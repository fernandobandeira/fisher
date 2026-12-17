"""Walk the eleven cases again without python-chess and compare every line.

Written on 2026-12-17 for fisher-d4k.1.2 by the author of derive.py. It
imports only the standard library and shares no code with derive.py: the
board, the legal moves, check, the draws and the exchange value below are its
own, written from the rules of chess and from D119, D121, D190, D196 and
D198. Nothing of fisher runs.

    python3 -I -B verification/expectations/past-the-horizon/node-check/iteration-17/cross-check.py

It first works out the captures staged by fisher-qda.1 and the moves of its
four positions, and fails if one differs. A path given as an argument is read
in place of this directory, to compare a copy.
"""

import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
PARENT = HERE.parent
EXCHANGES = HERE.parents[2] / "static-exchange-evaluation"

WORTH = {"p": 100, "n": 300, "b": 300, "r": 500, "q": 900}
STRAIGHT = ((0, 1), (1, 0), (0, -1), (-1, 0))
DIAGONAL = ((1, 1), (1, -1), (-1, -1), (-1, 1))
LEAPS = ((1, 2), (2, 1), (2, -1), (1, -2), (-1, -2), (-2, -1), (-2, 1), (-1, 2))
LINES = {"b": DIAGONAL, "r": STRAIGHT, "q": STRAIGHT + DIAGONAL}


def name(square):
    return "abcdefgh"[square[0]] + str(square[1] + 1)


def square(text):
    return "abcdefgh".index(text[0]), int(text[1]) - 1


class Position:
    """Pieces by (file, rank), upper case for White, as in a FEN."""

    def __init__(self, pieces, white, passed, clock):
        self.pieces, self.white, self.passed, self.clock = pieces, white, passed, clock

    @classmethod
    def read(cls, fen):
        placement, color, _, passed, clock, _ = fen.split()
        pieces = {}
        for rank, line in zip(range(7, -1, -1), placement.split("/")):
            file = 0
            for letter in line:
                if letter.isdigit():
                    file += int(letter)
                else:
                    pieces[file, rank] = letter
                    file += 1
            assert file == 8, fen
        return cls(pieces, color == "w", None if passed == "-" else square(passed), int(clock))

    def mine(self, at, white):
        return at in self.pieces and self.pieces[at].isupper() == white

    def attacked(self, target, by_white):
        """Whether a piece of the color attacks the square."""
        file, rank = target
        behind = -1 if by_white else 1

        def holds(at, letters):
            return self.mine(at, by_white) and self.pieces[at].lower() in letters

        if any(holds((file + side, rank + behind), "p") for side in (-1, 1)):
            return True
        if any(holds((file + f, rank + r), "n") for f, r in LEAPS):
            return True
        if any(holds((file + f, rank + r), "k") for f, r in STRAIGHT + DIAGONAL):
            return True
        for lines, letters in ((STRAIGHT, "rq"), (DIAGONAL, "bq")):
            for f, r in lines:
                at = file + f, rank + r
                while 0 <= at[0] < 8 and 0 <= at[1] < 8 and at not in self.pieces:
                    at = at[0] + f, at[1] + r
                if holds(at, letters):
                    return True
        return False

    def check(self, white=None):
        white = self.white if white is None else white
        king = next(at for at, piece in self.pieces.items() if piece == ("K" if white else "k"))
        return self.attacked(king, not white)

    def reached(self, origin, kind):
        """Where a piece may go before its king's safety is asked. Castling is
        left out: no case has the right to it, and it takes nothing."""
        file, rank = origin
        if kind == "p":
            step = 1 if self.white else -1
            ahead = file, rank + step
            if ahead not in self.pieces:
                yield ahead
                if rank == (1 if self.white else 6) and (file, rank + 2 * step) not in self.pieces:
                    yield file, rank + 2 * step
            for side in (-1, 1):
                at = file + side, rank + step
                if self.mine(at, not self.white) or at == self.passed:
                    yield at
        elif kind in LINES:
            for f, r in LINES[kind]:
                at = file + f, rank + r
                while 0 <= at[0] < 8 and 0 <= at[1] < 8:
                    yield at
                    if at in self.pieces:
                        break
                    at = at[0] + f, at[1] + r
        else:
            for f, r in LEAPS if kind == "n" else STRAIGHT + DIAGONAL:
                yield file + f, rank + r

    def legal(self):
        """Every legal move: (origin, destination, piece promoted to or '')."""
        moves = []
        for origin in [at for at in self.pieces if self.mine(at, self.white)]:
            kind = self.pieces[origin].lower()
            for to in self.reached(origin, kind):
                if not (0 <= to[0] < 8 and 0 <= to[1] < 8) or self.mine(to, self.white):
                    continue
                if not self.after((origin, to, "")).check(self.white):
                    last = kind == "p" and to[1] in (0, 7)
                    moves += [(origin, to, piece) for piece in ("qrbn" if last else [""])]
        return moves

    def takes(self, move):
        """The letter of the piece the move takes, or ''."""
        origin, to, _ = move
        if to in self.pieces:
            return self.pieces[to].lower()
        return "p" if self.pieces[origin].lower() == "p" and origin[0] != to[0] else ""

    def after(self, move):
        origin, to, promoted = move
        taken, pieces = self.takes(move), dict(self.pieces)
        piece = pieces.pop(origin)
        if taken and to not in pieces:
            del pieces[to[0], origin[1]]
        pieces[to] = piece if not promoted else promoted.upper() if self.white else promoted
        pawn = piece.lower() == "p"
        passed = (to[0], (to[1] + origin[1]) // 2) if pawn and abs(to[1] - origin[1]) == 2 else None
        return Position(pieces, not self.white, passed, 0 if taken or pawn else self.clock + 1)

    def same(self):
        """What a repetition compares. No case has a castling right, and the en
        passant square counts only when a legal capture uses it."""
        passed = self.passed if any(
            self.takes(move) and move[1] == self.passed and self.passed not in self.pieces
            for move in (self.legal() if self.passed else [])) else None
        return frozenset(self.pieces.items()), self.white, passed

    def too_little_material(self):
        """D120: kings with at most one bishop or knight, or with bishops that
        all stand on squares of one color."""
        rest = [(piece.lower(), sum(at) % 2) for at, piece in self.pieces.items()
                if piece.lower() != "k"]
        if any(kind in "pqr" for kind, _ in rest):
            return False
        return len(rest) < 2 or (all(kind == "b" for kind, _ in rest)
                                 and len({color for _, color in rest}) == 1)


def uci(move):
    return name(move[0]) + name(move[1]) + move[2]


def exchange(position, move):
    """D196. What the capture wins or loses on its square, as the capture's
    gain less what the other color then makes there, which may be nothing."""
    origin, to, promoted = move
    gain = WORTH[position.takes(move)] + (WORTH[promoted] - WORTH["p"] if promoted else 0)
    after = position.after(move)
    best = None
    for reply in after.legal():
        if reply[1] != to or reply[2] not in ("", "q"):
            continue
        kind = after.pieces[reply[0]].lower()
        # The king last, then the origin nearest a1 along the first rank.
        rank = WORTH.get(kind, 10 ** 6), reply[0][1], reply[0][0]
        if best is None or rank < best[0]:
            best = rank, reply
    return gain - max(0, exchange(after, best[1])) if best else gain


def in_the_tree(position, inside_the_depth):
    """The moves played, and what is said when there are none."""
    legal = position.legal()
    if not legal:
        return [], "checkmate" if position.check() else "stalemate"
    if inside_the_depth or position.check():
        return legal, None
    captures = [move for move in legal if position.takes(move)]
    played = [move for move in captures if exchange(position, move) >= 0]
    played += [move for move in legal if move[2] == "q" and not position.takes(move)]
    return played, "every-capture-loses" if captures else "only-quiet-moves"


def drawn(line, root):
    """The draw at the newest position of the line, or None (D119, D121)."""
    position, places = line[-1], [entry.same() for entry in line]
    if places.count(places[-1]) > 2:
        return "third-occurrence"
    if position.clock > 99 and (position.legal() or not position.check()):
        return "halfmove-clock"
    if position.too_little_material():
        return "insufficient-material"
    return "second-occurrence" if places[-1] in places[root + 1:-1] else None


def walk(line, root, depth):
    """Every variation of the case and what is played below it, the number of
    positions reached, and each variation that ends in a capture left out."""
    found, places, left_out, waiting = {}, set(), [], [(line, "")]
    while waiting:
        line, prefix = waiting.pop()
        stop = drawn(line, root) if prefix else None
        moves = []
        if stop is None:
            moves, stop = in_the_tree(line[-1], len(line) - 1 - root < depth)
            left_out += [f"{prefix} {uci(move)}"[1:] for move in line[-1].legal()
                         if line[-1].takes(move) and move not in moves]
        if prefix:
            assert prefix[1:] not in found
            found[prefix[1:]] = "moves" if moves else stop
            places.add(line[-1].same())
        waiting += [(line + [line[-1].after(move)], f"{prefix} {uci(move)}") for move in moves]
    return found, len(places), left_out


def rows(path):
    return [line.split("\t") for line in path.read_text().splitlines()
            if line and not line.startswith("#")]


def played(position, moves):
    for text in moves:
        move = next((move for move in position.legal() if uci(move) == text), None)
        assert move, f"{text} is not legal"
        position = position.after(move)
    return position


def check_exchanges():
    """Every capture staged by fisher-qda.1 has its value by the rule above."""
    staged = [(fen, "", capture, value) for table in ("chosen.tsv", "published.tsv")
              for _, fen, capture, value, *_ in rows(EXCHANGES / table)]
    for fields in rows(EXCHANGES / "alone.tsv"):
        _, fen, _, before, capture, value = fields[:6]
        staged.append((fen, before, capture, value))
    for fields in rows(EXCHANGES / "eligible.tsv"):
        _, fen, _, before, _, capture, _, value = fields[:8]
        if value != "-":
            staged.append((fen, before, capture, value))
    for fen, before, capture, value in staged:
        position = played(Position.read(fen), [] if before in ("", "-") else before.split())
        move = next(move for move in position.legal() if uci(move) == capture)
        assert exchange(position, move) == int(value), (fen, capture)
    print(f"same\t{len(staged)} staged exchange values")


def check_sites():
    """The four positions of eligible.tsv, where fisher-qda.1 lists every move
    tried before D198. No case has a losing capture inside the depth, or one
    beside a move that stays, and these positions do."""
    sites = {}
    for site, fen, depth, before, _, move, worth, *_ in rows(EXCHANGES / "eligible.tsv"):
        sites.setdefault((site, fen, int(depth), before), {})[move] = worth
    for (site, fen, depth, before), listed in sites.items():
        moves = before.split()
        position = played(Position.read(fen), moves)
        stay = {move for move, worth in listed.items()
                if worth != "losing" or site != "quiescence-search"}
        tried, _ = in_the_tree(position, len(moves) < depth)
        assert "losing" in listed.values() and {uci(move) for move in tried} == stay, site
    print(f"same\t{len(sites)} positions with a losing capture and other moves")


LOSES, QUIET = "a-losing-capture-past-the-horizon", "a-quiet-move-past-the-horizon"
EQUAL, IN_CHECK, WINS = "an-equal-capture", "every-legal-move-in-check", "a-winning-capture"

# The families of README.md: how the name of a group begins, and why the
# capture it keeps is played.
FAMILIES = {"queen-takes-a-defended-rook": EQUAL, "queen-takes-the-bishop-on-b2-": IN_CHECK,
            "queen-takes-the-bishop-on-c1-": WINS}


def last_move(fen, depth, variation):
    """The position before the last move of the variation, that move, the
    letter of the piece it takes, its exchange value, and why it is played or
    left out there."""
    *before, last = variation.split()
    position = played(Position.read(fen), before)
    move = next((move for move in position.legal() if uci(move) == last), None)
    assert move, f"{variation}: {last} is not legal"
    takes = position.takes(move)
    worth = exchange(position, move) if takes else None
    if len(before) < depth:
        why = "inside-the-depth"
    elif position.check():
        why = IN_CHECK
    elif takes:
        why = LOSES if worth < 0 else WINS if worth else EQUAL
    else:
        why = "a-queen-promotion" if move[2] == "q" else QUIET
    return position, move, takes, worth, why


def king(position, white):
    return next(at for at, piece in position.pieces.items() if piece == ("K" if white else "k"))


def family(position, move, why):
    """The name of the group of a losing capture whose kept capture is played
    for this reason, and the one square the two positions may differ in: that
    of the piece that takes, of the king of the color that takes, or of the
    other king."""
    to, white = name(move[1]), position.white
    ours, theirs = king(position, white), king(position, not white)
    return {
        EQUAL: ("queen-takes-a-defended-rook", move[0], None),
        IN_CHECK: (f"queen-takes-the-bishop-on-{to}-king-on-{name(ours)}", ours, white),
        WINS: (f"queen-takes-the-bishop-on-{to}-kings-on-{name(theirs)}-and-{name(ours)}",
               theirs, not white),
    }.get(why, (None, None, None))


def group_faults(group, lines, fen, depth, found):
    """What is wrong with one group: its three lines, then what ties them."""
    if [(line[2], line[5]) for line in lines] != [
            ("left-out", LOSES), ("left-out", QUIET),
            ("played", next((why for start, why in FAMILIES.items() if group.startswith(start)), None))]:
        return ["not one losing capture, one quiet move and the played capture of its family"]
    faults, judged = [], []
    for _, _, verdict, variation, value, why, below in lines:
        try:
            judged.append(last_move(fen, depth, variation))
        except AssertionError as error:
            return [str(error)]
        worth, reason = judged[-1][3:]
        stated = "-" if worth is None else str(worth), reason, found.get(variation, "-")
        if stated != (value, why, below) or (verdict == "played") != (variation in found):
            faults.append(f"{variation}: worked out {', '.join(stated)}")
    losing, quiet, kept = [line[3].split() for line in lines]
    (position, move, takes, worth, _), _, (other, again, same, kept_worth, why) = judged
    if losing[:-1] != quiet[:-1] or found.get(" ".join(losing[:-1])) != "every-capture-loses":
        faults.append("the two variations left out do not leave one position where every capture loses")

    # The same capture, after one other move before it.
    if (len(losing) != len(kept) or sum(a != b for a, b in zip(losing, kept)) != 1
            or (again, same) != (move, takes)):
        faults.append("the played capture is not the losing one after one other move")
    # That move changes one thing: what the family says.
    stated_name, square_here, whose_king = family(position, move, why)
    square_there = square_here if whose_king is None else king(other, whose_king)
    here, there = dict(position.pieces), dict(other.pieces)
    piece, instead = here.pop(square_here, ""), there.pop(square_there, "")
    if why == EQUAL:
        related = (piece.lower(), instead.lower(), takes, kept_worth) == ("q", "r", "r", 0)
    else:
        related = (square_here != square_there and piece == instead and takes == "b"
                   and position.pieces[move[0]].lower() == "q"
                   # In check the loss is the same. Otherwise nothing takes back.
                   and kept_worth == (worth if why == IN_CHECK else WORTH[takes]))
    if not related or here != there or position.white != other.white:
        faults.append("the two captures differ in more or other than their family says")
    if group != stated_name:
        faults.append(f"its variations are those of {stated_name}")
    return faults


def check_groups(successor, found, left_out):
    """losing-captures.tsv: each group whole, one for each capture the walk
    left out, and one for each position where every capture loses."""
    starts = {case: (fen, int(depth)) for case, fen, _, depth, *_ in rows(PARENT / "cases.tsv")}
    groups = {}
    for line in rows(successor / "losing-captures.tsv"):
        groups.setdefault((line[0], line[1]), []).append(line)
    wrong = [f"losing-captures.tsv {group}: {fault}" for (group, case), lines in groups.items()
             for fault in group_faults(group, lines, *starts[case], found[case])]
    covered = sorted((line[1], line[3]) for lines in groups.values() for line in lines
                     if line[5] == LOSES)
    if covered != sorted((case, variation) for case in left_out for variation in left_out[case]):
        wrong.append("losing-captures.tsv: not one group for each capture the walk leaves out")
    if sorted((case, variation.rsplit(" ", 1)[0]) for case, variation in covered) != sorted(
            (case, variation) for case, below in found.items()
            for variation, value in below.items() if value == "every-capture-loses"):
        wrong.append("losing-captures.tsv: not one group for each position where every capture loses")
    return wrong


def main():
    successor = Path(sys.argv[1]).resolve() if sys.argv[1:] else HERE
    check_exchanges()
    check_sites()
    places = {path: where for path, where, _ in rows(successor / "files.tsv")}
    counts = {row[0]: row for row in rows(successor / "cases.tsv")}
    wrong, found, left_out = [], {}, {}
    for case, fen, earlier, depth, *_ in rows(PARENT / "cases.tsv"):
        assert fen.split()[2] == "-", fen
        line = [Position.read(fen)]
        for move in [] if earlier == "-" else earlier.split():
            line.append(played(line[-1], [move]))
        found[case], different, left_out[case] = walk(line, len(line) - 1, int(depth))
        path = f"variations/{case}.tsv"
        staged = dict(rows((PARENT if places[path] == "retained" else successor) / path))
        faults = sorted(v for v in set(staged) | set(found[case])
                        if staged.get(v) != found[case].get(v))
        lengths = [len(variation.split()) for variation in found[case]]
        tally = dict(pair.split("=") for pair in counts[case][8].split())
        below = list(found[case].values())
        agreed = counts[case][:8] == [
            case, fen, earlier, depth, str(len(lengths)), str(max(lengths)),
            " ".join(str(lengths.count(ply)) for ply in range(1, max(lengths) + 1)), str(different),
        ] and tally == {value: str(below.count(value)) for value in set(below)}
        if faults:
            first = faults[0]
            wrong.append(f"{case}: {len(faults)} variations differ, first {first}: staged"
                         f" {staged.get(first)}, walked {found[case].get(first)}")
        if not agreed:
            wrong.append(f"{case}: cases.tsv differs")
        print(f"{'same' if agreed and not faults else 'DIFFERS'}\t{case}\t{len(lengths)} variations,"
              f" deepest ply {max(lengths)}, {places[path]}")
    wrong += check_groups(successor, found, left_out)
    if wrong:
        raise SystemExit("\n".join(wrong))
    print(f"same\t{sum(map(len, left_out.values()))} groups of losing-captures.tsv")


if __name__ == "__main__":
    main()
