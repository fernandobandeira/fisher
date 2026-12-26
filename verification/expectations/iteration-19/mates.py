"""Mates above seven pieces: what every root move of twelve roots leads to
against all defences, the sessions to play there, and a judge for one report.
Writes root-mates.tsv, sessions.tsv and claims.tsv.

    python3 mates.py [--check]                     write the tables, or compare them
    python3 mates.py --stockfish PATH [--check]    ask Stockfish about every root move
    python3 mates.py --claim ROOT PLACE MOVE MATE  true, false or indeterminate

The roots were found by a random search for positions of each kind, with their
mates proved by proof.py. That search is not kept: a root stands on what this
file proves about it.
"""

import subprocess
import sys

import chess

import audit
import proof
from model import HERE
from questions import mirrored, Question
from tables import write

ROOTS = {
    "win-knight-and-rook": ("forced", "8/p4P1k/2N3R1/8/1p2p1b1/8/2P1P2K/8 w - - 0 1"),
    "win-queen-and-knight": ("forced", "2N3k1/8/3Pp2Q/6p1/8/r4p1K/6P1/8 w - - 0 1"),
    "loss-to-queen-and-rook": ("mated", "4k3/3R4/1q2p3/7p/4P3/8/KP3r1P/8 w - - 0 1"),
    "loss-to-pawns-and-queen": ("mated", "8/4PP2/6r1/k1P1R3/p7/2p2q2/8/4K3 w - - 0 1"),
    "avoidable-knight-and-bishop": ("avoidable", "1K6/1p1r2p1/P5P1/4P1q1/N2B4/8/4k3/8 w - - 0 1"),
    "avoidable-rook-and-knight": ("avoidable", "8/k7/2P5/1Rr2p2/4PK2/7q/2p5/N7 w - - 0 1"),
}
MOST = 6  # plies from the root that the tables look at
FURTHER = 10  # plies that --claim looks at

# (MultiPV, go, the depth it must finish, or 0 where a proved mate may stop it sooner)
PLAYED = {
    "forced": ((1, "go depth 5", 5), (3, "go depth 6", 6), (1, "go mate 3 depth 6", 0), (1, "go mate 2 depth 6", 6)),
    "mated": ((1, "go depth 6", 6), (3, "go depth 6", 6), (1, "go mate 3 depth 6", 0), (1, "go mate 2 depth 6", 6),
              (1, "go mate 3 depth 8", 0)),  # Room to stop: the loss is proved within 6 plies.
    "avoidable": ((1, "go depth 6", 6), (20, "go depth 5", 5), (20, "go mate 2 depth 5", 5)),
}


def roots():
    for name, (kind, fen) in ROOTS.items():
        yield name, kind, fen
        yield name + "-mirrored", kind, mirrored(Question(name, "", fen)).start


def shortest(board, move, most=MOST):
    """Plies from the root to the checkmate a root move forces for one side,
    positive for the side to move there, or None within `most`."""
    keys = [board._transposition_key()]
    after = board.copy(stack=False)
    after.push(move)
    keys.append(after._transposition_key())
    for plies in range(most):
        winner = after.turn if plies % 2 else not after.turn
        if proof.forces(after, winner, plies, keys, 0):
            return (plies + 1) * (1 if winner == board.turn else -1)
    return None


def spoken(plies):
    if plies is None:
        return f"none-{MOST}"
    return f"mate {(plies + 1) // 2}" if plies > 0 else f"mate {-(-plies // 2)}"


ROOT_MATES = "root kind fen pieces move shortest-plies report".split()
SESSIONS = ("name root kind fen multipv go must-finish may-stop-on last-depth-by-the-model reductions-by-the-model "
            "mates-proved-by-the-model reductions-in-the-exact-search exact-search-stops-by "
            "last-depth-of-the-exact-search-by-the-model").split()
CLAIMS = "root place move report verdict because".split()


def tabled():
    """Every root move of every root, and the shortest mate it leads to."""
    for name, kind, fen in roots():
        board = chess.Board(fen)
        for move in sorted(board.legal_moves, key=chess.Move.uci):
            plies = shortest(board, move)
            yield dict(zip(ROOT_MATES, map(str, (name, kind, fen, chess.popcount(board.occupied), move.uci(),
                                                 plies if plies is not None else "-", spoken(plies)))))


def judged(found, root, place, move, report):
    """(verdict, reason) for one report, from the rows of root-mates.tsv, and
    from proof.py where they do not reach. A loss at the first place needs
    every root move to lose in time, because the side to move chooses."""
    moves = {row["move"]: row for row in found if row["root"] == root}
    count = int(report.split()[1])
    distance = 2 * abs(count) - (count > 0)
    asked = moves if count < 0 and place == 1 else {move: moves[move]}
    board, unknown = chess.Board(moves[move]["fen"]), None
    for name, row in asked.items():
        plies = int(row["shortest-plies"]) if row["shortest-plies"] != "-" else None
        if plies is None and distance > MOST:
            if distance > FURTHER:
                unknown = name
                continue
            plies = shortest(board, chess.Move.from_uci(name), distance)
        if plies is None or (plies > 0) != (count > 0) or abs(plies) > distance:
            return "false", f"{name}: " + (spoken(plies) if plies else f"no mate within {distance} plies")
    return ("indeterminate", f"{unknown}: further than {FURTHER} plies") if unknown else ("true", "-")


def played(found):
    """The sessions, with what model.py does in them. Every mate it reports, in
    both modes, at every place and depth, has to be proved."""
    kinds = {name: (kind, fen) for name, kind, fen in roots()}
    for root, (kind, fen) in kinds.items():
        losses = [row["shortest-plies"] for row in found if row["root"] == root]
        for number, (multipv, command, must) in enumerate(PLAYED[kind], 1):
            words = command.split()
            limits = dict(zip(words[1::2], map(int, words[2::2])))
            outcome = {}
            for mode in ("default", "exact"):
                go = audit.searched(fen, limits["depth"], multipv, limits.get("mate")) if mode == "default" else \
                    exact(fen, limits["depth"], multipv, limits.get("mate"))
                _, _, finished, tally = go
                reports = [(place, move, score) for _, place, move, score in audit.lines_of(finished)
                           if score.startswith("mate")]
                for place, move, score in reports:
                    verdict = judged(found, root, place, move, score)
                    if verdict[0] != "true":
                        raise ValueError(f"{root} {command} {mode}: {move} {score} at place {place} is {verdict}")
                if must and finished[-1].depth != must:
                    raise ValueError(f"{root} {command} {mode}: stops at depth {finished[-1].depth}")
                outcome[mode] = finished[-1].depth, tally.eligible, len(reports)
            if outcome["exact"][1]:
                raise ValueError(f"{root} {command}: {outcome}")
            stop = latest = "-"
            if not must:
                best = max((int(plies) for plies in losses if plies != "-" and int(plies) > 0), default=None)
                stop = "mate 3" if best else "mate -3"
                # The exact search sees every mate no further than its depth: the soonest
                # one the root can force, or the longest a mated root can hold out.
                latest = min(int(plies) for plies in losses if plies != "-" and int(plies) > 0) if best else \
                    max(-int(plies) for plies in losses)
                if outcome["exact"][0] > latest:
                    raise ValueError(f"{root} {command}: the exact search stops at {outcome['exact'][0]}, after {latest}")
            yield dict(zip(SESSIONS, map(str, (
                f"{root}-{number}", root, kind, fen, multipv, command, must or "-", stop, outcome["default"][0],
                outcome["default"][1], outcome["default"][2], outcome["exact"][1], latest, outcome["exact"][0]))))


def exact(fen, last, requested, mate):
    board = chess.Board(fen)
    go = audit.model.Go(board, table=audit.model.Table(audit.HASH_16), requested=requested, selective=False)
    tally = audit.Tally()
    go.watch = tally
    return board, go, go.run(last, mate), tally


def claims(found):
    """Reports a judge has to accept or refuse, at each side of the shortest
    distance, and a loss that is true at a lower place and false at the first."""
    for root, kind, _ in roots():
        moves = [row for row in found if row["root"] == root]
        said = []
        for row in moves:
            if row["shortest-plies"] == "-":
                continue
            plies = int(row["shortest-plies"])
            count = int(row["report"].split()[1])
            closer = count - 1 if count > 0 else count + 1
            place = 1 if kind == "forced" else 2
            said.append((abs(plies), place, row["move"], count, closer))
        longest, soonest = max(said), min(said)
        for _, place, move, count, closer in dict.fromkeys((longest, soonest)):
            yield root, place, move, f"mate {count}"
            if closer:
                yield root, place, move, f"mate {closer}"
        if kind == "avoidable":
            yield root, 1, soonest[2], f"mate {soonest[3]}"
        if kind == "mated":
            yield root, 1, longest[2], f"mate {longest[3]}"
            yield root, 1, soonest[2], f"mate {soonest[3]}"


WITNESS = "root move shortest stockfish agrees".split()
ENGINE = """\
Asked for fisher-d4k.3.1 on 2026-12-26 of Stockfish 19 (sf_19, edb0d9db) by mates.py --stockfish: one thread, 64 MiB,
ucinewgame before each root move, go depth 20 searchmoves. A second witness of root-mates.tsv, never a source of it."""


def witnessed(found, path):
    engine = subprocess.Popen([path], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True)

    def say(*lines, until):
        engine.stdin.write("".join(line + "\n" for line in lines))
        engine.stdin.flush()
        heard = []
        while not heard or not heard[-1].startswith(until):
            heard.append(engine.stdout.readline())
        return heard

    say("uci", "setoption name Threads value 1", "setoption name Hash value 64", "isready", until="readyok")
    for row in found:
        say("ucinewgame", "isready", until="readyok")
        heard = say(f"position fen {row['fen']}", f"go depth 20 searchmoves {row['move']}", until="bestmove")
        words = [line for line in heard if " score " in line and "bound" not in line][-1].split()
        said = words[words.index("score") + 1:][:2]
        count = int(said[1]) if said[0] == "mate" else None
        plies = None if count is None else 2 * abs(count) - (count > 0)
        if row["shortest-plies"] == "-":
            agrees = "yes" if plies is None or plies > MOST else "NO"
        else:
            same = count is not None and (count > 0) == (int(row["shortest-plies"]) > 0)
            exact_ = same and f"mate {count}" == row["report"]
            agrees = "yes" if exact_ else "a longer mate" if same and plies > abs(int(row["shortest-plies"])) else "NO"
        yield dict(zip(WITNESS, (row["root"], row["move"], row["report"],
                                 f"mate {count}" if count is not None else f"no mate at depth 20", agrees)))
    engine.stdin.write("quit\n")
    engine.stdin.flush()
    engine.wait()


COMMENT = """\
Derived for fisher-d4k.3.1 on 2026-12-26 by mates.py on python-chess 1.11.2, never from fisher.
README.md gives the sources and says what each column means. proof.py proves every mate against all defences."""


if __name__ == "__main__":
    check = "--check" in sys.argv
    if "--claim" in sys.argv:
        from tables import rows
        root, place, move, *report = sys.argv[sys.argv.index("--claim") + 1:]
        verdict, reason = judged(rows(HERE / "root-mates.tsv"), root, int(place), move, " ".join(report))
        print(verdict, reason)
        sys.exit({"true": 0, "false": 4, "indeterminate": 3}[verdict])
    found = list(tabled())
    if "--stockfish" in sys.argv:
        told = list(witnessed(found, sys.argv[sys.argv.index("--stockfish") + 1]))
        if any(row["agrees"] == "NO" for row in told):
            sys.exit("Stockfish disagrees: " + str([row for row in told if row["agrees"] == "NO"]))
        write(HERE, "mates-witness.tsv", WITNESS, told, ENGINE, check)
        sys.exit()
    write(HERE, "root-mates.tsv", ROOT_MATES, found, COMMENT, check)
    decided = [dict(zip(CLAIMS, map(str, (*claim, *judged(found, *claim))))) for claim in dict.fromkeys(claims(found))]
    write(HERE, "claims.tsv", CLAIMS, decided, COMMENT, check)
    write(HERE, "sessions.tsv", SESSIONS, list(played(found)), COMMENT, check)
