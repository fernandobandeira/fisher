"""Restage the literal searched values of UCI sessions under an evaluation.

Written by fisher-b2e.3 on 2026-12-05, by an author who implements none of
fisher-b2e.4 (fisher-r6y D162, D168), to restage the sessions of
verification/expectations/uci/sessions/ for a search that evaluates by PeSTO's tables. It replaces
../past-the-horizon/sessions.py for that work: four reviews of fisher-b2e.2
found values that driver wrote without establishing them, and this script is
built so that it cannot. Usage, from the repository root, with python-chess
1.11.2 and Python 3.9.6:

    python3 -I verification/expectations/piece-square-tables/restage.py --evaluation=tables <session.uci>...
    python3 -I verification/expectations/piece-square-tables/restage.py --evaluation=tables --write=<dir> <session.uci>...
    python3 -I verification/expectations/piece-square-tables/restage.py --evaluation=material <session.uci>...

--evaluation is required and is exactly --evaluation=material or
--evaluation=tables. Every session is read in full before anything is
written. A session is either ACCEPTED, and every searched value in it is
derived below, or REFUSED with the line and the reason, and nothing of it is
written. With --write=<dir>, each accepted session whose records change is
written to <dir> at its path relative to verification/expectations/ (README,
"Restaged sessions"). The exit status is 1 if any session was refused, so a
refusal cannot pass unseen. --evaluation=material is the confidence check:
on an accepted session it must reproduce every record as committed.

What it accepts (anything else refuses the whole session):

- Lines: blank lines, comments (#), `> ` sends, `< ` replies, `! eof`,
  `! exit`, `! fail`, split at LF as the runner splits them; a session with a
  CR byte anywhere is refused. A repeated record (`<* `), `>CR`, and a send whose
  decoded text holds anything but printable ASCII words separated by single
  spaces are refused: the runner splits such sends in ways this script does
  not follow.
- Commands: `uci`, `isready`, `ucinewgame`, `quit`, `setoption name MultiPV
  value N` (1 to 255), `setoption name Hash value N` (1 to 33554432),
  `setoption name Ponder value true|false` (fisher's limits,
  crates/uci/src/lib.rs), `position startpos [moves ...]`, `position fen <six fields>
  [moves ...]` and `go` or `go depth N`. A command the engine would reject,
  or any other command (`go infinite`, `go nodes`, `go ponder`, `stop`,
  `ponderhit`, Syzygy options, unknown words), refuses the session.
- Positions: the castling field is `-` or letters of KQkq in that order; the
  six fields pass every rule of fisher's Position::from_fen
  (crates/rules/src/fen.rs: move counters within u64, the fullmove number at
  least 1, eight ranks of eight files, one king each and not adjacent, the
  side not to move not in check, no pawn on rank 1 or 8, no excess material,
  castling pieces at home, an en passant square with its pawn), and are what
  python-chess 1.11.2 reads back field for field, is_valid; the word `moves` exactly, each move in
  lowercase UCI and legal. A session with any `info string` reply is refused,
  because such a reply is how fisher rejects a command, so the position that
  a later search starts from is not certain (requirements 2 and 4 of the
  fisher-b2e.2 comments on fisher-b2e.3). `ucinewgame` keeps a position set
  up without moves; after moves it leaves the position unknown until the
  next `position`, and a `go` from an unknown position is refused.
- Replies: after `uci`, fisher's whole handshake, line for line and in
  order (`id name fisher {version}`, `id author`, its seven `option` lines,
  `uciok`); after `isready`, `readyok`; any other reply is refused. A move
  in a `position` command must be the UCI text of a legal move (`e1g1`
  castles; `e1h1` is refused, as fisher refuses it).
  After `quit` or `! eof` no command may follow (`! exit` and `! fail` may).
- Searches: after a `go`, no send until its `bestmove` reply. The replies of
  a `go depth N` (bare `go` is depth 4, D28) are exactly, in order, for each
  depth from 1 to N, one full-spelling searched info record for each
  variation 1 to min(MultiPV, legal moves), then one `bestmove`. A root with
  no legal move answers `info depth 0 score mate 0` (checkmate) or `cp 0`
  (stalemate), then `bestmove 0000`. The score is checked, and a wrong one
  (a stalemate reported as `mate 0`, or a checkmate as `cp 0`) is written
  right rather than refused: it does not depend on the evaluation, and the
  position it is checked against is the one the session establishes. Any other shape, any reply after the `bestmove`, or a
  searched record outside a search, is refused (requirements 5 and 6).
- Searched records: `info depth D [seldepth {seldepth}] multipv K score S
  nodes N nps {nps} time {time} pv P`. A literal seldepth, nps or time, a
  tbhits field, or a repeated record is refused (requirements 1 and 6).

How each value is derived, with the draws by rule of D119 and the second
occurrence after the root of D121, the horizon looked past (D141, D142),
and the evaluation chosen, by the rules of ../searchmoves/reference.py
(whose evaluation, draws by rule and capture group this script imports):

- Every root move's exact score, by a negamax with cutoffs written here
  (`value`), searched from that root move with a full window. Cutoffs change
  how many positions are visited, not the value returned inside the window.
  `--self-test` compares it with reference.py's search without cutoffs,
  score and variations, on positions of every session it accepts.
- A score: the K-th best root score. Always literal; a `{score}` stays.
- A principal variation stays literal only where one root move holds the
  K-th place (no other root move has its score) and exactly one variation
  reaches its score; otherwise it reads `{pv}`. A `{pv}` stays.
- A node total stays literal only where the reference settles it alone:
  at depth 1, or at depth 2 below a root with one legal move, and only where
  no position at the horizon of any depth up to the record's has a capture,
  a promotion to a queen, a check or no legal move (D145); then it is the
  count of the search without cutoffs since the `go`, which the committed
  literal must equal. Otherwise it reads `{nodes}` (requirement 3: under the
  tables, the count past the first reply depends on the order of cutoffs).
- `bestmove M` at the last depth of the `go` (requirement 5): literal where
  one root move has the best score, otherwise `{legal}`. A literal `ponder
  P` stays only where every variation of M has the second move P; otherwise
  the record reads `bestmove M` and the runner takes the ponder move from
  the search's own line.

Sessions this grammar refuses (added by fisher-b2e.3 on 2026-12-05):

    python3 -I verification/expectations/piece-square-tables/restage.py --evaluation=tables --plan=<plan.tsv> \
        --write=<dir> <session.uci>...

A plan settles by hand what the grammar cannot: for each search of a listed
session, the lines of its records, its position, its MultiPV and the depths
its bestmove may come from (`N`, `A-B`, `any` for a root with one legal move,
or `-`), with the reason. The plan stands in for following the commands, so
any command may appear between the rows. Everything else is as above: every
value is derived the same way; a literal nps or time, a `tbhits` field or a
literal inside a repeated record refuses the session; and so does any record
with a literal searched value outside every row. A literal seldepth stays
only where the horizon is quiet (D145) and every leaf of the tree (a draw by
rule, a position with no legal move, or the horizon) lies at that ply;
otherwise it reads `{seldepth}`. A bestmove
literal under a range of depths needs the same answer at each. A row's search
ends at its bestmove: any searched or repeated record after it refuses. At a
root with no legal move the bestmove must read `bestmove 0000`.

Comments are not rewritten. A comment that mentions a value that changed is
listed as PROSE so that it can be rewritten by hand (the fifth item of the
fisher-b2e.2 comments).
"""

import re
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
USAGE = ("usage: restage.py --evaluation=material|tables [--write=<dir>] [--sessions=<dir>] [--plan=<file>] [--self-test] "
         "<session.uci>...")


def arguments(argv):
    evaluation = None
    write = None
    sessions = HERE.parent  # --write keeps each session's path relative to it
    plan = None
    self_test = False
    paths = []
    for argument in argv:
        if argument.startswith("--evaluation"):
            name, _, value = argument.partition("=")
            if name != "--evaluation" or value not in ("material", "tables"):
                raise SystemExit(f"{argument!r}: use --evaluation=material or --evaluation=tables")
            if evaluation is not None and evaluation != value:
                raise SystemExit("--evaluation given twice with different values")
            evaluation = value
        elif argument.startswith("--write="):
            write = argument[len("--write="):]
            if not write:
                raise SystemExit(USAGE)
        elif argument.startswith("--sessions="):
            sessions = Path(argument[len("--sessions="):])
        elif argument.startswith("--plan="):
            plan = argument[len("--plan="):]
        elif argument == "--self-test":
            self_test = True
        elif argument.startswith("--"):
            raise SystemExit(f"{argument!r}: {USAGE}")
        else:
            paths.append(argument)
    if evaluation is None:
        raise SystemExit(f"--evaluation is required. {USAGE}")
    if not paths:
        raise SystemExit(USAGE)
    return evaluation, write, sessions, plan, self_test, paths


# Imported (by the tests), nothing is read from the command line.
EVALUATION, WRITE, SESSIONS, PLAN, SELF_TEST, PATHS = (
    arguments(sys.argv[1:]) if __name__ == "__main__" else (None, None, None, None, False, []))

sys.path.insert(0, str(HERE.parent / "searchmoves"))
import chess  # noqa: E402
import reference as R  # noqa: E402

INFINITY = 10 * R.MATE
BY_RULE = R.drawn_by_rule  # D119, kept before --self-test hands reference.py this script's draws
DEFAULT_DEPTH = 4  # D28: a go without a limit searches to depth 4.


def use_evaluation(name):
    R.EVALUATION = name
    _EVALUATED.clear()


_EVALUATED = {}


def evaluation(board):
    """reference.py's evaluation, remembered by the pieces and the side to move."""
    key = (board.pawns, board.knights, board.bishops, board.rooks, board.queens, board.kings,
           board.occupied_co[chess.WHITE], board.turn)
    score = _EVALUATED.get(key)
    if score is None:
        score = R.evaluation(board)
        _EVALUATED[key] = score
    return score


class Rules:
    """D119 everywhere below the root, and D121: a second occurrence counts
    when the earlier one lies after the root (../past-the-horizon/
    second-occurrence.py has the same test)."""

    def __init__(self, root_length, second_occurrence=True):
        self.root_length = root_length
        # False gives D119 alone, as ../past-the-horizon/draws-root-scores.py's
        # rows are written (fisher-qd7); every session uses D121 too.
        self.use_second_occurrence = second_occurrence

    def drawn(self, board):
        return BY_RULE(board) or self.second_occurrence(board)

    def second_occurrence(self, board):
        """D121 alone (never, where the rules are D119's alone)."""
        if not self.use_second_occurrence:
            return False
        after = len(board.move_stack) - self.root_length
        # A position recurs at least four plies later, all of them reversible,
        # and the earlier one must lie at ply 1 or later: so after >= 5 and a
        # halfmove clock of at least 4. Below that the test below is False.
        if after < 5 or board.halfmove_clock < 4:
            return False
        return board.copy(stack=after - 1).is_repetition(2)


def mate_against(ply):
    return -(R.MATE - ply)


def ordered(board, moves):
    """Captures first, for speed only: the value inside the window does not
    depend on the order of moves."""
    return sorted(moves, key=lambda m: 0 if R.in_capture_group(board, m) else 1)


def quiescence(board, rules, ply, alpha, beta):
    """D141, D142 with cutoffs: stand pat on the evaluation unless in check;
    the capture group, or every move in check; a draw by rule scores 0."""
    moves = list(board.legal_moves)
    if not moves:
        return mate_against(ply) if board.is_check() else 0
    if board.is_check():
        best = -INFINITY
    else:
        best = evaluation(board)
        if best >= beta:
            return best
        moves = [m for m in moves if R.in_capture_group(board, m)]
    for move in ordered(board, moves):
        board.push(move)
        if rules.drawn(board):
            score = 0
        else:
            score = -quiescence(board, rules, ply + 1, -beta, -max(alpha, best))
        board.pop()
        if score > best:
            best = score
            if best >= beta:
                return best
    return best


def value(board, rules, remaining, ply, alpha, beta):
    """reference.py's negamax with cutoffs (fail-soft): the exact value when
    it lies strictly inside (alpha, beta), otherwise a bound on the right
    side of the window."""
    if ply > 0 and rules.drawn(board):
        return 0
    if remaining == 0:
        return quiescence(board, rules, ply, alpha, beta)
    moves = list(board.legal_moves)
    if not moves:
        return mate_against(ply) if board.is_check() else 0
    best = -INFINITY
    for move in ordered(board, moves):
        board.push(move)
        score = -value(board, rules, remaining - 1, ply + 1, -beta, -max(alpha, best))
        board.pop()
        if score > best:
            best = score
            if best >= beta:
                return best
    return best


def exactly(board, rules, remaining, ply, target):
    """Whether the exact value is target: the window (target - 1, target + 1)
    holds only target, and inside the window the value is exact."""
    return value(board, rules, remaining, ply, target - 1, target + 1) == target


def lines(board, rules, remaining, ply, target, cap):
    """Every variation that reaches target, in legal order, at most cap, as
    reference.py collects them: a draw or a position with no legal move ends
    the line; past the horizon standing pat keeps a tie with every capture."""
    if ply > 0 and rules.drawn(board):
        return [[]]
    moves = list(board.legal_moves)
    if not moves:
        return [[]]
    if remaining == 0:
        if not board.is_check():
            if evaluation(board) == target:
                return [[]]
            moves = [m for m in moves if R.in_capture_group(board, m)]
    found = []
    for move in moves:
        board.push(move)
        if remaining == 0:
            if rules.drawn(board):
                reaches = target == 0
                below = [[]] if reaches else []
            else:
                reaches = -quiescence(board, rules, ply + 1, -target - 1, -target + 1) == target
                below = lines(board, rules, 0, ply + 1, -target, cap - len(found)) if reaches else []
        else:
            reaches = -value(board, rules, remaining - 1, ply + 1, -target - 1, -target + 1) == target
            below = lines(board, rules, remaining - 1, ply + 1, -target, cap - len(found)) if reaches else []
        board.pop()
        found.extend([move] + line for line in below)
        if len(found) >= cap:
            return found[:cap]
    return found


class RootMove:
    def __init__(self, move, score, variations):
        self.move = move
        self.score = score
        self.variations = variations  # at most CAP, each starting with move


CAP = 4  # reference.py's PV_CAP
PONDER_CAP = 64  # more variations than this leave a ponder move unsettled


def root_moves(board, depth, second_occurrence=True):
    """Every root move, in legal order, with its exact score and the
    variations that reach it (at most CAP)."""
    rules = Rules(len(board.move_stack), second_occurrence)
    result = []
    for move in board.legal_moves:
        board.push(move)
        score = -value(board, rules, depth - 1, 1, -INFINITY, INFINITY)
        variations = [[move] + line for line in lines(board, rules, depth - 1, 1, -score, CAP)]
        board.pop()
        result.append(RootMove(move, score, variations))
    return result


def best_first(moves):
    return sorted(moves, key=lambda root: -root.score)  # stable: ties keep legal order


def node_count(board, rules, remaining, ply):
    """The nodes of reference.py's search without cutoffs (rule 7, D144)."""
    if ply > 0 and rules.drawn(board):
        return 0
    if remaining == 0:
        return quiescence_count(board, rules)
    total = 0
    for move in board.legal_moves:
        board.push(move)
        total += 1 + node_count(board, rules, remaining - 1, ply + 1)
        board.pop()
    return total


def quiescence_count(board, rules):
    moves = list(board.legal_moves)
    if not board.is_check():
        moves = [m for m in moves if R.in_capture_group(board, m)]
    total = 0
    for move in moves:
        board.push(move)
        total += 1 + (0 if rules.drawn(board) else quiescence_count(board, rules))
        board.pop()
    return total


def leaf_plies(board, rules, depth):
    """The shallowest and deepest ply of a leaf of the tree to depth: a draw
    by rule, a position with no legal move, or the horizon. Where the horizon
    is quiet (D145) and the two are equal, every search reaches that ply and
    no deeper, whatever it cuts off: its seldepth is settled."""

    def visit(remaining, ply):
        if ply > 0 and rules.drawn(board):
            return ply, ply
        moves = list(board.legal_moves)
        if remaining == 0 or not moves:
            return ply, ply
        low, high = None, None
        for move in moves:
            board.push(move)
            a, b = visit(remaining - 1, ply + 1)
            board.pop()
            low = a if low is None else min(low, a)
            high = b if high is None else max(high, b)
        return low, high

    return visit(depth, 0)


def horizon_quiet(board, rules, depth):
    """D145: no position at the horizon (not drawn) is in check, has no legal
    move, or has a move of the capture group, in the tree of every move."""

    def visit(remaining, ply):
        if ply > 0 and rules.drawn(board):
            return True
        moves = list(board.legal_moves)
        if remaining == 0:
            if board.is_check() or not moves:
                return False
            return not any(R.in_capture_group(board, m) for m in moves)
        for move in moves:
            board.push(move)
            quiet = visit(remaining - 1, ply + 1)
            board.pop()
            if not quiet:
                return False
        return True

    return visit(depth, 0)


# ---------------------------------------------------------------------------
# Reading a session.


class Refused(Exception):
    def __init__(self, number, reason):
        super().__init__(f"line {number}: {reason}")
        self.number = number
        self.reason = reason


INFO = re.compile(
    r"^< info depth (?P<depth>[1-9][0-9]*)(?: seldepth (?P<seldepth>\S+))? multipv (?P<multipv>[1-9][0-9]*) "
    r"score (?P<score>cp (?:0|-?[1-9][0-9]*)|mate -?[1-9][0-9]*|\{score\}) "
    r"nodes (?P<nodes>0|[1-9][0-9]*|\{nodes\}) nps (?P<nps>\S+) time (?P<time>\S+) "
    r"pv (?P<pv>\{pv\}|[a-h][1-8][a-h][1-8][qrbn]?(?: [a-h][1-8][a-h][1-8][qrbn]?)*)$"
)
TERMINAL = re.compile(r"^< info depth 0 score (?:mate 0|cp 0)$")
BEST = re.compile(r"^< bestmove (?P<move>\{legal\}|0000|[a-h][1-8][a-h][1-8][qrbn]?)(?: ponder (?P<ponder>[a-h][1-8][a-h][1-8][qrbn]?))?$")
QUIET_REPLY = re.compile(r"^< (?:uciok|readyok|id name fisher \{version\}|id author .+|option name .+)$")
WORD = re.compile(r"^[\x21-\x7e]+$")
MOVE = re.compile(r"^[a-h][1-8][a-h][1-8][qrbn]?$")


def excess_material(board):
    """fisher-qy2: more pieces than promotions could give."""
    for color in (chess.WHITE, chess.BLACK):
        pawns = len(board.pieces(chess.PAWN, color))
        extra = sum(max(0, len(board.pieces(kind, color)) - n) for kind, n in
                    ((chess.QUEEN, 1), (chess.ROOK, 2), (chess.BISHOP, 2), (chess.KNIGHT, 2)))
        if pawns > 8 or pawns + extra > 8:
            return True
    return False


U64_MAX = (1 << 64) - 1


def fisher_fen_error(fields):
    """Why crates/rules/src/fen.rs (Position::from_fen) rejects these six
    fields, or None: the same rules, in its order. fisher keeps its position
    after a rejection, so a session that sends such a FEN is refused."""
    placement, color, castling, en_passant, halfmove, fullmove = fields
    if color not in ("w", "b"):
        return "side to move must be w or b"
    if castling != "-":
        if any(letter not in "KQkq" for letter in castling) or len(set(castling)) != len(castling):
            return "castling rights must use K, Q, k, q, or - without duplicates"
    if en_passant != "-":
        if not re.fullmatch(r"[a-h][1-8]", en_passant):
            return "invalid en passant square"
        if en_passant[1] != ("6" if color == "w" else "3"):
            return "en passant square has the wrong rank for the side to move"
    for text, least in ((halfmove, 0), (fullmove, 1)):
        # Unsigned decimal digits that fit u64 (fen.rs decimal); the fullmove
        # number is a NonZeroU64.
        if not re.fullmatch(r"[0-9]+", text) or int(text) > U64_MAX or int(text) < least:
            return "a move counter outside fisher's u64 limits"
    ranks = placement.split("/")
    if len(ranks) != 8:
        return "piece placement must have eight ranks"
    for rank in ranks:
        files = 0
        for character in rank:
            if files >= 8:
                return "each rank must have eight files"
            if character in "12345678":
                files += int(character)
            elif character.lower() in "pnbrqk":
                files += 1
            else:
                return "unknown piece letter in FEN"
        if files != 8:
            return "each rank must have eight files"
    board = chess.Board(None)
    board.set_board_fen(placement)
    board.turn = chess.WHITE if color == "w" else chess.BLACK
    kings = {c: list(board.pieces(chess.KING, c)) for c in chess.COLORS}
    if len(kings[chess.WHITE]) != 1 or len(kings[chess.BLACK]) != 1:
        return "FEN must have exactly one king for each color"
    if chess.square_distance(kings[chess.WHITE][0], kings[chess.BLACK][0]) <= 1:
        return "a position cannot have adjacent kings"
    if board.is_attacked_by(board.turn, kings[not board.turn][0]):
        return "the color that is not the side to move cannot be in check"
    if any(chess.square_rank(s) in (0, 7) for s in board.pieces(chess.PAWN, chess.WHITE) | board.pieces(chess.PAWN, chess.BLACK)):
        return "a position cannot have a pawn on rank 1 or rank 8"
    if excess_material(board):
        return "a position cannot have excess material"
    homes = {"K": (chess.E1, chess.H1, chess.WHITE), "Q": (chess.E1, chess.A1, chess.WHITE),
             "k": (chess.E8, chess.H8, chess.BLACK), "q": (chess.E8, chess.A8, chess.BLACK)}
    for letter in castling.replace("-", ""):
        king, rook, side = homes[letter]
        if board.piece_at(king) != chess.Piece(chess.KING, side) or board.piece_at(rook) != chess.Piece(chess.ROOK, side):
            return "castling rights require the king and rook on their home squares"
    if en_passant != "-":
        target = chess.parse_square(en_passant)
        mover = not board.turn
        step = 8 if mover == chess.WHITE else -8
        origin, destination = target - step, target + step
        if board.piece_at(target) or board.piece_at(origin) or board.piece_at(destination) != chess.Piece(chess.PAWN, mover):
            return "en passant requires a pawn on its destination and empty origin and target squares"
    return None


def set_position(words, number):
    """The position of an accepted `position` command, or Refused."""
    if words[:1] == ["startpos"]:
        board = chess.Board()
        rest = words[1:]
    elif words[:1] == ["fen"]:
        fields = words[1:7]
        rest = words[7:]
        if len(fields) < 6 or "moves" in fields:
            raise Refused(number, "a FEN of fewer than six fields")
        if fields[2] != "-" and not re.fullmatch(r"K?Q?k?q?", fields[2]):
            raise Refused(number, f"castling field {fields[2]!r} is not - or KQkq letters")
        error = fisher_fen_error(fields)
        if error:
            raise Refused(number, f"a FEN fisher rejects ({error}), keeping its position")
        try:
            board = chess.Board(" ".join(fields))
        except ValueError as error:
            raise Refused(number, f"python-chess rejects the FEN: {error}")
        if not board.is_valid() or excess_material(board):
            raise Refused(number, "a position fisher rejects")
        if board.fen() != " ".join(fields):
            raise Refused(number, f"python-chess reads the FEN as {board.fen()!r}")
    else:
        raise Refused(number, "position without startpos or fen")
    if rest:
        if rest[0] != "moves":
            raise Refused(number, f"{rest[0]!r} where the exact word moves stands")
        for text in rest[1:]:
            if not MOVE.match(text):
                raise Refused(number, f"move {text!r} is not lowercase UCI")
            # fisher matches a move by its UCI text (e1g1 castles; e1h1, which
            # python-chess also takes as castling, is an illegal move to
            # fisher), so compare with the legal moves' own UCI strings.
            legal = {move.uci(): move for move in board.legal_moves}
            if text not in legal:
                raise Refused(number, f"move {text} is not one of fisher's legal moves")
            board.push(legal[text])
    return board


class Search:
    def __init__(self, number, board, depth, multipv):
        self.number = number
        self.board = board
        self.depth = depth
        self.multipv = multipv
        self.records = []  # (line number, match or "terminal", kind)
        self.best = None  # (line number, match)
        self.best_depths = [depth]  # the depths the bestmove may come from


def session_lines(path):
    """The lines of a session as the transcript runner reads them, split at
    LF alone. A CR anywhere is refused: Python's text mode would turn a lone
    CR into a line of its own where the runner's lines() keeps it inside the
    line, so the two could read different records (review of #272)."""
    data = Path(path).read_bytes()
    if b"\r" in data:
        raise Refused(data[: data.index(b"\r")].count(b"\n") + 1, "a CR byte in the session")
    try:
        return data.decode("utf-8").split("\n")
    except UnicodeDecodeError as error:
        raise Refused(0, f"the session is not UTF-8: {error}")


# The options fisher declares (crates/uci/src/lib.rs), with the values it
# accepts; any other value or option, or another spelling, refuses the session.
MULTIPV_RANGE = (1, 255)
# fisher's whole reply to uci, in order (crates/uci/src/session.rs and lib.rs),
# with the runner's version placeholder.
HANDSHAKE = [
    "< id name fisher {version}",
    "< id author Fernando Bandeira",
    "< option name Hash type spin default 16 min 1 max 33554432",
    "< option name Ponder type check default false",
    "< option name MultiPV type spin default 1 min 1 max 255",
    "< option name SyzygyPath type string default <empty>",
    "< option name SyzygyProbeDepth type spin default 1 min 1 max 100",
    "< option name Syzygy50MoveRule type check default true",
    "< option name SyzygyProbeLimit type spin default 7 min 0 max 7",
    "< uciok",
]
HASH_RANGE = (1, 33_554_432)


def read(path):
    """Every search of the session, or Refused."""
    lines = session_lines(path)
    text = "\n".join(lines[:-1] if lines[-1] == "" else lines)
    board = chess.Board()
    multipv = 1
    searches = []
    search = None  # the search whose replies are being read
    ended = False
    closed = False  # after quit or ! eof no command reaches fisher
    # Replies owed to the commands that ask for them, oldest first: "uci"
    # (id, option lines, then uciok) and "isready" (readyok).
    owed = []
    for number, raw in enumerate(text.split("\n"), 1):
        if raw == "" or raw.startswith("#"):
            continue
        if ended:
            raise Refused(number, "a record after the end of the session")
        if raw.startswith("<*"):
            raise Refused(number, "a repeated record")
        if raw.startswith(">CR"):
            raise Refused(number, "a send ended by CR")
        if raw.startswith("> "):
            if search is not None:
                raise Refused(number, "a command sent while a search runs")
            if closed:
                raise Refused(number, "a command after quit or end of input")
            command = raw[2:]
            if "\\" in command or not command or command != command.strip() or "  " in command:
                raise Refused(number, f"a send this script does not split: {command!r}")
            words = command.split(" ")
            if not all(WORD.match(w) for w in words):
                raise Refused(number, f"a send with bytes other than printable ASCII: {command!r}")
            verb = words[0]
            if verb == "uci" and len(words) == 1:
                owed.append(list(HANDSHAKE))
                continue
            if verb == "isready" and len(words) == 1:
                owed.append(["< readyok"])
                continue
            if verb == "quit" and len(words) == 1:
                closed = True
                continue
            if verb == "ucinewgame" and len(words) == 1:
                # Sent while idle it keeps the position (the runner retains
                # it). Whether it keeps the earlier positions is not read
                # here, so a position reached by moves becomes unknown.
                if board is not None and board.move_stack:
                    board = None
                continue
            if verb == "setoption":
                if len(words) == 5 and words[1] == "name" and words[3] == "value":
                    number_value = int(words[4]) if re.fullmatch(r"[1-9][0-9]*", words[4]) else None
                    if words[2] == "MultiPV" and number_value is not None \
                            and MULTIPV_RANGE[0] <= number_value <= MULTIPV_RANGE[1]:
                        multipv = number_value
                        continue
                    if words[2] == "Hash" and number_value is not None \
                            and HASH_RANGE[0] <= number_value <= HASH_RANGE[1]:
                        continue
                    if words[2] == "Ponder" and words[4] in ("true", "false"):
                        continue
                raise Refused(number, f"setoption this script does not follow: {command!r}")
            if verb == "position":
                board = set_position(words[1:], number)
                continue
            if verb == "go":
                if owed:
                    raise Refused(number, f"a go before the reply {owed[0][0]!r}")
                if len(words) == 1:
                    depth = DEFAULT_DEPTH
                elif len(words) == 3 and words[1] == "depth" and re.fullmatch(r"[1-9][0-9]?", words[2]):
                    depth = int(words[2])
                else:
                    raise Refused(number, f"a go other than go or go depth N: {command!r}")
                if board is None:
                    raise Refused(number, "a go from a position ucinewgame left unknown")
                search = Search(number, board.copy(stack=True), depth, multipv)
                searches.append(search)
                continue
            raise Refused(number, f"a command this script does not follow: {command!r}")
        if raw.startswith("< "):
            if raw.startswith("< info string"):
                raise Refused(number, "an info string reply: the engine may have rejected a command")
            info = INFO.match(raw)
            if info:
                if search is None:
                    raise Refused(number, "a searched record outside a search")
                for field in ("nps", "time"):
                    if info.group(field) != "{" + field + "}":
                        raise Refused(number, f"a literal {field}")
                if info.group("seldepth") not in (None, "{seldepth}"):
                    raise Refused(number, "a literal seldepth")
                search.records.append((number, info))
                continue
            if TERMINAL.match(raw):
                if search is None:
                    raise Refused(number, "a depth-0 record outside a search")
                search.records.append((number, raw))
                continue
            best = BEST.match(raw)
            if best:
                if search is None:
                    raise Refused(number, "a bestmove outside a search")
                search.best = (number, best)
                search = None
                continue
            if QUIET_REPLY.match(raw):
                if search is not None:
                    raise Refused(number, "a reply inside a search")
                # Each reply is the next line owed to the oldest command still
                # owed one: fisher's whole handshake after uci, in order, and
                # readyok after isready.
                if not owed or owed[0][0] != raw:
                    expected = owed[0][0] if owed else "nothing"
                    raise Refused(number, f"{raw!r} answers no command sent (expected {expected})")
                owed[0].pop(0)
                if not owed[0]:
                    owed.pop(0)
                continue
            raise Refused(number, f"a reply this script does not read: {raw!r}")
        if raw in ("! eof", "! exit", "! fail"):
            if search is not None:
                raise Refused(number, "the session ends while a search runs")
            if raw == "! eof":
                closed = True
            else:
                ended = True
            continue
        raise Refused(number, f"a record this script does not read: {raw!r}")
    if search is not None:
        raise Refused(search.number, "a search without bestmove")
    if owed:
        raise Refused(0, f"no reply {owed[0][0]!r}")
    for search in searches:
        check_shape(search)
    return searches


def check_shape(search):
    legal = list(search.board.legal_moves)
    if not legal:
        if len(search.records) != 1 or isinstance(search.records[0][1], re.Match) \
                or search.best[1].group("move") != "0000" or search.best[1].group("ponder"):
            raise Refused(search.number, "a root with no legal move needs depth 0 and bestmove 0000")
        return
    width = min(search.multipv, len(legal))
    expected = [(d, k) for d in range(1, search.depth + 1) for k in range(1, width + 1)]
    found = []
    for number, info in search.records:
        if not isinstance(info, re.Match):
            raise Refused(number, "a depth-0 record at a root with legal moves")
        found.append((int(info.group("depth")), int(info.group("multipv"))))
    if found != expected:
        raise Refused(search.number, f"the go's records are depth, multipv {found}, not {expected}")
    if search.best[1].group("move") == "0000":
        raise Refused(search.best[0], "bestmove 0000 at a root with legal moves")


# ---------------------------------------------------------------------------
# Sessions restaged from positions settled by hand (--plan).

PLAN_FIELDS = ("session", "first", "last", "position", "moves", "multipv", "bestmove depths", "why")


def read_plan(path):
    """{session: [row, ...]} from a plan: one row a search, tab-separated."""
    plan = {}
    for number, raw in enumerate(Path(path).read_text(encoding="utf-8").split("\n"), 1):
        if not raw or raw.startswith("#"):
            continue
        fields = raw.split("\t")
        if len(fields) != len(PLAN_FIELDS):
            raise SystemExit(f"{path}:{number}: {len(fields)} fields, not {len(PLAN_FIELDS)}")
        row = dict(zip(PLAN_FIELDS, fields))
        row["line"] = number
        plan.setdefault(row["session"], []).append(row)
    return plan


def searched_line(raw):
    return raw.startswith("< info depth") or raw.startswith("<* ") or raw.startswith("< bestmove")


def literal_in(raw):
    """Whether a searched or bestmove record holds a value the evaluation sets."""
    if raw.startswith("< bestmove"):
        # bestmove 0000 too: it says the position has no legal move.
        return raw != "< bestmove {legal}"
    if TERMINAL.match(raw):
        # A terminal score says checkmate or stalemate, so it needs the
        # position a row establishes (values review of #276).
        return True
    return bool(re.search(r" score (?:cp|mate) ", raw) or re.search(r" nodes [0-9]", raw)
                or re.search(r" seldepth [0-9]", raw) or not raw.endswith(" pv {pv}"))


def read_planned(path, rows):
    """The searches of a session whose positions a plan settles, or Refused.

    Each row names the lines of one search, its position, its MultiPV and the
    depths its bestmove may come from. Every record with a literal searched
    value must fall inside a row; nothing outside one is touched."""
    lines = session_lines(path)
    ranges = []
    searches = []
    for row in rows:
        first, last = int(row["first"]), int(row["last"])
        if not 1 <= first <= last <= len(lines):
            raise Refused(first, f"plan line {row['line']}: lines {first} to {last} are not in the session")
        if any(not (last < a or first > b) for a, b in ranges):
            raise Refused(first, f"plan line {row['line']}: overlaps another row")
        ranges.append((first, last))
        words = row["position"].split(" ")
        if row["moves"] != "-":
            words += ["moves"] + row["moves"].split(" ")
        board = set_position(words, first)
        multipv = int(row["multipv"])
        depths = row["bestmove depths"]
        search = Search(first, board, 0, multipv)
        if depths == "-":
            search.best_depths = []
        elif depths == "any":
            # No depth is known (a clock or an infinite search); only a root
            # with one legal move settles the bestmove at every depth.
            if board.legal_moves.count() != 1:
                raise Refused(first, f"plan line {row['line']}: any depth, but more than one legal move")
            search.best_depths = [1]
        else:
            low, _, high = depths.partition("-")
            search.best_depths = list(range(int(low), int(high or low) + 1))
        width = min(multipv, board.legal_moves.count())
        for number in range(first, last + 1):
            raw = lines[number - 1]
            if "tbhits" in raw:
                raise Refused(number, "a tbhits field")
            if search.best is not None and (INFO.match(raw) or TERMINAL.match(raw) or BEST.match(raw)
                                            or raw.startswith("<* ")):
                # The row's search ended at its bestmove (values review of #276),
                # a repeated record too (third review of #276).
                raise Refused(number, "a searched record after the row's bestmove")
            if raw.startswith("<* "):
                if literal_in(raw) or re.search(r" seldepth [0-9]", raw):
                    raise Refused(number, "a literal in a repeated record")
                continue
            info = INFO.match(raw)
            if info:
                for field in ("nps", "time"):
                    if info.group(field) != "{" + field + "}":
                        raise Refused(number, f"a literal {field}")
                if int(info.group("multipv")) > width:
                    raise Refused(number, f"multipv {info.group('multipv')} of {width} variations")
                search.records.append((number, info))
                continue
            if TERMINAL.match(raw):
                if board.legal_moves.count():
                    raise Refused(number, "a depth-0 record at a root with legal moves")
                search.records.append((number, raw))
                continue
            best = BEST.match(raw)
            if best:
                if not board.legal_moves.count() and raw != "< bestmove 0000":
                    # As check_shape requires: restage() writes the terminal
                    # score alone and never reads this move (third review of #276).
                    raise Refused(number, "a root with no legal move needs bestmove 0000")
                if best.group("move") == "0000" and board.legal_moves.count():
                    raise Refused(number, "bestmove 0000 at a root with legal moves")
                if search.best is not None:
                    raise Refused(number, "two bestmove replies in one row")
                # 0000 at a root with no legal move depends on no depth.
                if literal_in(raw) and best.group("move") != "0000" and not search.best_depths:
                    raise Refused(number, "a literal bestmove where the plan names no depth")
                search.best = (number, best)
                continue
            if searched_line(raw):
                raise Refused(number, f"a searched record this script does not read: {raw!r}")
        searches.append(search)
    for number, raw in enumerate(lines, 1):
        if searched_line(raw) and literal_in(raw) and not any(a <= number <= b for a, b in ranges):
            raise Refused(number, "a literal searched value outside every row of the plan")
        if "tbhits" in raw:
            raise Refused(number, "a tbhits field")
    return searches


# ---------------------------------------------------------------------------
# Deriving the values.


class Change:
    def __init__(self, number, old, new, reasons):
        self.number = number
        self.old = old
        self.new = new
        self.reasons = reasons


def restage(search, changes, mentions):
    board = search.board
    if not list(board.legal_moves):
        # A root with no legal move: checkmate is mate 0, stalemate cp 0
        # (D41), whatever the evaluation. A wrong one is written right.
        new = "< info depth 0 score " + ("mate 0" if board.is_check() else "cp 0")
        for number, old in search.records:
            if new != old:
                changes.append(Change(number, old, new, [f"terminal {old[2:]} -> {new[2:]}"]))
        return
    rules = Rules(len(board.move_stack))
    single = board.legal_moves.count() == 1
    by_depth = {}

    def at(depth):
        if depth not in by_depth:
            by_depth[depth] = best_first(root_moves(board, depth))
        return by_depth[depth]

    for number, info in search.records:
        depth = int(info.group("depth"))
        k = int(info.group("multipv"))
        ranked = at(depth)
        place = ranked[k - 1]
        tied = [root for root in ranked if root.score == place.score]
        line = info.group(0)
        reasons = []
        old_score = info.group("score")
        if old_score != "{score}":
            new_score = R.uci_score(place.score)
            if new_score != old_score:
                line = line.replace(f" score {old_score} ", f" score {new_score} ", 1)
                reasons.append(f"score {old_score} -> {new_score}")
                mentions.add(old_score)
        old_pv = info.group("pv")
        if old_pv != "{pv}":
            unique = len(tied) == 1 and len(place.variations) == 1
            new_pv = " ".join(m.uci() for m in place.variations[0]) if unique else "{pv}"
            if new_pv != old_pv:
                line = line[: line.rindex(" pv ")] + " pv " + new_pv
                why = "" if unique else (" (tied root moves)" if len(tied) > 1 else " (several variations)")
                reasons.append(f"pv {old_pv} -> {new_pv}{why}")
                mentions.update(old_pv.split())
        old_seldepth = info.group("seldepth")
        if old_seldepth not in (None, "{seldepth}"):
            # Only a plan lets a literal seldepth through (read refuses it).
            quiet = all(horizon_quiet(board, rules, d) for d in range(1, depth + 1))
            low, high = leaf_plies(board, rules, depth)
            if quiet and low == high:
                if str(high) != old_seldepth:
                    raise Refused(number, f"literal seldepth {old_seldepth}, but every leaf lies at ply {high}")
            else:
                line = line.replace(f" seldepth {old_seldepth} ", " seldepth {seldepth} ", 1)
                reasons.append(f"seldepth {old_seldepth} -> {{seldepth}} (leaves at plies {low} to {high}"
                               f"{'' if quiet else ', or a horizon that is not quiet'})")
        old_nodes = info.group("nodes")
        if old_nodes != "{nodes}":
            settled = (depth == 1 or (depth == 2 and single)) and all(
                horizon_quiet(board, rules, d) for d in range(1, depth + 1))
            if settled:
                count = sum(node_count(board, rules, d, 0) for d in range(1, depth + 1))
                if str(count) != old_nodes:
                    raise Refused(number, f"literal nodes {old_nodes}, but the search without cutoffs counts {count}")
            else:
                line = line.replace(f" nodes {old_nodes} ", " nodes {nodes} ", 1)
                reasons.append(f"nodes {old_nodes} -> {{nodes}} (D145 or the order of cutoffs)")
        if reasons:
            changes.append(Change(number, info.group(0), line, reasons))

    if search.best is None:
        return
    number, best = search.best
    old = best.group(0)
    move, ponder = best.group("move"), best.group("ponder")
    if move == "{legal}":
        if ponder:
            raise Refused(number, "a literal ponder move after {legal}")
        return
    # The bestmove comes from the last finished depth. Where a plan leaves
    # that depth open within a range, a literal needs the same answer at each.
    chosen, seconds = set(), set()
    for depth in search.best_depths:
        ranked = at(depth)
        top = [root for root in ranked if root.score == ranked[0].score]
        chosen.add(top[0].move if len(top) == 1 else None)
        if len(top) == 1 and ponder:
            found = second_moves(board, rules, depth, top[0])
            seconds.add(found[0] if found is not None and len(found) == 1 else None)
    depths = describe_depths(search.best_depths)
    if len(chosen) == 1 and None not in chosen:
        new = f"< bestmove {next(iter(chosen)).uci()}"
        if ponder and len(seconds) == 1 and None not in seconds:
            new += f" ponder {next(iter(seconds)).uci()}"
    else:
        new = "< bestmove {legal}"
    if new != old:
        changes.append(Change(number, old, new, [f"bestmove at depth {depths}: {old[2:]} -> {new[2:]}"]))
        mentions.add(move)
        if ponder:
            mentions.add(ponder)


def describe_depths(depths):
    return str(depths[0]) if len(depths) == 1 else f"{depths[0]} to {depths[-1]}"


def second_moves(board, rules, depth, root):
    """The second moves of every variation of the root move, or None if a
    variation has only one move or there are too many to list."""
    board.push(root.move)
    try:
        found = lines(board, rules, depth - 1, 1, -root.score, PONDER_CAP)
    finally:
        board.pop()
    if len(found) >= PONDER_CAP or any(not line for line in found):
        return None
    return sorted({line[0] for line in found}, key=lambda m: m.uci())


# ---------------------------------------------------------------------------
# The check of the search with cutoffs against reference.py's.


def self_test(board, depth):
    """Raises if any root move's score or variations differ from reference.py."""
    # reference.py's own D119, and D121 from ../past-the-horizon/
    # second-occurrence.py, written apart from this script, so that an error
    # in Rules shows as a difference rather than in both (review of #272).
    import importlib.util
    spec = importlib.util.spec_from_file_location(
        "second_occurrence", HERE.parent / "past-the-horizon" / "second-occurrence.py")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    root = len(board.move_stack)
    original = R.drawn_by_rule

    def drawn(position):
        return original(position) or module.second_occurrence(position, root)

    R.drawn_by_rule = drawn
    R.PAST_THE_HORIZON = True
    try:
        expected, _ = R.root(board, depth, None)
    finally:
        R.drawn_by_rule = original
    mine = root_moves(board, depth)
    for (score, move, variations), root in zip(expected, mine):
        assert move == root.move
        if score != root.score or variations != root.variations:
            raise AssertionError(
                f"{board.fen()} after {[m.uci() for m in board.move_stack]} depth {depth} {move.uci()}: "
                f"reference.py {score} {[' '.join(m.uci() for m in v) for v in variations]}, "
                f"here {root.score} {[' '.join(m.uci() for m in v) for v in root.variations]}")


def main():
    use_evaluation(EVALUATION)
    plan = read_plan(PLAN) if PLAN else {}
    refused = 0
    for path in PATHS:
        name = Path(path).resolve().relative_to(SESSIONS.resolve()).as_posix()
        try:
            searches = read_planned(path, plan[name]) if name in plan else read(path)
            changes = []
            mentions = set()
            for search in searches:
                restage(search, changes, mentions)
                if SELF_TEST and list(search.board.legal_moves):
                    # reference.py plays every move: depth 3 only where few
                    # pieces keep that within minutes (D152).
                    small = len(search.board.piece_map()) <= 12
                    deepest = max([search.depth, *search.best_depths,
                                   *(int(info.group("depth")) for _, info in search.records)])
                    self_test(search.board, min(deepest, 3 if small else 2))
        except Refused as refusal:
            refused += 1
            print(f"REFUSED {path}: {refusal}")
            continue
        except Exception as error:  # noqa: BLE001 - one bad session must not stop the batch
            refused += 1
            print(f"REFUSED {path}: an error this script did not expect: {error!r}")
            continue
        how = "ACCEPTED by the plan" if name in plan else "ACCEPTED"
        print(f"{how} {path}: {len(searches)} searches, {len(changes)} records change")
        for change in changes:
            print(f"  {change.number}: {'; '.join(change.reasons)}")
            print(f"      - {change.old}")
            print(f"      + {change.new}")
        lines_of = session_lines(path)
        for number, raw in enumerate(lines_of, 1):
            if raw.startswith("#") and changes:
                said = [m for m in sorted(mentions) if re.search(r"(?<![\w-])" + re.escape(m) + r"(?![\w])", raw)]
                if said:
                    print(f"  PROSE {number}: mentions {', '.join(said)}: {raw}")
        if WRITE and changes:
            for change in changes:
                assert lines_of[change.number - 1] == change.old
                lines_of[change.number - 1] = change.new
            target = Path(WRITE) / name
            target.parent.mkdir(parents=True, exist_ok=True)
            target.write_text("\n".join(lines_of), encoding="utf-8")
            print(f"  WROTE {target}")
    if refused:
        print(f"{refused} of {len(PATHS)} sessions refused; nothing of them written")
        sys.exit(1)


if __name__ == "__main__":
    main()
