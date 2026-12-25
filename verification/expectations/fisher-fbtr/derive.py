"""Derives the ranked root reports of fisher-fbtr without running fisher.

Written on 2026-12-25 for fisher-fbtr.1 by an author who writes neither the
verifier nor the fix (fisher-r6y D192), on python-chess 1.11.2. No value comes
from fisher's output. README.md says what the values mean.

From the repository root, with PROBE built as README.md says:

    python3 -I verification/expectations/fisher-fbtr/derive.py PROBE --check
    python3 -I verification/expectations/fisher-fbtr/derive.py PROBE --controls
    python3 -I verification/expectations/fisher-fbtr/derive.py PROBE --stockfish STOCKFISH
    python3 -I verification/expectations/fisher-fbtr/derive.py PROBE OUT

--check compares the four .tsv files with the committed ones byte for byte.
--controls derives them again under one wrong rule at a time. --stockfish asks
Stockfish 19 for the mate distances. The last form writes the files into OUT.
Every check of the derivation runs first in each form.
"""

import hashlib
import importlib.util
from pathlib import Path
import subprocess
import sys

import chess
import chess.syzygy

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent
EXPECTATIONS = HERE.parent
FIXTURE = EXPECTATIONS.parent / "fixtures" / "syzygy"
FILES = ("roots.tsv", "moves.tsv", "sessions.tsv", "reports.tsv")
MAX_DTZ = 1 << 18  # Stockfish 19, src/syzygy/tbprobe.cpp
TABLE = 20_000  # D154
LOOKED = 6  # plies the enumeration of forced mates looks at
COMPARED = 4  # deepest depth compared with plain minimax

PARENT = "4Q3/8/8/8/8/1Kp5/8/k7 b - - 96 80"
# id: (FEN, where it is from)
ROOTS = {
    "parent": (PARENT, "fisher-fbtr"),
    "parent-95": (PARENT.replace(" 96 ", " 95 "), "parent, halfmove clock 95"),
    "parent-98": (PARENT.replace(" 96 ", " 98 "), "parent, halfmove clock 98"),
    "parent-mirror": (chess.Board(PARENT).mirror().fen(), "parent with the colors exchanged"),
    "forced-in-two": ("8/8/8/8/7Q/2p5/8/k1K5 b - - 96 80", "composed: both root moves are mated in two plies"),
    "defence-lasts": ("5Q2/8/8/8/8/2Kp4/8/2k5 b - - 96 80", "composed: the lower rank lasts two plies longer"),
    "capture-ends-it": ("8/8/Q7/8/8/5Kpk/8/8 b - - 96 80", "composed: the checkmating move is a capture"),
    "forced-in-four": ("1r6/8/8/8/8/2k5/K7/8 w - - 0 1", "random-3:252"),
    "forced-in-six": ("4K3/8/2k5/5q2/8/8/8/8 w - - 0 1", "random-3:703"),
    "one-move": ("7k/8/R6K/8/8/8/8/8 b - - 0 1", "../go-mate/README.md, forced, mated in two"),
    "drawn-first": ("8/8/8/8/8/1Q1K4/1k6/8 b - - 0 1", "composed: taking the queen draws"),
    "won-in-one": ("8/8/8/8/8/3k4/6q1/2K5 b - - 0 1", "random-3:43"),
    "won-in-two": ("7k/4R3/5K2/8/8/8/8/8 w - - 0 1", "random-3:295"),
}
# Table settings: (DTZ files used to rank, ranked, fifty-move rule).
SETTINGS = {
    "dtz": (True, True, True),
    "wdl": (False, True, True),
    "rule-off": (True, True, False),
    "limit-3": (True, False, True),
    "none": (False, False, True),
}
# id: (root, setting, MultiPV, go command). `played` replaces the FEN by an
# earlier position and the move that leads to the root.
SESSIONS = [
    ("parent-depth-2", "parent", "dtz", 1, "depth 2"),
    ("parent-later-depths", "parent", "dtz", 1, "depth 6"),
    ("parent-mate-1", "parent", "dtz", 1, "mate 1 depth 5"),
    ("parent-mate-2", "parent", "dtz", 1, "mate 2 depth 6"),
    ("parent-multipv", "parent", "dtz", 2, "depth 4"),
    ("parent-both-listed", "parent", "dtz", 1, "depth 4 searchmoves a1b1 c3c2"),
    ("parent-a1b1-listed", "parent", "dtz", 1, "depth 4 searchmoves a1b1"),
    ("parent-a1b1-mate-1", "parent", "dtz", 1, "mate 1 depth 5 searchmoves a1b1"),
    ("parent-c3c2-listed", "parent", "dtz", 1, "depth 4 searchmoves c3c2"),
    ("parent-c3c2-mate-2", "parent", "dtz", 1, "mate 2 depth 6 searchmoves c3c2"),
    ("parent-played", "parent", "dtz", 1, "depth 2"),
    ("parent-rule-off", "parent", "rule-off", 1, "depth 3"),
    ("parent-wdl-files", "parent", "wdl", 1, "depth 4"),
    ("parent-limit-3", "parent", "limit-3", 1, "depth 4"),
    ("parent-no-tables", "parent", "none", 1, "depth 4"),
    ("parent-no-tables-mate-1", "parent", "none", 1, "mate 1 depth 4"),
    ("parent-95-depth-4", "parent-95", "dtz", 1, "depth 4"),
    ("parent-95-mate-2", "parent-95", "dtz", 1, "mate 2 depth 6"),
    ("parent-98-depth-3", "parent-98", "dtz", 1, "depth 3"),
    ("parent-mirror-depth-4", "parent-mirror", "dtz", 1, "depth 4"),
    ("parent-mirror-mate-1", "parent-mirror", "dtz", 1, "mate 1 depth 5"),
    ("forced-in-two-multipv", "forced-in-two", "dtz", 2, "depth 4"),
    ("forced-in-two-mate-1", "forced-in-two", "dtz", 1, "mate 1 depth 4"),
    ("defence-lasts-depth-6", "defence-lasts", "dtz", 1, "depth 6"),
    ("defence-lasts-mate-2", "defence-lasts", "dtz", 1, "mate 2 depth 5"),
    ("defence-lasts-multipv", "defence-lasts", "dtz", 3, "depth 6"),
    ("defence-lasts-top-rank-listed", "defence-lasts", "dtz", 1, "depth 5 searchmoves c1b1 c1d1"),
    ("capture-ends-it-depth-5", "capture-ends-it", "dtz", 1, "depth 5"),
    ("forced-in-four-depth-6", "forced-in-four", "dtz", 1, "depth 6"),
    ("forced-in-four-mate-2", "forced-in-four", "dtz", 1, "mate 2 depth 5"),
    ("forced-in-four-listed", "forced-in-four", "dtz", 1, "mate 2 depth 5 searchmoves a2a1"),
    ("forced-in-six-multipv", "forced-in-six", "dtz", 2, "depth 6"),
    ("one-move-mate-2", "one-move", "dtz", 1, "mate 2 depth 6"),
    ("drawn-first-multipv", "drawn-first", "dtz", 3, "depth 3"),
    ("won-in-one-mate-1", "won-in-one", "dtz", 1, "mate 1 depth 3"),
    ("won-in-two-depth-4", "won-in-two", "dtz", 1, "depth 4"),
    ("won-in-two-mate-2", "won-in-two", "dtz", 1, "mate 2 depth 5"),
]
PLAYED = {"parent-played": ("8/4Q3/8/8/8/1Kp5/8/k7 w - - 95 80", "e7e8")}


def need(condition, text):
    if not condition:
        raise SystemExit(f"{text}; nothing written")


def check_sources():
    """The merged inputs of sources.sha256, the tables, and the positions taken from merged files."""
    for line in (HERE / "sources.sha256").read_text().splitlines():
        digest, name = line.split("  ")
        need(hashlib.sha256((HERE / name).read_bytes()).hexdigest() == digest, f"{name} changed")
    listed = dict(reversed(line.split("  ")) for line in (FIXTURE / "SHA256SUMS").read_text().splitlines())
    files = {p.name for p in FIXTURE.iterdir() if p.suffix in (".rtbw", ".rtbz")}
    need(files == {n for n in listed if "/" not in n}, "the fixture's tables are not those of its SHA256SUMS")
    for name in files:
        need(hashlib.sha256((FIXTURE / name).read_bytes()).hexdigest() == listed[name], f"{name} changed")
    random_3 = (EXPECTATIONS / "syzygy" / "random-3.tsv").read_text()
    for fen, source in ROOTS.values():
        need(chess.Board(fen).is_valid(), f"{fen} is not valid")
        need(not source.startswith("random-3:") or f"\n{source}\t{fen}\t" in random_3, f"{source} is not {fen}")


def load_reference():
    """Plain minimax with the tables and D198: ../halfmove-clock-reuse/tables.py."""
    spec = importlib.util.spec_from_file_location("merged_tables", EXPECTATIONS / "halfmove-clock-reuse" / "tables.py")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module.REFERENCE


class Witnesses:
    """python-chess and shakmaty-syzygy on the fixture's tables. They must agree."""

    def __init__(self, probe):
        self.probe, self.known = probe, {}
        self.tables = chess.syzygy.open_tablebase(str(FIXTURE))

    def ask(self, board):
        fen = board.fen()
        if fen not in self.known:
            answer = self.tables.probe_wdl(board), self.tables.probe_dtz(board)
            run = subprocess.run([self.probe, str(FIXTURE)], input=fen + "\n", capture_output=True, text=True)
            need(run.returncode == 0 and run.stdout.rstrip("\n") == "\t".join([fen, *map(str, answer)]),
                 f"the witnesses disagree on {fen}: {answer} and {run.stdout!r}")
            self.known[fen] = answer
        return self.known[fen]


def sign(number):
    return (number > 0) - (number < 0)


def rank(witnesses, root, move, by_dtz, rule):
    """(WDL after the move, DTZ after it, DTZ from the root, rank, table score).

    Stockfish 19's root_probe and root_probe_wdl, tbprobe.cpp lines 1790 to
    1902 at edb0d9db6731067ec50ce619ff372b463bc4dd5d. The scores are D154's.
    """
    clock = root.halfmove_clock
    pieces = len(root.piece_map())
    minor_only = not (root.pawns | root.rooks | root.queens)
    distance_ranks = pieces == 3 and not root.pawns or pieces == 4 and minor_only
    child = root.copy()
    child.push(move)
    wdl, after = witnesses.ask(child)
    drawn = child.halfmove_clock >= 100 and not child.is_checkmate()
    if not by_dtz:
        value = 0 if drawn else -wdl
        order = {-2: -MAX_DTZ, -1: -MAX_DTZ + 101, 0: 0, 1: MAX_DTZ - 101, 2: MAX_DTZ}[value]
        return wdl, after, None, order, TABLE * sign(value) if abs(value) == 2 else value
    if child.halfmove_clock == 0:
        dtz = {-2: -1, -1: -101, 0: 0, 1: 101, 2: 1}[-wdl]
    elif rule and drawn:
        dtz = 0
    elif child.is_checkmate():
        dtz = 1
    else:
        dtz = -after - sign(after)
    far, tie = abs(dtz), abs(dtz) if distance_ranks else 0
    if dtz > 0:
        order = MAX_DTZ - tie if far + clock <= 99 else MAX_DTZ // 2 - far - clock
    elif dtz < 0:
        order = -MAX_DTZ + tie if 2 * far + clock < 100 else -MAX_DTZ // 2 + far + clock
    else:
        order = 0
    return wdl, after, dtz, order, sign(dtz) * (TABLE if not rule or far + clock <= 100 else 1)


class Mates:
    """Forced mates by enumerating every legal move, with the draws by rule (D119)."""

    def __init__(self):
        self.known = {}

    def plies(self, board, limit, winner):
        """The plies to the checkmate `winner` forces within `limit`, the other color lasting longest, or None."""
        if board.is_checkmate():
            return 0 if board.turn != winner else None
        if limit == 0 or board.halfmove_clock >= 100 or board.is_insufficient_material():
            return None
        key = (board.fen(), limit, winner)
        if key not in self.known:
            replies = []
            for move in list(board.legal_moves):
                board.push(move)
                replies.append(self.plies(board, limit - 1, winner))
                board.pop()
                if board.turn != winner and replies[-1] is None:
                    break
            if board.turn == winner:
                found = min((r for r in replies if r is not None), default=None)
            else:
                found = None if not replies or None in replies else max(replies)
            self.known[key] = None if found is None else found + 1
        return self.known[key]

    def after(self, root, move):
        """Plies from the root to the forced mate after `move`: negative when the root's color is mated."""
        child = root.copy()
        child.push(move)
        for winner in chess.COLORS:
            plies = self.plies(child, LOOKED - 1, winner)
            if plies is not None:
                return (plies + 1) * (1 if winner == root.turn else -1)
        return None

    def lines(self, board, plies, winner):
        """Every line of best play that mates in exactly `plies`."""
        if plies == 0:
            return [()]
        found = []
        for move in list(board.legal_moves):
            board.push(move)
            if self.plies(board, plies - 1, winner) == plies - 1:
                found += [(move.uci(), *rest) for rest in self.lines(board, plies - 1, winner)]
            board.pop()
        return found


def uci_mate(plies):
    return f"mate {(plies + 1) // 2}" if plies > 0 else f"mate -{-plies // 2}"


def qualifies(ranks, plies, place):
    """Q5 (fisher-fbtr, 2026-12-25): the first line, a losing mate, and eligible moves of different ranks."""
    return place == 1 and plies < 0 and len(set(ranks.values())) > 1


class Rule:
    """The rule Q5 sets. --controls replaces one part of it at a time."""

    applies = staticmethod(lambda ranks, plies, place, context: qualifies(ranks, plies, place))
    shorten = staticmethod(lambda line: line[:-1])
    keeps_score = False
    stops_when_hidden = False
    cuts_past_depth = False


class Derivation:
    def __init__(self, probe):
        check_sources()
        self.witnesses, self.mates, self.reference = Witnesses(probe), Mates(), load_reference()
        self.minimax, self.facts = {}, {}
        for root, setting in dict.fromkeys((s[1], s[2]) for s in SESSIONS):
            self.facts[root, setting] = self.root_moves(root, setting)
        for (root, setting) in self.facts:
            self.compare_mates(root, setting)

    def root_moves(self, name, setting):
        root = chess.Board(ROOTS[name][0])
        by_dtz, ranked, rule = SETTINGS[setting]
        return {
            move.uci(): (rank(self.witnesses, root, move, by_dtz, rule) if ranked else None, self.mates.after(root, move))
            for move in root.legal_moves
        }

    def scores(self, name, setting, depth):
        """Plain minimax: {root move: (plies to mate or None, score, its line or None)}."""
        key = name, setting, depth
        if key not in self.minimax:
            by_dtz, _, rule = SETTINGS[setting]
            directories = [] if setting == "none" else [str(FIXTURE)]
            tables = self.reference.Tables(directories, by_dtz, rule50=rule, limit=3 if setting == "limit-3" else 7)
            self.minimax[key] = {}
            for score, move, line in self.reference.root_scores(chess.Board(ROOTS[name][0]), depth, tables):
                plies = self.reference.MATE - abs(score)
                mate = plies * sign(score) if plies < 1000 else None
                self.minimax[key][move.uci()] = mate, score, tuple(m.uci() for m in line) if line else None
        return self.minimax[key]

    def compare_mates(self, name, setting):
        """The enumeration and plain minimax find the same mates inside the depth."""
        for depth in range(1, COMPARED + 1):
            for move, (mate, _, _) in self.scores(name, setting, depth).items():
                known = self.facts[name, setting][move][1]
                inside = [plies if plies is not None and abs(plies) <= depth else None for plies in (mate, known)]
                need(inside[0] == inside[1], f"{name} {setting} {move}: {mate} and {known} at depth {depth}")

    def order(self, name, setting, depth, eligible):
        """Eligible root moves, best first, in groups that rank and score do not separate."""
        facts = self.facts[name, setting]
        ranks = {m: facts[m][0][3] if facts[m][0] else 0 for m in eligible}
        groups = []
        for value in sorted(set(ranks.values()), reverse=True):
            same = [m for m in eligible if ranks[m] == value]
            if depth <= COMPARED:
                raw = {m: self.scores(name, setting, depth)[m][1] for m in same}
            else:
                # Only a mate inside the depth is known, and every other score lies above a losing one.
                raw = {}
                for m in same:
                    plies = facts[m][1]
                    inside = plies is not None and abs(plies) <= depth
                    raw[m] = sign(plies) * (1000 - abs(plies)) if inside else 0
            for score in sorted(set(raw.values()), reverse=True):
                groups.append([m for m in same if raw[m] == score])
        return groups

    def report(self, name, setting, depth, place, eligible, multipv, rule):
        """(root move, score, what applies, full lines, lines to show, forced against every eligible move)."""
        facts = self.facts[name, setting]
        moves, first = None, 1
        for tied in self.order(name, setting, depth, eligible):
            if first <= place < first + len(tied):
                moves = tied
            first += len(tied)
        root = chess.Board(ROOTS[name][0])
        ranked = SETTINGS[setting][1]
        plies = {facts[m][1] for m in moves}
        if len(plies) == 1 and None not in plies and abs(min(plies)) <= depth:
            distance = plies.pop()
            full = []
            for move in moves:
                child = root.copy()
                child.push(chess.Move.from_uci(move))
                winner = root.turn if distance > 0 else not root.turn
                full += [(move, *rest) for rest in self.mates.lines(child, abs(distance) - 1, winner)]
            for line in full:
                self.replay(root, line, True)
            every = all(facts[m][1] is not None and distance <= facts[m][1] < 0 for m in eligible)
            forced = "-" if distance > 0 or place > 1 else "yes" if every else "no"
            ranks = {m: facts[m][0][3] if ranked else 0 for m in eligible}
            context = {"facts": facts, "multipv": multipv, "forced": forced, "eligible": eligible,
                       "ranked": ranked, "table": facts[moves[0]][0], "clock": root.halfmove_clock}
            if rule.applies(ranks, distance, place, context):
                shown = list(dict.fromkeys(rule.shorten(line) for line in full))
                for line in shown:
                    if rule is Rule:
                        self.replay(root, line, False)
                score = uci_mate(distance) if rule.keeps_score else f"cp {facts[moves[0]][0][4] if ranked else 0}"
                return moves, score, "shortened", full, shown, forced
            need(rule is not Rule or place > 1 or distance > 0 or forced == "yes", f"{name}: an unproved mate is kept")
            return moves, uci_mate(distance), "kept", full, full, forced
        searched = [self.scores(name, setting, depth)[m] for m in moves] if depth <= COMPARED else []
        beyond = len(searched) == 1 and searched[0][0] is not None and searched[0][2]
        if beyond:
            self.replay(root, searched[0][2], True)
        if ranked:
            score = {facts[m][0][4] for m in moves}
            need(len(score) == 1, f"{name}: tied moves have different table scores")
            if beyond:
                cut = searched[0][2][: depth - 1 if rule.cuts_past_depth and depth > 1 else depth]
                return moves, f"cp {score.pop()}", "cut-to-depth", [searched[0][2]], [cut], "-"
            shown = [(moves[0],)] if depth == 1 and len(moves) == 1 else None
            return moves, f"cp {score.pop()}", "table", None, shown, "-"
        if beyond:
            return moves, uci_mate(searched[0][0]), "kept", [searched[0][2]], [searched[0][2]], "-"
        return moves, None, "search", None, None, "-"

    @staticmethod
    def replay(root, line, ends_in_mate):
        """Every move legal, no draw by rule on the way, and a checkmate at the end or not at all."""
        board = root.copy()
        for index, move in enumerate(line):
            need(chess.Move.from_uci(move) in board.legal_moves, f"{root.fen()}: {move} is illegal in {line}")
            board.push_uci(move)
            need(board.is_checkmate() == (ends_in_mate and index + 1 == len(line)), f"{root.fen()}: checkmate in {line}")
            need(board.is_checkmate() or not (board.halfmove_clock >= 100 or board.is_insufficient_material()),
                 f"{root.fen()}: a draw by rule in {line}")

    def session(self, row, rule=Rule):
        """The reports of every finished depth, then (last depth, why it ends, bestmove, ponder)."""
        identity, name, setting, multipv, go = row
        words = go.split()
        depth_limit = int(words[words.index("depth") + 1])
        mate_limit = int(words[words.index("mate") + 1]) if "mate" in words else 0
        listed = words[words.index("searchmoves") + 1:] if "searchmoves" in words else []
        eligible = [m for m in self.facts[name, setting] if not listed or m in listed]
        need(not listed or len(eligible) == len(listed), f"{identity}: an illegal move is listed")
        rows = []
        for depth in range(1, depth_limit + 1):
            for place in range(1, min(multipv, len(eligible)) + 1):
                rows.append((depth, place, *self.report(name, setting, depth, place, eligible, multipv, rule)))
            _, _, moves, score, what, full, shown, _ = next(r for r in reversed(rows) if r[1] == 1)
            # ../go-mate/README.md: the first finished depth whose first line reports a mate within 2N plies.
            hidden = rule.stops_when_hidden and what == "shortened"
            reported = score is not None and score.startswith("mate") or hidden
            if mate_limit and reported and len(full[0]) <= 2 * mate_limit:
                why = "mate"
                break
        else:
            why = "depth"
        ponders = {line[1] if len(line) > 1 else "none" for line in shown} if shown else set()
        return rows, (depth, why, moves[0] if len(moves) == 1 else "*", ponders.pop() if len(ponders) == 1 else "*")

    def files(self, rule=Rule):
        def join(lines):
            return " | ".join(" ".join(line) for line in lines) if lines else "*"

        header = (
            "# Staged for fisher-fbtr.1 on 2026-12-25 by an author who writes neither the\n"
            "# verifier nor the fix. Dormant: nothing reads this file. Written by derive.py\n"
            "# on python-chess 1.11.2, with shakmaty-syzygy 0.28.1 agreeing on every probe.\n"
            "# README.md says what each column means. No value came from fisher.\n")
        out = {name: [] for name in FILES}
        out["roots.tsv"].append(("root", "fen", "source"))
        out["roots.tsv"] += [(name, *value) for name, value in ROOTS.items()]
        out["moves.tsv"].append(("root", "tables", "move", "wdl-after", "dtz-after", "root-dtz", "rank", "table-score", "mate-plies"))
        for (root, setting), moves in self.facts.items():
            for move, (table, plies) in moves.items():
                cells = ["-" if cell is None else cell for cell in table or [None] * 5]
                out["moves.tsv"].append((root, setting, move, *cells, f">{LOOKED}" if plies is None else plies))
        out["sessions.tsv"].append(("session", "root", "tables", "multipv", "position", "go", "last-depth", "ends-by", "bestmove", "ponder"))
        out["reports.tsv"].append(("session", "depth", "place", "move", "score", "report", "forced", "full-line", "line"))
        for row in SESSIONS:
            identity, root, setting, multipv, go = row
            fen, moves = PLAYED.get(identity, (ROOTS[root][0], ""))
            if moves:
                board = chess.Board(fen)
                board.push_uci(moves)
                need(board.fen().split()[:5] == ROOTS[root][0].split()[:5], f"{identity} does not reach its root")
            reports, end = self.session(row, rule)
            out["sessions.tsv"].append((identity, root, setting, multipv, f"fen {fen}" + (f" moves {moves}" if moves else ""), go, *end))
            for depth, place, moves, score, what, full, shown, forced in reports:
                out["reports.tsv"].append((identity, depth, place, moves[0] if len(moves) == 1 else "*", score or "*", what, forced,
                                           join(full) if full else "-", join(shown)))
        return {name: header + "".join("\t".join(map(str, row)) + "\n" for row in rows) for name, rows in out.items()}


def variant(**parts):
    return type("Variant", (Rule,), {k: staticmethod(v) if callable(v) else v for k, v in parts.items()})


def controls(derivation):
    """Each wrong rule must change the files. Prints the sessions it changes."""
    def among_reported(ranks, plies, place, context):
        best = sorted(ranks.values(), reverse=True)[: context["multipv"]]
        return place == 1 and plies < 0 and len(set(best)) > 1

    def among_legal(ranks, plies, place, context):
        every = {m: f[0][3] if f[0] else 0 for m, f in context["facts"].items()}
        return qualifies(every, plies, place)

    def by_score(ranks, plies, place, context):
        scores = {context["facts"][m][0][4] for m in ranks} if context["ranked"] else {0}
        return place == 1 and plies < 0 and len(scores) > 1

    wrong = {
        "the mate stays": variant(applies=lambda *_: False),
        "the mate stays and its line is cut": variant(keeps_score=True),
        "the table score keeps the full line": variant(shorten=lambda line: line),
        "the last two moves go": variant(shorten=lambda line: line[:-2] or line[:1]),
        "only the root move is shown": variant(shorten=lambda line: line[:1]),
        "one eligible rank is enough": variant(applies=lambda r, p, k, c: c["ranked"] and k == 1 and p < 0),
        "every place is changed": variant(applies=lambda r, p, k, c: p < 0 and len(set(r.values())) > 1),
        "wins are changed too": variant(applies=lambda r, p, k, c: k == 1 and len(set(r.values())) > 1),
        "a forced mate is kept": variant(applies=lambda r, p, k, c: qualifies(r, p, k) and c["forced"] == "no"),
        "ranks of the reported moves only": variant(applies=among_reported),
        "ranks of every legal move": variant(applies=among_legal),
        "table scores compared, not ranks": variant(applies=by_score),
        "a halfmove clock below 96 is left alone": variant(applies=lambda r, p, k, c: qualifies(r, p, k) and c["clock"] >= 96),
        "the hidden mate ends go mate": variant(stops_when_hidden=True),
        "a line cut to the depth loses another move": variant(cuts_past_depth=True),
    }
    right = derivation.files()
    for name, rule in wrong.items():
        files = derivation.files(rule)
        changed = [
            row[0] for row in SESSIONS
            if any([l for l in files[f].splitlines() if l.startswith(row[0] + "\t")]
                   != [l for l in right[f].splitlines() if l.startswith(row[0] + "\t")] for f in FILES[2:])]
        need(changed, f"the wrong rule '{name}' changes nothing")
        print(f"{name}: {len(changed)} of {len(SESSIONS)} sessions change, such as {', '.join(changed[:3])}")


def ask_stockfish(derivation, path):
    """Stockfish 19 without tables, one root move at a time, against the mate distances of moves.tsv."""
    engine = subprocess.Popen([path], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True)

    def send(text):
        engine.stdin.write(text + "\n")
        engine.stdin.flush()

    def until(word):
        lines = []
        while not lines or not lines[-1].startswith(word):
            lines.append(engine.stdout.readline())
            need(lines[-1], "Stockfish ended")
        return lines

    print(engine.stdout.readline().strip())
    asked = 0
    for name in ROOTS:
        facts = next(moves for (root, _), moves in derivation.facts.items() if root == name)
        send(f"position fen {ROOTS[name][0]}")
        fastest = min((plies for _, plies in facts.values() if plies is not None and plies > 0), default=0)
        for move, (_, plies) in facts.items():
            # Of the winning moves only the fastest is asked: after another, Stockfish may settle for a longer mate.
            if plies is None or 0 < fastest < plies:
                continue
            send("ucinewgame")
            send("isready")
            until("readyok")
            send(f"go depth 20 searchmoves {move}")
            info = [l for l in until("bestmove") if " score " in l and "bound" not in l][-1].split()
            answer = " ".join(info[info.index("score") + 1:][:2])
            need(answer == uci_mate(plies), f"Stockfish says {answer} for {name} {move}, not {uci_mate(plies)}")
            asked += 1
    send("quit")
    print(f"{asked} of {asked} mate distances agree")


def main():
    need(chess.__version__ == "1.11.2", f"python-chess {chess.__version__} is not 1.11.2")
    need(len(sys.argv) in (3, 4), "see the usage above")
    derivation = Derivation(sys.argv[1])
    if sys.argv[2] == "--controls":
        controls(derivation)
    elif sys.argv[2] == "--stockfish":
        ask_stockfish(derivation, sys.argv[3])
    elif sys.argv[2] == "--check":
        for name, text in derivation.files().items():
            need((HERE / name).read_bytes() == text.encode(), f"{name} differs")
        print(f"{', '.join(FILES)} are the derivation's, byte for byte")
    else:
        for name, text in derivation.files().items():
            (Path(sys.argv[2]) / name).write_bytes(text.encode())


if __name__ == "__main__":
    main()
