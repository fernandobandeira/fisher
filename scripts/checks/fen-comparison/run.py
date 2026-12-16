"""Compare FEN readers on the fixed pilot seeds, or replay one command."""

import argparse
import hashlib
import json
from pathlib import Path
import random
import sys

from generate import generate
from minimize import minimize
from readers import compare_readers, disagreement, signature


SEEDS = (1, 2)
COMMANDS_PER_SEED = 87_000
BATCH_SIZE = 3_000


def show(line, results):
    print("Command (JSON):", json.dumps(line))
    for name, result in zip(("fisher", "transcript runner", "session checker"), results, strict=True):
        print(f"  {name}: {result}")


def compare_seed(binaries, seed):
    rng = random.Random(seed)
    fingerprint = hashlib.sha256()
    for offset in range(0, COMMANDS_PER_SEED, BATCH_SIZE):
        count = min(BATCH_SIZE, COMMANDS_PER_SEED - offset)
        lines = [line for line, _ in generate(rng, count)]
        fingerprint.update("".join(f"{line}\n" for line in lines).encode("utf-8"))
        for index, (line, results) in enumerate(zip(lines, compare_readers(binaries, lines), strict=True)):
            if disagreement(results):
                print(f"Seed {seed}, command {offset + index + 1} disagrees", flush=True)
                show(line, results)
                replay = next(compare_readers(binaries, [line]))
                if signature(replay) != signature(results):
                    print("The original command produced a different signature in fresh processes")
                    show(line, replay)
                    return False
                small = minimize(binaries, line, results)
                replay = next(compare_readers(binaries, [small]))
                if signature(replay) == signature(results):
                    print("Minimized disagreement, replayed in fresh processes")
                    show(small, replay)
                else:
                    print("The minimized command produced a different signature in fresh processes")
                    show(small, replay)
                return False
    print(f"Seed {seed}: {COMMANDS_PER_SEED:,} commands agree, SHA-256 {fingerprint.hexdigest()}", flush=True)
    return True


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("manifest", type=Path, help="binary paths written by build.py")
    parser.add_argument("--binary", type=Path, help="use this fisher binary with the same reference readers")
    parser.add_argument("--replay", help="a command encoded as a JSON string")
    args = parser.parse_args()
    binaries = json.loads(args.manifest.read_text(encoding="utf-8"))
    if args.binary is not None:
        binaries["binary"] = args.binary.resolve()
    if args.replay is not None:
        line = json.loads(args.replay)
        if not isinstance(line, str) or "\n" in line or "\r" in line:
            parser.error("--replay requires a single line encoded as a JSON string")
        results = next(compare_readers(binaries, [line]))
        show(line, results)
        return int(disagreement(results))

    passed = True
    for seed in SEEDS:
        if not compare_seed(binaries, seed):
            passed = False
    return int(not passed)


if __name__ == "__main__":
    try:
        sys.exit(main())
    except (OSError, RuntimeError, ValueError) as error:
        sys.exit(f"FEN comparison could not complete: {error}")
