"""Read all 42 Rust plain minimax answers and compare both literal inventories."""

from pathlib import Path
from collections import defaultdict
import subprocess
import os
import sys

reference, retained, successor, direction = sys.argv[1:]
def load(name):
    result = {}
    for line in Path(name).read_text().splitlines():
        if not line or line.startswith("#"):
            continue
        title, fen, depth, score, nodes, seldepth, *moves = line.split("\t")
        result[fen, int(depth)] = (title, score, nodes, seldepth,
                                  dict(text.split(" ", 1) for text in moves if text))
    return result

old, new = load(retained), load(successor)
assert old.keys() == new.keys()
by_root = defaultdict(list)
for fen, depth in old:
    by_root[fen].append(depth)

observed = {}
for fen, depths in by_root.items():
    depths = " ".join(map(str, depths))
    cmd = [reference, "--exact", "--ignored", "--nocapture",
           "tests::past_the_horizon::print::the_reference_for_a_root"]
    env = {name: value for name, value in os.environ.items() if not name.startswith("PRINT_")}
    env.update(PRINT_FEN=fen, PRINT_DEPTHS=depths, PRINT_WITHOUT_CUTOFFS="1", PRINT_BY_RULE_ONLY="1")
    output = subprocess.check_output(cmd, env=env, text=True)
    for line in output.splitlines():
        if line.startswith("PRINT depth "):
            _, _, depth, _, _, kind, score, _, nodes, _, seldepth = line.split()
            key = fen, int(depth)
            observed[key] = (old[key][0], f"{kind} {score}", nodes, seldepth, {})
        elif line.startswith("PRINT   "):
            move, score = line.removeprefix("PRINT   ").split(" pv ")[0].split(" ", 1)
            observed[key][4][move] = score
assert len(observed) == 42
expected, other = (old, new) if direction == "retained" else (new, old)
for key in expected:
    assert observed[key] == expected[key], (key, observed[key], expected[key])
tallies = [0, 0, 0, 0]
for key in expected:
    _, score, nodes, seldepth, moves = observed[key]
    _, alt_score, alt_nodes, alt_seldepth, alt_moves = other[key]
    tallies[0] += nodes != alt_nodes
    tallies[1] += seldepth != alt_seldepth
    tallies[2] += sum(val != alt_moves[move] for move, val in moves.items())
    tallies[3] += score != alt_score
assert tallies == [23, 7, 5, 0], tallies
print(direction, "42 whole records match. Crossed:", tallies)
