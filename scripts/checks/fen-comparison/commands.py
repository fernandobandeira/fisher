"""Generate FEN commands and optionally reuse their independently recorded bytes."""

from contextlib import contextmanager
from dataclasses import dataclass
from hashlib import sha256
import json
import os
from pathlib import Path
import random
import re
import stat
import sys
from uuid import uuid4

import _random
import chess

from generate import generate


ROOT = Path(__file__).resolve().parents[3]
IDENTITIES = "verification/expectations/fen-comparison/identities.tsv"
SOURCES = (
    "scripts/checks/fen-comparison/generate.py",
    "verification/expectations/perft/perft.epd",
    "verification/expectations/fen-verdicts/verdicts.tsv",
    "strength/tools/clock-match-build-requirements.txt",
    "strength/tools/clock-match-requirements.txt",
)
CACHE_SCRIPTS = (
    "scripts/checks/fen-comparison/commands.py",
    "scripts/checks/fen-comparison/run.py",
)
SEEDS = (1, 2)
COMMANDS_PER_SEED = 87_000
BATCH_SIZE = 3_000
MAX_SEED_BYTES = 10 * 1024 * 1024
MAX_RUNTIME_BYTES = 64 * 1024 * 1024


@dataclass(frozen=True)
class Identity:
    key: str
    streams: tuple[tuple[int, str], ...]

    @property
    def filename(self):
        return f"{self.key}.utf8"


def notice(message):
    print(f"FEN commands: {message}", file=sys.stderr, flush=True)


def read_file(path, limit, directory=None):
    # The descriptor is checked before reading. In particular, opening a FIFO
    # must not wait for a writer, and a concurrently growing file stays bounded.
    fd = os.open(path, os.O_RDONLY | os.O_NOFOLLOW | os.O_NONBLOCK, dir_fd=directory)
    with os.fdopen(fd, "rb") as file:
        status = os.fstat(file.fileno())
        if not stat.S_ISREG(status.st_mode) or status.st_size > limit:
            raise ValueError(f"{path} is not a regular file within {limit} bytes")
        data = file.read(limit + 1)
        if len(data) > limit:
            raise ValueError(f"{path} exceeds {limit} bytes")
        return data


def runtime_identity():
    chess_version = getattr(chess, "__version__", None)
    if not isinstance(chess_version, str) or not chess_version.strip():
        raise ValueError("chess has no usable version metadata")
    random_origin = getattr(getattr(_random, "__spec__", None), "origin", None)
    random_native = sys.executable if random_origin == "built-in" else random_origin
    # Resolve the interpreter and installed module paths supplied by Python.
    # A virtual environment can point to its base interpreter through symlinks.
    modules = (
        ("random", getattr(random, "__file__", None)),
        ("_random", random_native),
        ("chess", getattr(chess, "__file__", None)),
    )
    digests = []
    for name, path in modules:
        if not isinstance(path, str) or not os.path.isabs(path):
            raise ValueError(f"{name} has no absolute source path in runtime metadata")
        source = read_file(os.path.realpath(path, strict=True), MAX_RUNTIME_BYTES)
        digests.append(sha256(source).hexdigest())
    return (
        sys.implementation.name, sys.version, sys.platform, os.uname().machine,
        chess_version, *digests,
    )


def identify():
    data = read_file(ROOT / IDENTITIES, 8192)
    streams = []
    sources = {}
    seeds = []
    for line in data.decode("utf-8").split("\n"):
        if not line or line.startswith("#"):
            continue
        kind, *fields = line.split("\t")
        if kind == "commands" and len(fields) == 5:
            seed, count, batch, size, digest = fields
            if (int(count) != COMMANDS_PER_SEED or int(batch) != BATCH_SIZE
                    or not 0 < int(size) <= MAX_SEED_BYTES or not re.fullmatch(r"[0-9a-f]{64}", digest)):
                raise ValueError("invalid command count, batch, size or digest in identities")
            seeds.append(int(seed))
            streams.append((int(size), digest))
        elif kind == "source" and len(fields) == 3:
            path, size, digest = fields
            if path not in SOURCES or path in sources or not 0 < int(size) <= MAX_SEED_BYTES:
                raise ValueError("invalid source record in identities")
            sources[path] = int(size), digest
        else:
            raise ValueError("invalid record in identities")
    if tuple(seeds) != SEEDS or sources.keys() != set(SOURCES):
        raise ValueError("unexpected seed order or source list in identities")
    for path, (size, digest) in sources.items():
        source = read_file(ROOT / path, size)
        if (len(source), sha256(source).hexdigest()) != (size, digest):
            raise ValueError(f"source differs from identities: {path}")
    # A hit skips the seed loop and the fresh stream writer. Changes to either
    # script must make the next comparison exercise that path again.
    scripts = tuple(sha256(read_file(ROOT / path, MAX_RUNTIME_BYTES)).hexdigest() for path in CACHE_SCRIPTS)
    key = sha256(data + json.dumps((runtime_identity(), scripts)).encode("utf-8")).hexdigest()
    return Identity(key, tuple(streams))


def current_identity():
    try:
        return identify()
    except (OSError, ValueError) as error:
        notice(f"cache unavailable ({error}); generating fresh commands without a cache")
        return None


@contextmanager
def cache_directory(path):
    path = path.absolute()
    if ".." in path.parts or path.is_relative_to(ROOT):
        raise ValueError("use a cache directory outside the checkout without '..'")
    flags = os.O_RDONLY | os.O_DIRECTORY | os.O_NOFOLLOW
    directory = os.open(path.anchor, flags)
    try:
        for part in path.parts[1:]:
            child = os.open(part, flags, dir_fd=directory)
            os.close(directory)
            directory = child
        yield directory
    finally:
        os.close(directory)


def restore(path, identity):
    try:
        total = sum(size for size, _ in identity.streams)
        with cache_directory(path) as directory:
            data = read_file(identity.filename, total, directory)
        if len(data) != total:
            raise ValueError("cached size differs from identities")
        offset = 0
        lines_by_seed = []
        for seed, (size, digest) in zip(SEEDS, identity.streams, strict=True):
            stream = data[offset:offset + size]
            if sha256(stream).hexdigest() != digest:
                raise ValueError(f"cached digest differs from identities for seed {seed}")
            lines = stream.decode("utf-8").split("\n")
            if lines[-1] != "" or len(lines) != COMMANDS_PER_SEED + 1 or b"\r" in stream:
                raise ValueError(f"invalid cached command framing for seed {seed}")
            lines_by_seed.append(lines[:-1])
            offset += size
        if identify() != identity:
            raise ValueError("inputs changed during cache validation")
    except (OSError, ValueError) as error:
        notice(f"cache miss ({error}); generating fresh commands")
        return None
    notice("cache hit; verified both seeds")
    return lines_by_seed


def save(path, identity, streams):
    try:
        if identify() != identity:
            raise ValueError("inputs changed during fresh generation")
        with cache_directory(path) as directory:
            temporary = f".{uuid4().hex}.tmp"
            flags = os.O_WRONLY | os.O_CREAT | os.O_EXCL | os.O_NOFOLLOW
            fd = os.open(temporary, flags, 0o600, dir_fd=directory)
            try:
                with os.fdopen(fd, "wb") as file:
                    for stream in streams:
                        file.write(stream)
                os.link(temporary, identity.filename, src_dir_fd=directory,
                        dst_dir_fd=directory, follow_symlinks=False)
            finally:
                os.unlink(temporary, dir_fd=directory)
    except FileExistsError:
        notice("cache entry already exists; kept the existing entry")
    except (OSError, ValueError) as error:
        notice(f"cache entry could not be saved ({error})")
    else:
        notice("saved verified commands for both seeds")


def fresh_batches(seed):
    rng = random.Random(seed)
    for offset in range(0, COMMANDS_PER_SEED, BATCH_SIZE):
        count = min(BATCH_SIZE, COMMANDS_PER_SEED - offset)
        lines = [line for line, _ in generate(rng, count)]
        if len(lines) != count or any("\n" in line or "\r" in line for line in lines):
            raise ValueError(f"generator returned invalid framing for seed {seed}, command {offset + 1}")
        yield lines


def restored_batches(lines):
    for offset in range(0, len(lines), BATCH_SIZE):
        yield lines[offset:offset + BATCH_SIZE]


if __name__ == "__main__":
    identity = current_identity()
    if identity is not None:
        print(identity.key)
