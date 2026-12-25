"""King and queen against king, solved by working back from every checkmate.

Written for fisher-wrmg.1 on 2026-12-25 from the rules of chess alone. It does
not use python-chess, fisher or a table file. derive.py asks it for the line
where only these pieces remain, past the 9 plies of root-mates.tsv.

Squares count from a1 = 0 to h8 = 63. The queen's side is White.
"""

SQUARES = range(64)
LINES = [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (1, -1), (-1, 1), (-1, -1)]


def step(square, line):
    file, rank = square % 8 + line[0], square // 8 + line[1]
    return rank * 8 + file if 0 <= file < 8 and 0 <= rank < 8 else None


NEAR = [[to for line in LINES if (to := step(square, line)) is not None] for square in SQUARES]


def queen_moves(queen, *stops):
    """Squares a queen reaches. It stops on the first piece it meets."""
    found = []
    for line in LINES:
        at = step(queen, line)
        while at is not None:
            found.append(at)
            if at in stops:
                break
            at = step(at, line)
    return found


def solve():
    """Two maps of plies to checkmate: White to move, and Black to move."""
    lost, escapes, won = {}, {}, {}
    for king in SQUARES:
        for queen in SQUARES:
            if queen == king:
                continue
            for bare in SQUARES:
                if bare in (king, queen) or bare in NEAR[king]:
                    continue
                # The bare king does not block a check along the line it leaves by.
                seen = set(queen_moves(queen, king))
                moves = [to for to in NEAR[bare] if to not in NEAR[king] and to not in seen]
                if queen in moves:
                    continue  # it takes the queen: a draw
                if moves:
                    escapes[king, queen, bare] = set(moves)
                elif bare in seen:
                    lost[king, queen, bare] = 0
    layer, plies = list(lost), 0
    while layer:
        plies += 1
        reached = []
        for king, queen, bare in layer:  # take back a White move
            before = [(at, queen) for at in NEAR[king] if at not in (queen, bare) and at not in NEAR[bare]]
            before += [(king, at) for at in queen_moves(queen, king, bare) if at not in (king, bare)]
            for place in before:
                position = (*place, bare)
                if position not in won and bare not in queen_moves(place[1], place[0], bare):
                    won[position] = plies
                    reached.append(position)
        plies += 1
        layer = []
        for king, queen, bare in reached:  # take back a Black move
            for at in NEAR[bare]:
                left = escapes.get((king, queen, at))
                if left and bare in left:
                    left.discard(bare)
                    if not left:
                        lost[king, queen, at] = plies
                        layer.append((king, queen, at))
    return won, lost
