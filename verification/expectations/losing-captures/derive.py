"""Write the three value files of this directory. README.md describes them.

    python3 -I -B derive.py            # write them
    python3 -I -B derive.py --check    # exit 1 if any differs
    python3 -I -B derive.py --broken   # break the rule and count the rows that notice

Written for fisher-d4k.1.1 on 2026-12-17 on python-chess 1.11.2 by an author
who implements nothing in iteration 17. Nothing here came from fisher.

Legal moves are python-chess's. Exchange values are those of
../static-exchange-evaluation/exchange.py. Scores are plain minimax, worked out
three times: by `search` below, by ../searchmoves/reference.py with its choice
of moves replaced by the rule, and by witness.py, which imports none of these.
"""

import hashlib
from pathlib import Path
import sys

import chess

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE), str(HERE.parent / "static-exchange-evaluation"), str(HERE.parent / "searchmoves")]
import exchange  # noqa: E402
import reference  # noqa: E402
import witness  # noqa: E402

# The earlier files as they stand at the base. README.md lists the same digests.
EARLIER_SHA256 = {
    "alone": "11c9638cb73377edb36a24aa769ef02ad34c47a2aa9a818384fe13761ecb073f",
    "eligible": "bec3182091aa8e9c49d27090bd7c857a4b5c1c27aa9137115855353e12b9a95c",
}
STAGED = "Staged for fisher-d4k.1.1 on 2026-12-17 by an author who implements nothing in iteration 17."
QUIESCENCE, IN_CHECK, INSIDE, ROOT = "quiescence", "quiescence-in-check", "inside", "root"

# (name, root FEN, the root move searched or "" for all, depth, the moves to the
#  position, {capture: its value counted by hand}, the moves that alone reach
#  the score there, the losing captures left out that would change it)
# Every move on the way is the only legal one, or the only root move searched.
SITES = [
    # The seven positions of ../static-exchange-evaluation, under the new rule.
    ("alone-quiescence-search", "3q4/8/3p4/4p3/8/2Pk4/1K6/3QR3 b - - 0 1", "", 1, "d3c4",
     {"e1e5": -400, "d1d6": -800}, "", "e1e5"),
    ("alone-inside-the-depth", "3q4/1B6/3p3K/4p3/8/8/P2k4/3QR3 b - - 0 1", "", 2, "d2c3",
     {"e1e5": -400, "d1d6": -800}, "e1e5", ""),
    ("alone-at-the-root", "3q4/1B6/3p3K/4p3/8/2k5/P7/3QR3 w - - 0 1", "", 1, "",
     {"e1e5": -400, "d1d6": -800}, "e1e5", ""),
    ("eligible-quiescence-search", "5b2/2P5/8/1p6/b7/1B6/n7/4KQ1k b - - 0 1", "", 1, "h1h2",
     {"b3a4": 0, "b3a2": 300, "f1f8": 300, "f1b5": -800}, "c7c8q", ""),
    ("eligible-quiescence-search-in-check", "8/8/K7/8/k1Q5/8/nP6/7n b - - 0 1", "", 1, "a2b4",
     {"c4b4": -600}, "a6b6", ""),
    ("eligible-inside-the-depth", "8/8/P7/8/R1p5/8/R1b5/k3K3 b - - 0 1", "", 2, "a1b1",
     {"a4c4": 100, "a2c2": -200}, "a6a7", ""),
    ("eligible-two-captures-in-check", "8/p7/K7/8/k1Q5/8/nP6/7n b - - 0 1", "", 1, "a2b4",
     {"a6a7": 100, "c4b4": -600}, "a6a7", ""),
    # Below, at and above zero.
    ("equal-alone", "8/8/2Q1p3/3p4/3k1K2/2B5/3n4/8 b - - 0 1", "", 1, "d4d3",
     {"c3d2": 0, "c6d5": -800, "c6e6": 100}, "c3d2", ""),
    ("equal-winning-losing", "8/4N3/8/p7/1n2R1p1/1K6/4r3/5k1Q b - - 0 1", "", 1, "f1f2",
     {"e4g4": 100, "e4b4": -100, "e4e2": 0}, "e4e2", ""),
    # A losing capture that gives check, and one that a count would call losing.
    ("losing-check", "7R/8/8/4p3/5Q2/6K1/3b4/Q1r4k b - - 0 1", "", 1, "h1g1",
     {"a1c1": -100, "a1e5": 100, "f4e5": 100, "f4d2": 300}, "f4e5", "a1c1"),
    ("checkmate-by-capture", "7k/4N1p1/5P2/8/5b2/6Q1/8/1K5R b - - 0 1", "", 1, "f4h6",
     {"g3g7": 100, "f6g7": 100, "h1h6": -200}, "g3g7", ""),
    ("pinned-defender", "8/8/5R2/2QK1p2/8/7Q/8/5rk1 b - - 0 1", "", 1, "f1f2",
     {"h3f5": 100, "f6f5": 100, "c5f2": -400}, "h3f5", ""),
    ("revealed-defender", "2k5/K7/8/8/8/7B/p1Q1r3/8 b - - 0 1", "", 1, "c8d8",
     {"c2a2": -800, "c2e2": 500}, "", ""),
    ("defended-and-winning", "4k3/3R3p/3K1N2/1R6/8/3b4/8/8 b - - 0 1", "", 1, "e8f8",
     {"f6h7": 100, "d7h7": -100}, "f6h7", ""),
    # Promotion and en passant.
    ("queen-promotion-into-attack", "6k1/4P3/K5Q1/8/8/4r3/6R1/8 b - - 0 1", "", 1, "g8h8",
     {}, "e7e8q", ""),
    ("capture-promotions", "6n1/7P/Q1R5/k7/7K/8/1p6/6r1 b - - 0 1", "", 1, "a5b4",
     {"h7g8q": 200, "h7g8r": 200, "h7g8b": 200, "h7g8n": 200}, "h7g8q", ""),
    ("equal-en-passant", "K7/1p6/2k1p3/2P1Q3/B7/8/8/8 b - - 0 1", "", 1, "b7b5",
     {"c5b6": 0, "e5e6": 100, "a4b5": -200}, "c5b6", ""),
    # Nothing is left to try.
    ("only-losing-captures", "6kN/5p2/6p1/8/8/8/3q4/K7 b - - 0 1", "d2c2", 1, "d2c2",
     {"h8f7": -200, "h8g6": -200}, "", "h8f7"),
    ("losing-capture-that-draws", "8/8/8/8/1K6/2N5/p7/k7 b - - 0 1", "", 1, "a1b2",
     {"c3a2": -200}, "", "c3a2"),
    # In check every legal move stays.
    ("in-check-losing-alone", "8/4R3/3R4/1Q6/1r1k3K/8/8/8 b - - 0 1", "", 1, "d4c3",
     {"b5b4": -400}, "b5b4", ""),
    ("in-check-only-a-losing-capture", "8/8/8/8/7Q/8/1R2p1PP/3nkrRK b - - 0 1", "", 1, "d1f2",
     {"h4f2": -600}, "h4f2", ""),
    # Further past the horizon.
    ("two-plies-past-the-horizon", "2k5/8/8/qr6/7K/5rP1/8/4R3 b - - 0 1", "b5h5", 1, "b5h5 h4g4",
     {"a5e1": 500, "f3g3": -400}, "a5e1", "f3g3"),
]


def moves_of(text):
    return [chess.Move.from_uci(move) for move in text.split()]


def in_capture_group(board, move):
    """The moves quiescence search tried outside check before this rule."""
    return board.is_capture(move) or move.promotion == chess.QUEEN


def kept(board, move):
    """The rule: the same moves, less each capture whose value is below 0."""
    if board.is_capture(move):
        return exchange.value(board, move) >= 0
    return move.promotion == chess.QUEEN


def tried(board, remaining, ply, rule=kept):
    """The moves tried at one position."""
    if remaining > 0 or board.is_check():
        return list(board.legal_moves)
    return [move for move in board.legal_moves if rule(board, move)]


def search(board, remaining, ply, choose=tried, stalemate_when_none=False):
    """Plain minimax for the side to move. Nothing is cut off."""
    if ply > 0 and reference.drawn_by_rule(board):
        return 0
    mated = -(reference.MATE - ply)
    if not any(board.legal_moves):
        return mated if board.is_check() else 0
    moves = choose(board, remaining, ply)
    if remaining > 0 or board.is_check():
        best = None
    else:
        best = reference.evaluation(board)  # Standing pat.
        if stalemate_when_none and not moves:
            return 0
    for move in moves:
        board.push(move)
        score = -search(board, max(remaining - 1, 0), ply + 1, choose, stalemate_when_none)
        board.pop()
        best = score if best is None else max(best, score)
    return mated if best is None else best  # Every evasion was left out.


class Site:
    def __init__(self, name, fen, only, depth, path, by_hand, alone, missed):
        self.name, self.fen, self.only, self.depth, self.path = name, fen, only, depth, path
        self.by_hand, self.alone, self.missed = by_hand, alone.split(), missed.split()
        board = chess.Board(fen)
        if not board.is_valid() or board.fen() != fen:
            raise SystemExit(f"{name}: {fen} is not a valid position written in full")
        for ply, move in enumerate(moves_of(path)):
            legal = [move] if ply == 0 and only == move.uci() else list(board.legal_moves)
            if legal != [move] or move not in board.legal_moves:
                raise SystemExit(f"{name}: {move} is not the only move searched")
            board.push(move)
        self.board = board
        self.ply = len(moves_of(path))
        self.remaining = max(depth - self.ply, 0)
        self.phase = (ROOT if self.ply == 0 else INSIDE if self.remaining else
                      IN_CHECK if board.is_check() else QUIESCENCE)

    def score(self, choose=tried, **more):
        """The root's score. Each move to the position is the only one
        searched, so it is the position's score, its sign changed once a ply."""
        return search(self.board.copy(), self.remaining, self.ply, choose, **more) * (-1) ** self.ply

    def score_with(self, also=None, without=None):
        """The root's score with one more or one fewer move tried here."""
        def choose(board, remaining, ply):
            moves = tried(board, remaining, ply)
            if ply == self.ply:
                moves = [move for move in moves if move != without] + ([also] if also else [])
            return moves
        return self.score(choose)

    def kept(self):
        return tried(self.board, self.remaining, self.ply)

    def left_out(self):
        """The captures the rule leaves out here."""
        return [move for move in self.board.legal_moves
                if self.board.is_capture(move) and move not in self.kept()]

    def value(self, move):
        return exchange.value(self.board, move) if self.board.is_capture(move) else None

    def order(self):
        """The moves tried in quiescence search outside check, in the order of
        the base: the piece taken highest first, then the piece taking lowest
        first, then queen promotions that take nothing. "-" where two moves
        tie, because fisher's legal order then decides."""
        if self.phase != QUIESCENCE or not self.kept():
            return "-"
        board, ranks = self.board, {}
        for move in self.kept():
            taken = chess.PAWN if board.is_en_passant(move) else board.piece_type_at(move.to_square)
            key = (0, 0) if taken is None else (
                -exchange.VALUES[taken], exchange.VALUES.get(board.piece_type_at(move.from_square), 10_000))
            ranks.setdefault((taken is None, key), []).append(move.uci())
        if any(len(moves) > 1 for moves in ranks.values()):
            return "-"
        return " ".join(ranks[key][0] for key in sorted(ranks))

    def verify(self):
        """Compares the case with the count by hand, reference.py and witness.py."""
        def require(condition, message):
            if not condition:
                raise SystemExit(f"{self.name}: {message}")
        board, score = self.board, self.score()
        values = {move.uci(): self.value(move) for move in board.legal_moves if board.is_capture(move)}
        require(values == self.by_hand, f"captures {values}, by hand {self.by_hand}")
        alone = [move.uci() for move in self.kept() if self.score_with(without=move) != score]
        require(alone == self.alone, f"{alone} alone reach the score, not {self.alone}")
        missed = [move.uci() for move in self.left_out() if self.score_with(also=move) != score]
        require(missed == self.missed, f"{missed} would change the score, not {self.missed}")

        eligible = set(moves_of(self.only))
        for rule, choose in ((kept, tried), (in_capture_group, before)):
            reference.in_capture_group = rule
            whole = max(row[0] for row in reference.root(chess.Board(self.fen), self.depth, eligible)[0])
            require(whole == self.score(choose), f"reference.py scores {whole}")
        reference.in_capture_group = kept

        path = tuple(to_witness(move) for move in moves_of(self.path))
        second = witness.Position.read(self.fen)
        for move in path:
            second = second.play(move)
        staying, leaving = witness.tried(second, self.remaining)
        require(sorted(map(witness.text, staying)) == sorted(move.uci() for move in self.kept()), "witness.py keeps others")
        require(sorted(map(witness.text, leaving)) == sorted(move.uci() for move in self.left_out()), "witness.py leaves out others")
        require(all(witness.exchange_value(second, to_witness(move)) == self.value(move)
                    for move in board.legal_moves if board.is_capture(move)), "witness.py values a capture otherwise")
        only = to_witness(moves_of(self.only)[0]) if self.only else None
        def again(**change):
            return witness.root_score(self.fen, self.depth, only, **change)
        require(again() == score, f"witness.py scores {again()}")
        for move in self.kept():
            require(again(without=(path, to_witness(move))) == self.score_with(without=move), f"witness.py differs without {move}")
        for move in self.left_out():
            require(again(also=(path, to_witness(move))) == self.score_with(also=move), f"witness.py differs with {move}")


def before(board, remaining, ply):
    """The moves the search of the base tries."""
    return tried(board, remaining, ply, in_capture_group)


def to_witness(move):
    return move.from_square, move.to_square, chess.piece_symbol(move.promotion) if move.promotion else ""


def lead(site):
    return [site.name, site.fen, site.only or "-", str(site.depth), site.path or "-"]


def number(value):
    return "-" if value is None else str(value)


def sites_tsv(sites):
    yield f"# {STAGED}"
    yield "# One line for each position of kept.tsv and left-out.tsv. Scores are those of ../searchmoves/reference.py"
    yield "# --past-the-horizon --evaluation=tables under the rule of README.md, on python-chess 1.11.2, and of witness.py."
    yield "# Written by derive.py. README.md describes the fields:"
    yield "# name, root FEN, root move searched or - for all, depth, moves to the position or -, phase, FEN there, the root's"
    yield "# score, the root's score before this rule, moves kept, captures left out, order of the moves kept or -"
    for site in sites:
        yield "\t".join([*lead(site), site.phase, site.board.fen(), reference.uci_score(site.score()),
                         reference.uci_score(site.score(before)), str(len(site.kept())), str(len(site.left_out())), site.order()])


def kept_tsv(sites):
    yield f"# {STAGED}"
    yield "# Every move the search must try in one position when no cutoff ends it, and no other. Sources as in sites.tsv."
    yield "# Written by derive.py. The order of the rows means nothing."
    yield "# name, root FEN, root move searched or - for all, depth, moves to the position or -, the root's score, move,"
    yield "# class or - for no capture, exchange value or -, the root's score with that move alone left out there"
    for site in sites:
        for move in site.kept():
            value = site.value(move)
            yield "\t".join([*lead(site), reference.uci_score(site.score()), move.uci(),
                             "-" if value is None else exchange.class_of(value), number(value),
                             reference.uci_score(site.score_with(without=move))])


def left_out_tsv(sites):
    yield f"# {STAGED}"
    yield "# Every capture the search must not play in one position. Sources as in sites.tsv. Written by derive.py."
    yield "# name, root FEN, root move searched or - for all, depth, moves to the position or -, the root's score, losing"
    yield "# capture, its exchange value, the root's score if that capture alone were tried there as well"
    for site in sites:
        for move in site.left_out():
            yield "\t".join([*lead(site), reference.uci_score(site.score()), move.uci(), str(site.value(move)),
                             reference.uci_score(site.score_with(also=move))])


def compare_earlier(sites):
    """Finds the rows of ../static-exchange-evaluation that the rule changes:
    each row is the same row of kept.tsv or it is one of the two named here.
    Both files must first have the bytes recorded above. The rows alone would
    not show a changed class, a row given twice or another value for a row
    that is expected to differ."""
    earlier = {}
    for file, digest in EARLIER_SHA256.items():
        source = (HERE.parent / "static-exchange-evaluation" / f"{file}.tsv").read_bytes()
        if hashlib.sha256(source).hexdigest() != digest:
            raise SystemExit(f"../static-exchange-evaluation/{file}.tsv is not the recorded file")
        earlier[file] = source.decode()
    rows = {}
    for site in sites:
        score = reference.uci_score(site.score())
        for move in site.kept():
            value = site.value(move)
            rows[site.name, move.uci()] = [
                site.fen, str(site.depth), site.path or "-", score, number(value),
                reference.uci_score(site.score_with(without=move))]
    changed, count = [], 0
    for file, columns in (("alone", (1, 2, 3, 6, 5, 7)), ("eligible", (1, 2, 3, 4, 7, 8))):
        for line in earlier[file].splitlines():
            if line.startswith("#"):
                continue
            fields = line.split("\t")
            move = fields[4 if file == "alone" else 5]
            count += 1
            if rows.get((f"{file}-{fields[0]}", move)) != [fields[column] for column in columns]:
                changed.append((file, fields[0], move))
    if changed != [("alone", "quiescence-search", "e1e5"), ("eligible", "quiescence-search", "f1b5")]:
        raise SystemExit(f"earlier rows changed: {changed}")
    print(f"{count - len(changed)} of {count} rows of alone.tsv and eligible.tsv hold; changed: "
          + ", ".join(" ".join(row) for row in changed))


# --broken: one part of the rule wrong at a time.

def another_value(board, first, values=exchange.VALUES, promotion=True, pins=True, revealed=True, queen_lost=False):
    """exchange.value with one part wrong. `values` may include the king's.
    `queen_lost` counts a queen when the piece `first` promoted to is taken."""
    square, occupied = first.to_square, board.occupied
    def worth(position, move):
        taken = chess.PAWN if position.is_en_passant(move) else position.piece_type_at(move.to_square)
        more = values[move.promotion] - values[chess.PAWN] if move.promotion and promotion else 0
        if queen_lost and first.promotion and len(gains) == 1:
            taken = chess.QUEEN
        return values[taken] + more
    def takers(position):
        moves = position.legal_moves if pins else position.pseudo_legal_moves
        for move in moves:
            if move.to_square != square or move.promotion not in (None, chess.QUEEN):
                continue
            if not revealed and chess.SquareSet(chess.between(move.from_square, square) & occupied):
                continue
            yield move
    board = board.copy(stack=False)
    gains, move = [], first
    while move is not None:
        gains.append(worth(board, move))
        king = board.piece_type_at(square) == chess.KING
        board.push(move)
        if king:
            break
        move = min(takers(board), key=lambda m: (exchange.VALUES.get(board.piece_type_at(m.from_square), 10**6),
                                                 m.from_square), default=None)
        if move and board.piece_type_at(square) == chess.KING:
            break  # Only without pins: the king is never taken.
    reply = 0
    for gain in reversed(gains[1:]):
        reply = max(0, gain - reply)
    return gains[0] - reply


def by_value(value, quiet=lambda board, move: move.promotion == chess.QUEEN):
    return lambda board, move: value(board, move) >= 0 if board.is_capture(move) else quiet(board, move)


def table_values():
    """PeSTO's endgame worth of each kind of piece, without its square."""
    base = {}
    for line in witness.TABLES.read_text().splitlines():
        fields = line.split("\t")
        if fields[:2] == ["value", "endgame"]:
            base[chess.PIECE_NAMES.index(fields[2])] = int(fields[3])
    return base


def promotion_value(board, move):
    """A queen promotion that takes nothing, valued as an exchange."""
    if move.promotion != chess.QUEEN:
        return False
    after = board.copy(stack=False)
    after.push(move)
    return exchange.recapture(after, move.to_square) is None


def rough(board, move):
    """Losing when a defended piece is worth less than the piece taking it."""
    taken = chess.PAWN if board.is_en_passant(move) else board.piece_type_at(move.to_square)
    return (exchange.VALUES[taken] >= exchange.VALUES.get(board.piece_type_at(move.from_square), 0)
            or not board.is_attacked_by(not board.turn, move.to_square))


def draws(board, move):
    after = board.copy()
    after.push(move)
    return after.is_insufficient_material()


def everywhere(rule, where):
    """The rule of quiescence search, also applied where `where` holds. A quiet
    move stays there: only losing captures go."""
    def choose(board, remaining, ply):
        moves = tried(board, remaining, ply)
        if where(board, remaining, ply):
            moves = [move for move in moves if not board.is_capture(move) or rule(board, move)]
        return moves
    return choose


def outside(rule):
    return lambda board, remaining, ply: tried(board, remaining, ply, rule)


def only_at(where):
    """The rule where `where` holds and the base's choice elsewhere."""
    def choose(board, remaining, ply):
        return tried(board, remaining, ply, kept if where(board, remaining, ply) else in_capture_group)
    return choose


def broken(depth):
    quiescence = lambda board, remaining, ply: remaining == 0  # noqa: E731
    return {
        "keeps every capture, as before": (before, {}),
        "leaves out equal captures too": (outside(by_value(lambda b, m: exchange.value(b, m) - 1)), {}),
        "leaves out every capture": (outside(lambda b, m: not b.is_capture(m) and m.promotion == chess.QUEEN), {}),
        "leaves out only what loses more than 100": (outside(by_value(lambda b, m: exchange.value(b, m) + 100)), {}),
        "leaves out losing captures in check": (everywhere(kept, lambda b, r, p: quiescence(b, r, p) and b.is_check()), {}),
        "leaves out losing captures inside the depth": (everywhere(kept, lambda b, r, p: r > 0 and p > 0), {}),
        "leaves out losing captures at the root": (everywhere(kept, lambda b, r, p: p == 0), {}),
        "rule at the horizon only, not deeper": (only_at(lambda b, r, p: p == depth), {}),
        "rule below the horizon only, not at it": (only_at(lambda b, r, p: p > depth), {}),
        "values a queen promotion that takes nothing": (outside(by_value(exchange.value, promotion_value)), {}),
        "leaves out queen promotions that take nothing": (outside(by_value(exchange.value, lambda b, m: False)), {}),
        "counts no gain for a promotion": (outside(by_value(lambda b, m: another_value(b, m, promotion=False))), {}),
        "values every capture that promotes at -800": (outside(by_value(
            lambda b, m: -800 if m.promotion else exchange.value(b, m))), {}),
        "counts a queen lost whatever the pawn promoted to": (outside(by_value(
            lambda b, m: another_value(b, m, queen_lost=True))), {}),
        "takes nothing en passant": (outside(by_value(
            lambda b, m: exchange.value(b, m) - 100 * b.is_en_passant(m))), {}),
        "lets a pinned piece take back": (outside(by_value(lambda b, m: another_value(b, m, pins=False))), {}),
        "misses a revealed piece": (outside(by_value(lambda b, m: another_value(b, m, revealed=False))), {}),
        "counts with PeSTO's endgame values": (outside(by_value(
            lambda b, m, v=table_values(): another_value(b, m, values=v))), {}),
        "compares only the two pieces when defended": (outside(by_value(lambda b, m: 0 if rough(b, m) else -1)), {}),
        "keeps losing captures that give check": (outside(lambda b, m: kept(b, m) or b.is_capture(m) and b.gives_check(m)), {}),
        "keeps losing captures that draw by material": (outside(lambda b, m: kept(b, m) or b.is_capture(m) and draws(b, m)), {}),
        "calls it stalemate when no move is kept": (tried, {"stalemate_when_none": True}),
    }


def report_broken(sites):
    """For each broken rule, the positions where the moves tried differ and
    those where the root's score differs."""
    unseen = False
    for fault in broken(1):
        moves, scores = [], []
        for site in sites:
            choose, more = broken(site.depth)[fault]
            if set(choose(site.board, site.remaining, site.ply)) != set(site.kept()):
                moves.append(site.name)
            if site.score(choose, **more) != site.score():
                scores.append(site.name)
        unseen = unseen or not (moves or scores)
        print(f"{fault}\n  moves: {', '.join(moves) or 'none'}\n  score: {', '.join(scores) or 'none'}")
    raise SystemExit(unseen)


def main():
    reference.EVALUATION, reference.PAST_THE_HORIZON = "tables", True
    if sys.argv[1:] not in ([], ["--check"], ["--broken"]):
        raise SystemExit(__doc__)
    sites = [Site(*fields) for fields in SITES]
    for site in sites:
        site.verify()
    if sys.argv[1:] == ["--broken"]:
        report_broken(sites)
    compare_earlier(sites)
    different = False
    for name, lines in (("sites.tsv", sites_tsv(sites)), ("kept.tsv", kept_tsv(sites)), ("left-out.tsv", left_out_tsv(sites))):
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
