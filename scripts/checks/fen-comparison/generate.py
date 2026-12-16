"""Seeds legal positions and mutates whole `position fen ... moves ...` commands.

python-chess is used only to play random legal games for seeds, never as a judge.
"""
from pathlib import Path

import chess


EXPECTATIONS = Path(__file__).resolve().parents[3] / "verification/expectations"


def load_roots():
    roots = [chess.STARTING_FEN]
    for line in (EXPECTATIONS / "perft/perft.epd").read_text(encoding="utf-8").splitlines():
        line = line.strip()
        if line and not line.startswith("#"):
            roots.append(" ".join(line.split(";")[0].split()[:6]))
    verdicts = EXPECTATIONS / "fen-verdicts" / "verdicts.tsv"
    for line in verdicts.read_text(encoding="utf-8").splitlines():
        parts = line.split("\t")
        if len(parts) >= 4 and parts[1] == "accept":
            roots.append(parts[3])
    good = []
    for fen in roots:
        try:
            board = chess.Board(fen)
            if board.is_valid() or board.status() & ~(chess.STATUS_TOO_MANY_CHECKERS | chess.STATUS_IMPOSSIBLE_CHECK) == 0:
                good.append(fen)
        except ValueError:
            pass
    return sorted(set(good))


class Seeds:
    def __init__(self, rng):
        self.rng = rng
        self.roots = load_roots()

    def seed(self):
        """Returns tokens of a legal command: position fen F1..F6 [moves m...] or startpos."""
        rng = self.rng
        root = rng.choice(self.roots)
        board = chess.Board(root)
        plies = rng.choice([0, 0, 1, 2, 3, 5, 8, 13, 21, 40, 80])
        played = []
        for _ in range(plies):
            moves = list(board.legal_moves)
            if not moves:
                break
            # Prefer double pawn pushes, castling, promotions and en passant sometimes.
            special = [m for m in moves if board.is_castling(m) or m.promotion or board.is_en_passant(m)
                       or (board.piece_type_at(m.from_square) == chess.PAWN and abs(m.to_square - m.from_square) == 16)]
            m = rng.choice(special) if special and rng.random() < 0.3 else rng.choice(moves)
            played.append(m)
            board.push(m)
        # Split the played line: some plies baked into the FEN, the rest as moves.
        cut = rng.randint(0, len(played))
        start = chess.Board(root)
        for m in played[:cut]:
            start.push(m)
        tail = [m.uci() for m in played[cut:]]
        fen = start.fen(en_passant=rng.choice(["legal", "fen", "xfen"]))
        if root == chess.STARTING_FEN and cut == 0 and rng.random() < 0.3:
            tokens = ["position", "startpos"]
        else:
            tokens = ["position", "fen"] + fen.split()
        if tail or rng.random() < 0.1:
            tokens += ["moves"] + tail
        return tokens


SEPARATORS = ["\t", "\x0b", "\x0c", "  ", " \t ", " ", "　", " ", "\u0085", " ",
              "​", "_", ",", ";", "", "/", "\x00", "\x1f", "﻿"]
JUNK_FIELDS = ["-", "0", "1", "w", "b", "KQkq", "e3", "moves", "fen", "startpos", "x", "--", "~", "/",
               "8/8", "K", "00", "+", "?", "é", "٣"]
PLACEMENT_CHARS = "pnbrqkPNBRQK12345678/09~[]*_xX-+#"
SIDES = ["w", "b", "W", "B", "x", "-", "wb", "bw", "white", "black", "", "ww", "0"]
CASTLE_CHARS = "KQkqKQkqAHahBGbg-"
EP_VALUES = ["-", "e9", "i3", "E3", "e33", "3e", "--", "e0", "a3", "h6", "d6", "c3", "e4", "e5", "a1", "-e3", "e"]
CLOCKS = ["0", "1", "-1", "+1", "00", "007", "4294967295", "4294967296", "18446744073709551615",
          "18446744073709551616", "99999999999999999999", "1.5", "1e3", "٣", "0x10", "-0", "101",
          "150", "99", "100", "9999", "65535", "65536", "2147483647", "2147483648", " "]
PROMOS = "qrbnkpQRBNKP"


def squares():
    return [f + r for f in "abcdefgh" for r in "12345678"]


class Mutator:
    """Mutates a command held as tokens plus separators."""

    def __init__(self, rng):
        self.rng = rng
        self.ops = [
            (self.drop_field, 3), (self.dup_field, 2), (self.swap_fields, 2), (self.insert_junk, 3),
            (self.truncate_fen, 3), (self.extend_fen, 3), (self.join_fields, 2),
            (self.separator, 6), (self.edge_whitespace, 1),
            (self.placement_char, 5), (self.digit_reshape, 4), (self.rank_edit, 4), (self.board_edit, 8),
            (self.case_flip, 2),
            (self.side, 3), (self.castling, 4), (self.en_passant, 4), (self.clock, 4),
            (self.moves_keyword, 2), (self.move_token, 5), (self.moves_list, 2),
            (self.command_word, 2),
        ]
        self.weights = [w for _, w in self.ops]

    def mutate(self, tokens):
        seps = [" "] * (len(tokens) - 1)
        state = {"tokens": list(tokens), "seps": seps, "lead": "", "trail": ""}
        names = []
        for _ in range(self.rng.choice([1, 1, 1, 2, 2, 3])):
            op = self.rng.choices(self.ops, self.weights)[0][0]
            if op(state) is not False:
                names.append(op.__name__)
        line = state["lead"] + state["tokens"][0] if state["tokens"] else state["lead"]
        for sep, tok in zip(state["seps"], state["tokens"][1:]):
            line += sep + tok
        line += state["trail"]
        line = line.replace("\n", " ").replace("\r", " ")
        return line, sorted(set(names))

    # helpers
    def fen_range(self, s):
        t = s["tokens"]
        if len(t) < 2 or t[1] != "fen":
            return None
        end = t.index("moves") if "moves" in t[2:] else len(t)
        if "moves" in t[2:]:
            end = 2 + t[2:].index("moves")
        return 2, end

    def insert_token(self, s, i, tok):
        s["tokens"].insert(i, tok)
        s["seps"].insert(max(0, i - 1), " ")

    def delete_token(self, s, i):
        del s["tokens"][i]
        if s["seps"]:
            del s["seps"][max(0, i - 1)]

    def fen_field(self, s, index):
        r = self.fen_range(s)
        if not r or r[0] + index >= r[1]:
            return None
        return r[0] + index

    # field-level
    def drop_field(self, s):
        r = self.fen_range(s)
        if not r or r[1] - r[0] < 1:
            return False
        self.delete_token(s, self.rng.randrange(r[0], r[1]))

    def dup_field(self, s):
        r = self.fen_range(s)
        if not r or r[1] == r[0]:
            return False
        i = self.rng.randrange(r[0], r[1])
        self.insert_token(s, i + 1, s["tokens"][i])

    def swap_fields(self, s):
        r = self.fen_range(s)
        if not r or r[1] - r[0] < 2:
            return False
        i, j = self.rng.sample(range(r[0], r[1]), 2)
        s["tokens"][i], s["tokens"][j] = s["tokens"][j], s["tokens"][i]

    def insert_junk(self, s):
        r = self.fen_range(s)
        if not r:
            return False
        self.insert_token(s, self.rng.randint(r[0], r[1]), self.rng.choice(JUNK_FIELDS))

    def truncate_fen(self, s):
        r = self.fen_range(s)
        if not r:
            return False
        keep = self.rng.choice([0, 1, 2, 3, 3, 4, 4, 5, 5])
        for i in reversed(range(r[0] + keep, r[1])):
            self.delete_token(s, i)

    def extend_fen(self, s):
        r = self.fen_range(s)
        if not r:
            return False
        for k in range(self.rng.randint(1, 3)):
            self.insert_token(s, r[1] + k, self.rng.choice(CLOCKS[:10] + JUNK_FIELDS[:6]).strip() or "0")

    def join_fields(self, s):
        r = self.fen_range(s)
        if not r or r[1] - r[0] < 2:
            return False
        i = self.rng.randrange(r[0], r[1] - 1)
        s["seps"][i] = ""

    def separator(self, s):
        if not s["seps"]:
            return False
        r = self.fen_range(s)
        if r and r[1] - r[0] >= 2 and self.rng.random() < 0.7:
            i = self.rng.randrange(r[0] - 1, r[1] - 1)
        else:
            i = self.rng.randrange(len(s["seps"]))
        s["seps"][i] = self.rng.choice(SEPARATORS)

    def edge_whitespace(self, s):
        ws = self.rng.choice([" ", "\t", "\x0b", " ", "  ", "\x0c"])
        if self.rng.random() < 0.5:
            s["lead"] = ws
        else:
            s["trail"] = ws

    # placement
    def placement(self, s):
        i = self.fen_field(s, 0)
        return i

    def placement_char(self, s):
        i = self.placement(s)
        if i is None or not s["tokens"][i]:
            return False
        t = s["tokens"][i]
        k = self.rng.randrange(len(t))
        c = self.rng.choice(PLACEMENT_CHARS)
        mode = self.rng.random()
        if mode < 0.5:
            t = t[:k] + c + t[k + 1:]
        elif mode < 0.8:
            t = t[:k] + c + t[k:]
        else:
            t = t[:k] + t[k + 1:]
        s["tokens"][i] = t

    def digit_reshape(self, s):
        i = self.placement(s)
        if i is None:
            return False
        t = s["tokens"][i]
        digits = [k for k, c in enumerate(t) if c.isdigit() and c != "0"]
        if not digits:
            return False
        k = self.rng.choice(digits)
        n = int(t[k])
        parts = []
        while n > 0:
            p = self.rng.randint(1, n)
            parts.append(str(p))
            n -= p
        t = t[:k] + "".join(parts) + t[k + 1:]
        s["tokens"][i] = t

    def rank_edit(self, s):
        i = self.placement(s)
        if i is None:
            return False
        ranks = s["tokens"][i].split("/")
        op = self.rng.choice(["add", "remove", "dup", "swap", "lead", "trail", "double", "widen", "narrow"])
        if op == "add":
            ranks.insert(self.rng.randint(0, len(ranks)), self.rng.choice(["8", "PPPPPPPP", "4K3", "1", ""]))
        elif op == "remove" and len(ranks) > 1:
            del ranks[self.rng.randrange(len(ranks))]
        elif op == "dup":
            k = self.rng.randrange(len(ranks))
            ranks.insert(k, ranks[k])
        elif op == "swap" and len(ranks) > 1:
            a, b = self.rng.sample(range(len(ranks)), 2)
            ranks[a], ranks[b] = ranks[b], ranks[a]
        elif op == "lead":
            ranks.insert(0, "")
        elif op == "trail":
            ranks.append("")
        elif op == "double":
            ranks.insert(self.rng.randint(1, len(ranks)), "")
        elif op == "widen":
            k = self.rng.randrange(len(ranks))
            ranks[k] += self.rng.choice(["1", "P", "8"])
        elif op == "narrow":
            k = self.rng.randrange(len(ranks))
            ranks[k] = ranks[k][:-1]
        s["tokens"][i] = "/".join(ranks)

    def board_edit(self, s):
        i = self.placement(s)
        if i is None:
            return False
        try:
            board = chess.BaseBoard(s["tokens"][i])
        except ValueError:
            return False
        sq = self.rng.randrange(64)
        op = self.rng.choice(["add", "add", "add", "remove", "move", "back-pawn", "king", "fill"])
        if op == "add":
            board.set_piece_at(sq, chess.Piece(self.rng.randint(1, 6), self.rng.random() < 0.5))
        elif op == "remove":
            occ = list(board.piece_map())
            if occ:
                board.remove_piece_at(self.rng.choice(occ))
        elif op == "move":
            occ = list(board.piece_map())
            if occ:
                frm = self.rng.choice(occ)
                p = board.remove_piece_at(frm)
                board.set_piece_at(sq, p)
        elif op == "back-pawn":
            board.set_piece_at(self.rng.choice(list(range(8)) + list(range(56, 64))),
                               chess.Piece(chess.PAWN, self.rng.random() < 0.5))
        elif op == "king":
            board.set_piece_at(sq, chess.Piece(chess.KING, self.rng.random() < 0.5))
        elif op == "fill":
            kind = self.rng.randint(1, 5)
            color = self.rng.random() < 0.5
            for _ in range(self.rng.randint(1, 9)):
                q = self.rng.randrange(64)
                if board.piece_type_at(q) != chess.KING:
                    board.set_piece_at(q, chess.Piece(kind, color))
        s["tokens"][i] = board.board_fen()

    def case_flip(self, s):
        r = self.fen_range(s)
        if not r:
            return False
        i = self.rng.randrange(r[0], r[1]) if r[1] > r[0] else None
        if i is None:
            return False
        t = s["tokens"][i]
        if not t:
            return False
        k = self.rng.randrange(len(t))
        s["tokens"][i] = t[:k] + t[k].swapcase() + t[k + 1:]

    # other fields
    def set_field(self, s, index, value):
        i = self.fen_field(s, index)
        if i is None:
            return False
        s["tokens"][i] = value

    def side(self, s):
        return self.set_field(s, 1, self.rng.choice(SIDES) or "-")

    def castling(self, s):
        choices = ["-", "KK", "H", "KQkq", "kqKQ", "Kk", "QQ", "-K", "K-", "KQkq-", "AHah", "Hh", "Aa", "Bb", "Gg"]
        if self.rng.random() < 0.5:
            v = self.rng.choice(choices)
        else:
            v = "".join(self.rng.choice(CASTLE_CHARS) for _ in range(self.rng.randint(1, 5)))
        return self.set_field(s, 2, v)

    def en_passant(self, s):
        if self.rng.random() < 0.6:
            v = self.rng.choice("abcdefgh") + self.rng.choice("36363612345678")
        else:
            v = self.rng.choice(EP_VALUES)
        return self.set_field(s, 3, v)

    def clock(self, s):
        return self.set_field(s, self.rng.choice([4, 5]), self.rng.choice(CLOCKS).strip() or "0")

    # moves
    def moves_keyword(self, s):
        t = s["tokens"]
        if "moves" in t:
            k = t.index("moves")
            op = self.rng.choice(["drop", "dup", "case", "move"])
            if op == "drop":
                self.delete_token(s, k)
            elif op == "dup":
                self.insert_token(s, k + 1, "moves")
            elif op == "case":
                t[k] = self.rng.choice(["MOVES", "Moves", "move", "moves,"])
            else:
                self.delete_token(s, k)
                self.insert_token(s, self.rng.randint(2, len(s["tokens"])), "moves")
        else:
            self.insert_token(s, len(t), "moves")

    def move_token(self, s):
        t = s["tokens"]
        if "moves" not in t:
            t.append("moves")
            s["seps"].append(" ")
        k = t.index("moves")
        moves = list(range(k + 1, len(t)))
        sq = squares()
        if not moves or self.rng.random() < 0.3:
            new = self.rng.choice(sq) + self.rng.choice(sq)
            self.insert_token(s, self.rng.randint(k + 1, len(t)), new)
            return
        i = self.rng.choice(moves)
        m = t[i]
        op = self.rng.choice(["upper", "swap", "null", "rookcastle", "promo", "short", "long", "random", "upperpromo"])
        if op == "upper":
            m = m.upper()
        elif op == "swap" and len(m) >= 4:
            m = m[2:4] + m[0:2] + m[4:]
        elif op == "null":
            m = "0000"
        elif op == "rookcastle":
            conv = {"e1g1": "e1h1", "e1c1": "e1a1", "e8g8": "e8h8", "e8c8": "e8a8",
                    "e1h1": "e1g1", "e1a1": "e1c1"}
            m = conv.get(m, m[:2] + self.rng.choice(["h1", "a1", "h8", "a8"]))
        elif op == "promo":
            m = m[:4] + self.rng.choice(PROMOS)
        elif op == "upperpromo" and len(m) == 5:
            m = m[:4] + m[4].upper()
        elif op == "short":
            m = m[:3]
        elif op == "long":
            m = m + self.rng.choice(["q", "x", "+", "#", "1", "="])
        else:
            m = self.rng.choice(sq) + self.rng.choice(sq)
        t[i] = m

    def moves_list(self, s):
        t = s["tokens"]
        if "moves" not in t:
            return False
        k = t.index("moves")
        moves = list(range(k + 1, len(t)))
        if not moves:
            return False
        op = self.rng.choice(["truncate", "shuffle", "dup"])
        if op == "truncate":
            cut = self.rng.choice(moves)
            for i in reversed(range(cut, len(t))):
                self.delete_token(s, i)
        elif op == "shuffle" and len(moves) > 1:
            a, b = self.rng.sample(moves, 2)
            t[a], t[b] = t[b], t[a]
        else:
            i = self.rng.choice(moves)
            self.insert_token(s, i + 1, t[i])

    def command_word(self, s):
        t = s["tokens"]
        op = self.rng.choice(["fencase", "nofen", "startposfen", "prefix", "posfenempty", "fenstartpos"])
        if op == "fencase" and len(t) > 1:
            t[1] = self.rng.choice(["FEN", "Fen", "fen:", "fen=", "startpos"])
        elif op == "nofen" and len(t) > 1 and t[1] == "fen":
            self.delete_token(s, 1)
        elif op == "startposfen" and len(t) > 1 and t[1] == "fen":
            self.insert_token(s, 1, "startpos")
        elif op == "prefix":
            self.insert_token(s, 0, self.rng.choice(["foo", "xyzzy", "info", "1", "position"]))
        elif op == "posfenempty":
            k = t.index("moves") if "moves" in t else len(t)
            s["tokens"] = ["position", "fen"] + t[k:]
            s["seps"] = [" "] * (len(s["tokens"]) - 1)
        elif op == "fenstartpos" and len(t) > 1 and t[1] == "startpos":
            t[1] = "fen"
        else:
            return False


def generate(rng, n):
    seeds = Seeds(rng)
    mut = Mutator(rng)
    out = []
    for _ in range(n):
        tokens = seeds.seed()
        if rng.random() < 0.03:
            out.append((" ".join(tokens), ["seed"]))
            continue
        line, names = mut.mutate(tokens)
        out.append((line, names or ["seed"]))
    return out
