"""Whether a side forces checkmate within some plies against every defence.

The attacker needs one move, the defender may play any. A draw defeats the
claim: a third occurrence in the whole game, a halfmove clock of 100 without
checkmate, insufficient material, or a second occurrence after the root (D119
and D121, as ../iteration-18/README.md applies them). No evaluation, no table
and nothing from model.py or fisher takes part.
"""

import chess


def drawn(board, keys, root):
    """A draw at the position on `keys[-1]`; the root is `keys[root]`."""
    now = keys[-1]
    since = keys[max(0, len(keys) - 1 - board.halfmove_clock):-1]
    if since.count(now) >= 2 or board.is_insufficient_material():
        return True
    if board.halfmove_clock >= 100 and not board.is_checkmate():
        return True
    return now in keys[max(root + 1, len(keys) - 1 - board.halfmove_clock):-1]


def forces(board, winner, plies, keys, root, seen=None):
    """Whether `winner` mates within `plies` from `board`, whose key is the
    last of `keys`. The root itself is never a draw."""
    seen = {} if seen is None else seen
    if not any(board.legal_moves):
        return board.is_check() and board.turn != winner
    if plies <= 0:
        return False
    if len(keys) - 1 > root and drawn(board, keys, root):
        return False
    # Earlier positions and the clock decide draws, so they are in the memo.
    memo = keys[-1], plies, board.halfmove_clock, frozenset(keys[max(0, len(keys) - 1 - board.halfmove_clock):-1])
    if memo in seen:
        return seen[memo]
    # The last move of a mate is a check: the attacker's others cannot count.
    attacking = board.turn == winner
    found = not attacking
    for move in list(board.legal_moves):
        if attacking and plies == 1 and not board.gives_check(move):
            continue
        board.push(move)
        keys.append(board._transposition_key())
        wins = forces(board, winner, plies - 1, keys, root, seen)
        keys.pop()
        board.pop()
        if attacking and wins:
            found = True
            break
        if not attacking and not wins:
            found = False
            break
    seen[memo] = found
    return found


def shortest(board, winner, most, keys=()):
    """The fewest plies up to `most` in which `winner` forces checkmate, or None."""
    game = list(keys) + [board._transposition_key()]
    for plies in range(most + 1):
        if (plies % 2 == 1) == (board.turn == winner) and forces(board, winner, plies, game, len(game) - 1):
            return plies
    return None


def proves(board, move, report, keys=()):
    """Whether `mate N` holds for one root move: the mate is forced within its
    distance once the move is played."""
    count = int(report.split()[1])
    winner = board.turn if count > 0 else not board.turn
    plies = 2 * abs(count) - (count > 0)
    game = list(keys) + [board._transposition_key()]
    root = len(game) - 1
    board = board.copy(stack=False)
    board.push(chess.Move.from_uci(move) if isinstance(move, str) else move)
    game.append(board._transposition_key())
    return forces(board, winner, plies - 1, game, root)
