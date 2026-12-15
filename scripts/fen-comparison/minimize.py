"""Reduce a command while preserving its reader signature."""

import re

from readers import compare_readers, signature


def split(line):
    """Return the tokens, the separator before each, and trailing whitespace."""
    parts = re.split(r"([^ \t\v\f]+)", line)
    return parts[1::2], parts[:-1:2], parts[-1]


def join(tokens, separators, trail=""):
    return "".join(sep + token for sep, token in zip(separators, tokens)) + trail


def ddmin(items, test):
    groups = 2
    while len(items) >= 2:
        size = max(1, len(items) // groups)
        for start in range(0, len(items), size):
            candidate = items[:start] + items[start + size:]
            if candidate and test(candidate):
                items = candidate
                groups = max(groups - 1, 2)
                break
        else:
            if groups >= len(items):
                break
            groups = min(len(items), groups * 2)
    return items


def minimize(binaries, line, results, budget=400):
    target = signature(results)
    tried = {line}

    def keeps(candidate):
        if candidate in tried or len(tried) > budget:
            return False
        tried.add(candidate)
        return signature(next(compare_readers(binaries, [candidate]))) == target

    tokens, separators, trail = split(line)
    if tokens[:2] == ["position", "fen"] and len(tokens) > 2:
        bare = ["4k3/8/8/8/8/8/8/4K3", "7k/8/8/8/8/8/8/K7"]
        for board in bare:
            if keeps(join(tokens[:2] + [board] + tokens[3:], separators, trail)):
                tokens[2] = board
                break

    def without_words(indices):
        return join([tokens[i] for i in indices], [separators[i] for i in indices], trail)

    indices = ddmin(list(range(len(tokens))), lambda indices: keeps(without_words(indices)))
    tokens, separators, trail = split(without_words(indices))

    single_spaces = [""] + [" "] * (len(tokens) - 1)
    if keeps(join(tokens, single_spaces)):
        separators, trail = single_spaces, ""

    for index, token in enumerate(tokens):
        def without_characters(chars):
            reduced = tokens[:index] + ["".join(chars)] + tokens[index + 1:]
            return keeps(join(reduced, separators, trail))

        tokens[index] = "".join(ddmin(list(token), without_characters))

    if tokens[:2] == ["position", "fen"] and len(tokens) > 2:
        tokens[2] = remove_pieces(tokens[2], lambda board: keeps(
            join(tokens[:2] + [board] + tokens[3:], separators, trail)
        ))
    return join(tokens, separators, trail)


def remove_pieces(board, keeps):
    while True:
        for index, piece in enumerate(board):
            if piece not in "pnbrqPNBRQ":
                continue
            candidate = board[:index] + "1" + board[index + 1:]
            candidate = re.sub(r"[1-8]+", lambda digits: str(sum(map(int, digits[0]))), candidate)
            if keeps(candidate):
                board = candidate
                break
        else:
            return board
