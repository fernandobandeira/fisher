"""Check the pinned workspace manifests and Blood source conventions."""

from dataclasses import dataclass
import json
import re
from pathlib import Path

VERSION = "0.0.25"
# From scripts/checks/check-crate-boundaries at the pinned Rust revision.
ALLOWED = {
    "bench": {"deepening", "rules", "uci"},
    "deepening": {"rules", "search", "tablebase"},
    "fisher": {"bench", "deepening", "uci"},
    "rules": set(),
    "search": {"rules", "tablebase"},
    "tablebase": {"rules"},
    "uci": {"deepening", "rules"},
}
IDENTIFIER = r"[A-Za-z_][A-Za-z_0-9]*"
TOKEN = re.compile(
    r'(?P<raw>r(?P<hashes>\#*)".*?"(?P=hashes))'
    r'|(?P<comment>//[^\n]*)'
    r'|(?P<id>(?:r\#)?' + IDENTIFIER + r')'
    r'|(?P<symbol>==|!=|=>|->|[^\s])',
    re.DOTALL,
)
NARROW = re.compile(r"to_[ui](?:8|16|32|size)$")
DIRECTIVE = re.compile(r"//\s*(glossary|narrowing)-allow:\s*(.*?)\s+--\s+(\S.*)$")


@dataclass(frozen=True)
class Token:
    text: str
    start: int
    end: int
    kind: str

    @property
    def name(self):
        return self.text.removeprefix("r#")


def lex(source, include_comments=False):
    """Read identifiers and punctuation, including code in string interpolation."""
    def scan(start=0, interpolation=False):
        index = start
        depth = 0
        while match := TOKEN.search(source, index):
            kind = match.lastgroup
            index = match.end()
            value = match.group()
            if value == '"':
                start = match.start()
                yield Token('"', start, index, "string_start")
                while index < len(source):
                    if source[index] == "\\" or source.startswith("$$", index):
                        index += 2
                    elif source[index] == '"':
                        index += 1
                        yield Token(source[start:index], start, index, "string")
                        break
                    elif source.startswith("${", index):
                        index = yield from scan(index + 2, interpolation=True)
                    elif source[index] == "$" and (name := TOKEN.match(source, index + 1)) and name.lastgroup == "id":
                        yield Token(name.group(), name.start(), name.end(), "id")
                        index = name.end()
                    else:
                        index += 1
                else:
                    raise ValueError("unterminated string")
            elif kind == "comment":
                if include_comments:
                    yield Token(value, match.start(), index, kind)
            elif interpolation and value == "}" and depth == 0:
                return index
            else:
                if interpolation and value in ("{", "}"):
                    depth += 1 if value == "{" else -1
                yield Token(value, match.start(), index, kind)
        if interpolation:
            raise ValueError("unterminated interpolation")
        return index

    return scan()


class Manifest:
    """Read the subset of Blood's manifest syntax used by this workspace."""

    def __init__(self, path):
        self.path = path
        self.tokens = iter(token for token in lex(path.read_text()) if token.kind != "string_start")
        self.advance()

    def advance(self):
        self.current = next(self.tokens, Token("", 0, 0, "end"))

    def take(self, value):
        if self.current.text != value:
            raise ValueError(f"expected {value!r}, found {self.current.text!r}")
        self.advance()

    def word(self):
        if self.current.kind != "id":
            raise ValueError(f"expected a name, found {self.current.text!r}")
        name = self.current.text
        self.advance()
        return name

    def sequence(self, end, read):
        items = []
        while self.current.text != end:
            items.append(read())
            if self.current.text == ",":
                self.advance()
        self.take(end)
        return items

    def field(self):
        name = self.word()
        self.take(":")
        return name, self.value()

    def fields(self):
        self.take("{")
        fields = self.sequence("}", self.field)
        if len(dict(fields)) != len(fields):
            raise ValueError("duplicate manifest field")
        return dict(fields)

    def value(self):
        if self.current.kind == "string":
            value = json.loads(self.current.text)
            self.advance()
            return value
        if self.current.text == "[":
            self.advance()
            return self.sequence("]", self.value)
        if self.current.text == ".":
            self.advance()
            return ("variant", self.word())
        if self.current.text in {"true", "false"}:
            value = self.current.text == "true"
            self.advance()
            return value
        kind = self.word()
        return (kind, self.fields())

    def read(self, kind):
        self.take(kind)
        fields = self.fields()
        self.take("")
        return fields


def package_dependencies(manifest, owner, allowed):
    fields = Manifest(manifest).read("Package")
    unknown = fields.keys() - {"name", "entry", "version", "src", "deps", "test_deps", "caps", "test_caps"}
    if unknown:
        raise ValueError(f"unsupported package fields {', '.join(sorted(unknown))}")
    if fields.get("name") != owner:
        raise ValueError(f"package must be named {owner}")
    if fields.get("entry") != ("fisher.main" if owner == "fisher" else None):
        raise ValueError("fisher.main must be the only declared entry")
    if fields.get("src", ".") not in (".", "src"):
        raise ValueError("source must live at the package root or in src/")
    dependencies = {}
    for field in ("deps", "test_deps"):
        entries = fields.get(field, [])
        if not isinstance(entries, list):
            raise ValueError(f"{field} must be a list")
        dependencies[field] = set()
        for entry in entries:
            if not isinstance(entry, tuple) or entry[0] != "Dep" or not isinstance(entry[1], dict):
                raise ValueError(f"{field} must contain Dep entries")
            config = entry[1]
            if config.keys() - {"name", "caps"}:
                raise ValueError("dependencies must be named workspace members without source or FFI overrides")
            name = config.get("name")
            if not isinstance(name, str) or name not in allowed:
                raise ValueError(f"forbidden dependency {owner} -> {name}")
            dependencies[field].add(name)
    return dependencies["deps"], dependencies["test_deps"]


def line_number(source, offset):
    return source.count("\n", 0, offset) + 1


def identifier_words(identifier):
    camel = re.sub(r"([A-Z])([A-Z][a-z])", r"\1_\2", identifier)
    snake = re.sub(r"([a-z0-9])([A-Z])", r"\1_\2", camel)
    return [word.lower() for word in snake.split("_") if word]


def glossary_bans(glossary):
    bans = {}
    term = None
    for line in glossary.read_text().splitlines():
        line = line.strip()
        if line.startswith("#"):
            term = None
        if line.startswith("**") and line.endswith("**:"):
            term = line[2:-3]
        if line.startswith("_Banned in code_:"):
            for phrase in line.split(":", 1)[1].split(","):
                words = tuple(phrase.lower().split())
                if not words or not term:
                    raise ValueError(f"{glossary}: banned wording needs a phrase and a glossary term")
                bans[words] = term
    if not bans:
        raise ValueError(f"{glossary}: no banned wording found")
    return bans


def direct_access(tokens, index, members):
    token = tokens[index]
    if token.name not in members:
        return False
    previous = tokens[index - 1].text if index else ""
    following = tokens[index + 1].text if index + 1 < len(tokens) else ""
    return previous == "import" or (following == "." and previous != ".")


def source_problems(path, source, owner, members, declared, test_only, bans):
    tokens = []
    allowances = set()
    problems = []
    for token in lex(source, include_comments=True):
        if token.kind != "comment":
            tokens.append(token)
            continue
        line = line_number(source, token.start)
        if match := DIRECTIVE.fullmatch(token.text):
            guard, word, _reason = match.groups()
            allowances.add((line, guard, word))
        elif re.match(r"//\s*(glossary|narrowing)-allow\b", token.text):
            problems.append(f"{path}:{line}: guard exception needs a name and a reason")
    namespaces = []
    for index, token in enumerate(tokens):
        if token.kind != "id":
            continue
        line = line_number(source, token.start)
        location = f"{path}:{line}"

        def allowed(guard, word):
            return any((at, guard, word) in allowances for at in (line - 1, line))

        following = [part.text for part in tokens[index + 1:index + 3]]
        if token.text == "namespace":
            namespaces.append(following[0] if following else "")
            if following[:1] != [owner] or following[1:2] == ["."]:
                problems.append(f"{location}: namespace must be {owner}")
        if direct_access(tokens, index, members) and token.name not in {owner, *declared, *test_only}:
            problems.append(f"{location}: undeclared package access {owner} -> {token.name}")
        if token.text == "extern" or (token.name == "std" and following == [".", "Unsafe"]):
            problems.append(f"{location}: native FFI and std.Unsafe are forbidden")
        words = identifier_words(token.name)
        for phrase, term in bans.items():
            if any(words[start:start + len(phrase)] == list(phrase) for start in range(len(words))):
                word = " ".join(phrase)
                if not allowed("glossary", word):
                    problems.append(f"{location}: {token.name} uses {word!r}. Glossary term is {term!r}")
        if NARROW.fullmatch(token.name) and following[:1] == ["("]:
            if not allowed("narrowing", token.name):
                problems.append(f"{location}: {token.name} needs a checked conversion or a narrowing-allow reason")
    if not namespaces:
        problems.append(f"{path}: missing namespace {owner}")
    return problems


def is_test_file(path):
    return path.name == "tests.blood" or path.name.endswith(("_tests.blood", "_spec.blood"))


def walk_sources(root):
    return sorted(
        path for path in root.rglob("*.blood")
        if not any(part.startswith(".") for part in path.relative_to(root).parts)
    )


def check_workspace(root, glossary, edges=ALLOWED):
    bans = glossary_bans(glossary)
    problems = []
    for path in root.rglob("*"):
        name = path.name.casefold()
        if name == "verification":
            problems.append(f"{path}: workspace verification path can shadow the pinned fixtures")
        if name == "blood-lint.json":
            problems.append(f"{path}: Blood lint overrides are forbidden")
    manifests = {root / "workspace.blood"}
    try:
        workspace = Manifest(root / "workspace.blood").read("Workspace")
        members = workspace.get("members")
        if (workspace.keys() != {"toolchain", "members"} or workspace.get("toolchain") != VERSION
                or not isinstance(members, list) or sorted(members) != sorted(edges)):
            raise ValueError(f"require toolchain {VERSION} and the exact workspace members")
        if Manifest(root / "package.lock").read("Lock") != {"deps": []}:
            raise ValueError("lock must contain no external packages")
    except (OSError, ValueError, TypeError) as error:
        problems.append(f"workspace: {error}")

    seen = set()
    for owner, permitted in edges.items():
        package = root / owner
        manifest = package / "package.blood"
        manifests.add(manifest)
        if package.is_symlink() or manifest.is_symlink():
            problems.append(f"{package}: package paths must not be symlinks")
            continue
        try:
            deps, test_deps = package_dependencies(manifest, owner, permitted)
        except (OSError, ValueError) as error:
            problems.append(f"{manifest}: {error}")
            continue
        for path in sorted(package.rglob("*")):
            relative = path.relative_to(package)
            if any(part.startswith(".") for part in relative.parts):
                continue
            if path.is_symlink():
                problems.append(f"{path}: source and fixture paths must not be symlinks")
            if path.suffix != ".blood" or path in manifests or not path.is_file() or path.is_symlink():
                continue
            seen.add(path)
            if len(relative.parts) > 1 and relative.parts[0] != "src":
                problems.append(f"{path}: put source in the package root or src/")
                continue
            if path.name in {"workspace.blood", "package.blood"}:
                problems.append(f"{path}: nested manifests are forbidden")
                continue
            try:
                problems.extend(source_problems(
                    path, path.read_text(), owner, edges, deps,
                    test_deps if is_test_file(path) else set(), bans,
                ))
            except (OSError, ValueError) as error:
                problems.append(f"{path}: {error}")
    # These oracle inputs are built in separate workspaces.
    standalone = {
        root / "oracles/rules/package.blood",
        root / "oracles/rules/rules_oracle.blood",
        root / "oracles/search/package.blood",
        root / "oracles/search/search_oracle.blood",
    }
    for path in set(walk_sources(root)) - manifests - seen - standalone:
        problems.append(f"{path}: source does not belong to a declared package")
    for path in (root / "workspace.blood", root / "package.lock"):
        if path.is_symlink():
            problems.append(f"{path}: workspace inputs must not be symlinks")
    return sorted(problems)
