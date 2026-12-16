"""The first error each broken reference gives at each staged exchange.

Written on 2026-12-05 by fisher-b2e.3, by an author who implements none of
fisher-b2e.4, for the successor of `every_broken_reference_fails_an_exchange`
in `crates/search/src/tests/past_the_horizon/exchanges.rs`. It reads no part
of fisher: python-chess 1.11.2 for the rules and `pesto.py` (or the material
count) for the evaluation. Usage, from this directory:

    python3 -I broken-exchanges.py --evaluation=material ../past-the-horizon/exchanges.tsv
    python3 -I broken-exchanges.py --evaluation=tables past-the-horizon/exchanges.tsv

It prints, for each broken reference in the order of the test's
`Breakage::ALL`, and for each exchange in the order of the file, the first
error of the test's `errors` ("" where every check passes). With
`--evaluation=material` and the committed exchanges it prints the test's
`BROKEN` as committed at ec5c37f; that is the confidence check.

What it copies, from the tests of `search` (they describe the rules; their
code is not run):

- **The reference past the horizon** (`plain_minimax/draws/past_the_horizon.rs`,
  `Walk`): plain minimax to the depth, every move in fisher's legal order
  (`crates/rules`, the order the reference keeps among equal scores); at
  the horizon and past it, in check every legal move and no standing pat;
  otherwise the best of standing pat on the evaluation and the moves of the
  Capture group (captures, en passant, promotions to a queen), standing pat
  kept on a tie. Every position but the root scores 0 at a draw by rule or a
  second occurrence after the root (D119, D121). Every move played is a
  node; the deepest ply any move reached is the selective depth. Each root
  move's variation is the first in legal order that reaches its score.
- **The four broken copies** (`Breakage`): `NoStandingPat` takes the best
  capture whenever there is one; `StandingPatInCheck` may stand pat in check
  when that is no worse than the best move; `CapturesNotTried` stands pat
  out of check; `MateAsMaterial` scores a checkmate at the horizon or past
  it by the evaluation.
- **The checks, in their order**: `check_exchange` (the move of today, the
  staged score, the staged best moves), then `compare` (score, chosen move,
  node bounds, the replay of D5 past the horizon, the prefixes, the
  selective depth, then every root move: its score, its replay and prefixes,
  and best first).
"""

import sys
from pathlib import Path

import chess

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import pesto  # noqa: E402

CHECKMATE = 100_000
BREAKAGES = ["NoStandingPat", "StandingPatInCheck", "CapturesNotTried", "MateAsMaterial"]
KNIGHT = [(-2, -1), (-2, 1), (-1, -2), (-1, 2), (1, -2), (1, 2), (2, -1), (2, 1)]
DIAGONAL = [(-1, -1), (-1, 1), (1, -1), (1, 1)]
ORTHOGONAL = [(-1, 0), (0, -1), (0, 1), (1, 0)]
VALUES = {chess.PAWN: 100, chess.KNIGHT: 300, chess.BISHOP: 300,
          chess.ROOK: 500, chess.QUEEN: 900, chess.KING: 0}
EVALUATION = "material"


def evaluation(board):
    if EVALUATION == "tables":
        return pesto.evaluate(board)
    return sum(VALUES[p.piece_type] * (1 if p.color == board.turn else -1)
               for p in board.piece_map().values())


def legal_in_fisher_order(board):
    """Legal moves in the order of `Position::legal_moves`: squares a1 to h8,
    each piece's targets in its offset order, promotions queen first."""
    rank = {}
    n = 0
    for square in range(64):
        piece = board.piece_at(square)
        if not piece or piece.color != board.turn:
            continue
        f, r = chess.square_file(square), chess.square_rank(square)
        targets = []

        def ray(df, dr, slide):
            nf, nr = f + df, r + dr
            while 0 <= nf < 8 and 0 <= nr < 8:
                targets.append(chess.square(nf, nr))
                if not slide or board.piece_at(chess.square(nf, nr)):
                    break
                nf += df
                nr += dr

        kind = piece.piece_type
        if kind == chess.KNIGHT:
            for d in KNIGHT:
                ray(*d, False)
        elif kind == chess.BISHOP:
            for d in DIAGONAL:
                ray(*d, True)
        elif kind == chess.ROOK:
            for d in ORTHOGONAL:
                ray(*d, True)
        elif kind == chess.QUEEN:
            for d in DIAGONAL + ORTHOGONAL:
                ray(*d, True)
        elif kind == chess.KING:
            for d in DIAGONAL + ORTHOGONAL:
                ray(*d, False)
            targets += [chess.square(6, r), chess.square(2, r)]
        else:
            step = 1 if piece.color else -1
            for to in (r + step, r + 2 * step):
                if 0 <= to < 8:
                    targets.append(chess.square(f, to))
            for df in (-1, 1):
                if 0 <= f + df < 8 and 0 <= r + step < 8:
                    targets.append(chess.square(f + df, r + step))
        for to in targets:
            for promotion in (chess.QUEEN, chess.ROOK, chess.BISHOP, chess.KNIGHT, None):
                rank.setdefault((square, to, promotion), n)
                n += 1
    return sorted(board.legal_moves,
                  key=lambda m: rank[(m.from_square, m.to_square, m.promotion)])


def sameness(board):
    return board._transposition_key()


def drawn(game, root):
    """D119 and D121: `game` is the list of boards, `game[root]` the root."""
    newest = game[-1]
    key = sameness(newest)
    before = [sameness(b) for b in game[:-1]]
    if before.count(key) >= 2:
        return True
    if newest.halfmove_clock >= 100 and not newest.is_checkmate():
        return True
    if newest.is_insufficient_material():
        return True
    return key in before[root + 1:]


def capture_group(board, move):
    return board.is_capture(move) or move.promotion == chess.QUEEN


class Walk:
    def __init__(self, game, root, breakage):
        self.game = list(game)
        self.root = root
        self.breakage = breakage
        self.nodes = 0
        self.deepest = 0

    @property
    def board(self):
        return self.game[-1]

    def play(self, move, ply, below):
        self.nodes += 1
        self.deepest = max(self.deepest, ply)
        after = self.board.copy(stack=False)
        after.push(move)
        self.game.append(after)
        result = (0, []) if drawn(self.game, self.root) else below()
        self.game.pop()
        return result

    def no_legal_move(self, ply):
        return ply - CHECKMATE if self.board.is_check() else 0

    def best_of(self, moves, ply, below):
        if not moves:
            return self.no_legal_move(ply), []
        best = None
        for move in moves:
            score, replies = self.play(move, ply + 1, below)
            score = -score
            if best is None or score > best[0]:
                best = (score, [move] + replies)
        return best

    def search(self, ply, remaining):
        if remaining == 0:
            return self.look_past(ply)
        return self.best_of(legal_in_fisher_order(self.board), ply,
                            lambda: self.search(ply + 1, remaining - 1))

    def look_past(self, ply):
        board = self.board
        legal = legal_in_fisher_order(board)
        in_check = board.is_check()
        standing_pat = evaluation(board)
        if not legal:
            if in_check and self.breakage == "MateAsMaterial":
                return standing_pat, []
            return self.no_legal_move(ply), []
        below = lambda: self.look_past(ply + 1)  # noqa: E731
        if in_check:
            best = self.best_of(legal, ply, below)
            if self.breakage == "StandingPatInCheck" and standing_pat >= best[0]:
                return standing_pat, []
            return best
        if self.breakage == "CapturesNotTried":
            return standing_pat, []
        captures = [m for m in legal if capture_group(board, m)]
        if not captures:
            return standing_pat, []
        best = self.best_of(captures, ply, below)
        if best[0] > standing_pat or self.breakage == "NoStandingPat":
            return best
        return standing_pat, []

    def root_moves(self, depth):
        root_moves, variations = [], []
        if depth >= 1:
            for move in legal_in_fisher_order(self.board):
                score, replies = self.play(move, 1, lambda: self.search(1, depth - 1))
                root_moves.append((move, -score))
                variations.append([move] + replies)
        if root_moves:
            score = max(s for _, s in root_moves)
        else:
            score = self.look_past(0)[0] if depth == 0 else self.no_legal_move(0)
        return {"score": score, "root_moves": root_moves, "variations": variations,
                "nodes": self.nodes, "deepest": self.deepest}


def answer(earlier, board, depth, breakage=None, root=None):
    game = list(earlier) + [board]
    return Walk(game, len(earlier) if root is None else root, breakage).root_moves(depth)


def is_mate(score):
    return CHECKMATE - abs(score) <= 255


def uci(score):
    if is_mate(score):
        plies = CHECKMATE - abs(score)
        return f"mate {(plies + 1) // 2}" if score > 0 else f"mate -{plies // 2}"
    return f"cp {score}"


def seen_from_root(score, ply):
    same = ply % 2 == 0
    if is_mate(score):
        plies = CHECKMATE - abs(score) + ply
        winning = (score > 0) == same
        return CHECKMATE - plies if winning else plies - CHECKMATE
    return score if same else -score


def fisher_fen(board):
    return board.fen(en_passant="fen")


def replay(earlier, start, depth, score, variation, root):
    """`verify_past_the_horizon_drawn_by` with D119 and D121 and no table."""
    fen = start.fen(en_passant="fen")
    game = list(earlier) + [start]
    board = start.copy(stack=False)
    ply, is_drawn = 0, False
    for move in variation:
        text = move.uci()
        if is_drawn:
            return f"{fen}: principal variation continues after a draw by rule after {ply} plies"
        if move not in board.legal_moves:
            return f"{fen}: illegal principal variation move {text} after {ply} plies"
        if ply >= depth and not (capture_group(board, move) or board.is_check()):
            return (f"{fen}: principal variation plays {text} after {ply} plies, past the "
                    "horizon, which is neither a capture nor a promotion to a queen, out of check")
        board = board.copy(stack=False)
        board.push(move)
        ply += 1
        game.append(board)
        is_drawn = drawn(game, root)
    if is_drawn:
        if score == 0:
            return None
        return (f"{fen}: principal variation ends at a draw by rule after {ply} plies, "
                f"so the score is 0, not {score}")
    if is_mate(score):
        expected = CHECKMATE - abs(score)
        if ply != expected:
            return f"{fen}: principal variation expected {expected} plies, got {ply}"
        if not board.is_checkmate() or (score < 0) != (ply % 2 == 0):
            return f"{fen}: principal variation does not end in the reported mate"
    elif ply < depth:
        if not (score == 0 and board.is_stalemate()):
            return f"{fen}: principal variation expected {depth} plies, got {ply}"
    elif board.is_stalemate():
        if score != 0:
            return (f"{fen}: principal variation ends in stalemate after {ply} plies, "
                    f"so the score is 0, not {score}")
    else:
        if board.is_checkmate():
            return (f"{fen}: principal variation ends in checkmate after {ply} plies, "
                    f"so the score is a mate, not {score}")
        if board.is_check():
            return (f"{fen}: principal variation ends in check after {ply} plies, "
                    "where the side to move may not stand pat")
        at_end = evaluation(board)
        from_start = at_end if ply % 2 == 0 else -at_end
        name = "evaluation" if EVALUATION == "tables" else "material"
        if from_start != score:
            return (f"{fen}: principal variation ends with {name} {from_start}, "
                    f"not the score {score}")
    return None


def check_each_prefix(earlier, root_board, depth, score, variation):
    root_index = len(earlier)
    before = list(earlier)
    board = root_board
    game = list(earlier) + [root_board]
    for ply, move in enumerate(variation, start=1):
        if move not in board.legal_moves:
            return f"{fisher_fen(root_board)}: {move.uci()} is not legal after {ply - 1} plies"
        before.append(board)
        board = board.copy(stack=False)
        board.push(move)
        game.append(board)
        if drawn(game, root_index):
            reached = 0
        else:
            remaining = max(depth - ply, 0)
            reached = answer(before, board, remaining, None, root_index)["score"]
        from_root = seen_from_root(reached, ply)
        if from_root != score:
            return (f"{fisher_fen(root_board)} at depth {depth}: after {move.uci()}, {ply} plies "
                    f"into the variation, the reference scores {uci(from_root)}, not {uci(score)}")
    return None


def standing_in(board, depth, breakage, requested):
    found = answer([], board, depth, breakage)
    pairs = [(s, v) for (_, s), v in zip(found["root_moves"], found["variations"])]
    pairs.sort(key=lambda pair: -pair[0])  # stable: legal order among equals
    return found, pairs[:requested]


def compare(board, depth, breakage):
    case = f"{fisher_fen(board)} after 0 earlier positions at depth {depth}"
    expected = answer([], board, depth)
    found, variations = standing_in(board, depth, breakage, 1)
    score = found["score"]
    if score != expected["score"]:
        return f"{case}: the search scores {uci(score)}, the reference {uci(expected['score'])}"
    best = [m for m, s in expected["root_moves"] if s == expected["score"]]
    chosen = variations[0][1][0] if variations else None
    if not (chosen is None and not best) and chosen not in best:
        names = " ".join(m.uci() for m in best)
        return f"{case}: the search chooses {chosen.uci() if chosen else 'nothing'}, not one of {names}"
    count = len(expected["root_moves"])
    if not count <= found["nodes"] <= expected["nodes"]:
        return f"{case}: {found['nodes']} nodes is outside {count} to {expected['nodes']}"
    pv = variations[0][1] if variations else []
    error = replay([], board, depth, score, pv, 0)
    if error:
        return error
    error = check_each_prefix([], board, depth, score, pv)
    if error:
        return error
    least = max((len(v) for _, v in variations), default=0)
    if not least <= found["deepest"] <= expected["deepest"]:
        return f"{case}: selective depth {found['deepest']} is outside {least} to {expected['deepest']}"
    _, every = standing_in(board, depth, breakage, count)
    reference_scores = dict((m, s) for m, s in expected["root_moves"])
    seen = []
    for s, moves in every:
        root_move = moves[0]
        if root_move in seen:
            return f"{case}: {root_move.uci()} has two variations"
        seen.append(root_move)
        if s != reference_scores[root_move]:
            return (f"{case}: the search scores {root_move.uci()} {uci(s)}, "
                    f"the reference {uci(reference_scores[root_move])}")
        error = replay([], board, depth, s, moves, 0)
        if error:
            return error
        error = check_each_prefix([], board, depth, s, moves)
        if error:
            return error
    for (above, above_moves), (below, below_moves) in zip(every, every[1:]):
        if above < below:
            return (f"{case}: {above_moves[0].uci()} at {uci(above)} comes before "
                    f"{below_moves[0].uci()} at {uci(below)}")
    if every and every[0][0] != score:
        return f"{case}: the score is {uci(score)}, but the first variation scores {uci(every[0][0])}"
    return None


def check_exchange(exchange, breakage):
    name, fen, depth, today, score, best = exchange
    board = chess.Board(fen)
    found, variations = standing_in(board, depth, breakage, 1)
    chosen = variations[0][1][0].uci() if variations else ""
    if chosen == today:
        return f"{name}: the search chooses {chosen}, which is taken back past the horizon"
    if uci(found["score"]) != score:
        return f"{name}: the search scores {uci(found['score'])}, not the hand count {score}"
    if chosen not in best:
        return f"{name}: the search chooses {chosen}, not one of {' '.join(best)}"
    return None


def exchanges(path):
    rows = []
    for line in Path(path).read_text().splitlines():
        if not line.strip() or line.startswith("#"):
            continue
        name, fen, depth, today, score, best = line.split("\t")
        rows.append((name, fen, int(depth), today, score, best.split(" ")))
    return rows


def main():
    global EVALUATION
    arguments = []
    for argument in sys.argv[1:]:
        if argument.startswith("--evaluation"):
            name, _, value = argument.partition("=")
            if name != "--evaluation" or value not in ("material", "tables"):
                raise SystemExit(f"{argument!r}: use --evaluation=material or --evaluation=tables")
            EVALUATION = value
        else:
            arguments.append(argument)
    if len(arguments) != 1:
        raise SystemExit(__doc__)
    rows = exchanges(arguments[0])
    for breakage in BREAKAGES:
        print(f"# {breakage}")
        for exchange in rows:
            error = check_exchange(exchange, breakage)
            if error is None:
                error = compare(chess.Board(exchange[1]), exchange[2], breakage)
            print(repr(error or ""))


if __name__ == "__main__":
    main()
