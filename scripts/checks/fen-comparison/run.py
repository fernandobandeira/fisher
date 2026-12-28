"""Compare FEN readers on the fixed pilot seeds, or replay one command."""

import argparse
import hashlib
import json
from pathlib import Path
import sys

import commands
from minimize import minimize
from readers import compare_readers, disagreement, signature


def show(line, results):
    print("Command (JSON):", json.dumps(line))
    for name, result in zip(("fisher", "transcript runner", "session checker"), results, strict=True):
        print(f"  {name}: {result}")


def compare_seed(binaries, seed, batches, capture, limit):
    fingerprint = hashlib.sha256()
    size = 0
    for batch, lines in enumerate(batches):
        data = "".join(f"{line}\n" for line in lines).encode("utf-8")
        size += len(data)
        fingerprint.update(data)
        if capture is not None:
            if size <= limit:
                capture.extend(data)
            else:
                capture.clear()
                capture = None
        for index, (line, results) in enumerate(zip(lines, compare_readers(binaries, lines), strict=True)):
            if disagreement(results):
                print(f"Seed {seed}, command {batch * commands.BATCH_SIZE + index + 1} disagrees", flush=True)
                show(line, results)
                replay = next(compare_readers(binaries, [line]))
                if signature(replay) != signature(results):
                    print("The original command produced a different signature in fresh processes")
                    show(line, replay)
                    return None
                small = minimize(binaries, line, results)
                replay = next(compare_readers(binaries, [small]))
                if signature(replay) == signature(results):
                    print("Minimized disagreement, replayed in fresh processes")
                    show(small, replay)
                else:
                    print("The minimized command produced a different signature in fresh processes")
                    show(small, replay)
                return None
    digest = fingerprint.hexdigest()
    print(f"Seed {seed}: {commands.COMMANDS_PER_SEED:,} commands agree, SHA-256 {digest}", flush=True)
    return size, digest


def compare(binaries, cache_dir, fresh):
    identity = commands.current_identity()
    restored = None
    if cache_dir is not None and identity is not None:
        if fresh:
            commands.notice("generating fresh commands by request")
        else:
            restored = commands.restore(cache_dir, identity)

    passed = True
    can_save = cache_dir is not None and identity is not None and restored is None
    captured = []
    for index, seed in enumerate(commands.SEEDS):
        expected = identity.streams[index] if identity is not None else None
        batches = (commands.fresh_batches(seed) if restored is None
                   else commands.restored_batches(restored[index]))
        capture = bytearray() if can_save else None
        result = compare_seed(binaries, seed, batches, capture, expected[0] if expected else 0)
        if result is None:
            passed = False
            can_save = False
        elif expected is not None and result != expected:
            commands.notice(f"Seed {seed} fresh size or digest differs from identities; cache not saved")
            can_save = False
        if capture is not None:
            captured.append(capture)

    if can_save:
        commands.save(cache_dir, identity, captured)
    return passed


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("manifest", type=Path, help="binary paths written by build.py")
    parser.add_argument("--binary", type=Path, help="use this fisher binary with the same reference readers")
    parser.add_argument("--replay", help="a command encoded as a JSON string")
    parser.add_argument("--cache-dir", type=Path, help="existing command cache directory outside the checkout")
    parser.add_argument("--fresh", action="store_true", help="generate commands even when the cache has an entry")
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

    return int(not compare(binaries, args.cache_dir, args.fresh))


if __name__ == "__main__":
    try:
        sys.exit(main())
    except (OSError, RuntimeError, ValueError) as error:
        sys.exit(f"FEN comparison could not complete: {error}")
