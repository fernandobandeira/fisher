#!/usr/bin/env python3
"""Adds (or with --revert removes) the uncommitted fuzz shims in a fisher source tree.

    python3 apply_shims.py <tree>            # apply
    python3 apply_shims.py <tree> --check    # say whether they are applied, change nothing
    python3 apply_shims.py <tree> --revert   # remove exactly what apply added

The shim code is the pilot's (fisher-6bx, session 28bba7cb at bacc6e2), in its final
stdin-server form. One adaptation for the current readers: `setup_position` now
returns `(Position, Arc<[Position]>)` (the earlier positions), so the fisher shim
takes the first element. Every other reader entry point the shims call kept its
pilot-time signature: uci `command::parse_command`, the runner's `command_tokens`,
`reference_command`, `reference_position` and `Tracked::fen`, and the checker's
`command_tokens`, `recognized_command` and `position`.

The shims only append code. They never edit a reader. Never commit them.
"""
import argparse
import sys
from pathlib import Path

MARKER = "// FUZZ PILOT SHIM (fisher-6bx)"

# crates/uci/src/lib.rs -- the hidden export (the pilot's text verbatim).
LIB = """
// FUZZ PILOT SHIM (fisher-6bx), uncommitted. Calls the real command reader and
// the real setup_position. Returns None when the line is not a position command.
#[doc(hidden)]
#[must_use]
pub fn fuzz_position(line: &str) -> Option<Result<String, String>> {
    match command::parse_command(line) {
        command::Input::Handled(command::Command::Position(parsed)) => Some(
            parsed
                .map_err(|cause| cause.to_string())
                .and_then(session::fuzz_setup),
        ),
        _ => None,
    }
}
"""

# crates/uci/src/session.rs -- adapted: setup_position returns a pair now.
SETUP = """
// FUZZ PILOT SHIM (fisher-6bx), uncommitted. The FEN fisher holds, and "|ep-legal"
// or "|ep-none" saying whether its en passant square has a legal capture.
pub(crate) fn fuzz_setup(command: PositionCommand) -> Result<String, String> {
    let (position, _earlier) = setup_position(command)?;
    let fen = position.to_fen();
    let ep = fen.split(' ').nth(3).unwrap_or("-").to_owned();
    let legal = ep != "-"
        && position.legal_moves().into_iter().any(|movement| {
            movement.to().to_string() == ep
                && position
                    .piece_at(movement.from())
                    .is_some_and(|piece| piece.kind() == rules::PieceKind::Pawn)
        });
    Ok(format!("{fen}|{}", if legal { "ep-legal" } else { "ep-none" }))
}
"""

# crates/uci/tests/support/session_rules.rs (the pilot's text verbatim).
CHECKER = """
// FUZZ PILOT SHIM (fisher-6bx), uncommitted. Follows Model::command for an idle
// session: the real recognized_command and position.
pub(super) fn fuzz_position_line(line: &str) -> Option<Result<String, String>> {
    let mut words = command_tokens(line);
    match recognized_command(&mut words) {
        Some("position") => Some(
            position(words)
                .map(|chess| {
                    shakmaty::fen::Fen::from_position(&chess, shakmaty::EnPassantMode::Legal)
                        .to_string()
                })
                .ok_or_else(|| "invalid position".to_owned()),
        ),
        _ => None,
    }
}
"""

# The stdin server loop the pilot ended with (its 23:22:26 rewrite).
SERVER = """    use std::io::{BufRead as _, Write as _};
    std::panic::set_hook(Box::new(|_| {}));
    let stdin = std::io::stdin();
    let mut out = std::io::stdout().lock();
    for line in stdin.lock().lines() {
        let line = line.unwrap();
        let line = line.as_str();
        let result = std::panic::catch_unwind(|| CALL);
        let text = match result {
            Ok(None) => "I".to_owned(),
            Ok(Some(Ok(fen))) => format!("A {fen}"),
            Ok(Some(Err(cause))) => format!("R {}", cause.replace('\\n', " ")),
            Err(_) => "P panic".to_owned(),
        };
        writeln!(out, "@@ {text}").unwrap();
        out.flush().unwrap();
    }
"""

RUNNER_CALL = """{
            let text = String::from_utf8_lossy(line.as_bytes());
            let mut tokens = command_tokens(&text);
            match reference_command(&mut tokens) {
                Some("position") => Some(reference_position(tokens).map(|tracked| tracked.fen())),
                _ => None,
            }
        }"""

FISHER_TEST = """//! FUZZ PILOT SHIM (fisher-6bx), uncommitted. Reads commands on stdin and
//! writes `@@ <outcome>` for each with fisher's reader.


#[test]
#[ignore = "fuzz pilot shim"]
fn fuzz_fisher_reader() {
""" + SERVER.replace("CALL", "uci::fuzz_position(line)") + "}\n"

RUNNER_TEST = """
// FUZZ PILOT SHIM (fisher-6bx), uncommitted. Follows track_line for an idle
// runner: the real reference_command and reference_position.
#[test]
#[ignore = "fuzz pilot shim"]
fn fuzz_runner_reader() {
""" + SERVER.replace("CALL", RUNNER_CALL) + "}\n"

CHECKER_TEST = """
// FUZZ PILOT SHIM (fisher-6bx), uncommitted.
#[test]
#[ignore = "fuzz pilot shim"]
fn fuzz_checker_reader() {
""" + SERVER.replace("CALL", "session_rules::fuzz_position_line(line)") + "}\n"

APPENDED = {
    "crates/uci/src/lib.rs": LIB,
    "crates/uci/src/session.rs": SETUP,
    "crates/uci/tests/support/session_rules.rs": CHECKER,
    "crates/uci/tests/session_rules.rs": CHECKER_TEST,
    "crates/fisher/tests/transcripts.rs": RUNNER_TEST,
}
CREATED = {"crates/uci/tests/fuzz_shim.rs": FISHER_TEST}


def state(tree):
    """Per file: 'applied', 'clean', or 'foreign' (a marker this script did not write)."""
    out = {}
    for rel, code in APPENDED.items():
        src = (tree / rel).read_text()
        if src.endswith(code):
            out[rel] = "applied"
        elif MARKER in src:
            out[rel] = "foreign"
        else:
            out[rel] = "clean"
    for rel, code in CREATED.items():
        path = tree / rel
        if not path.exists():
            out[rel] = "clean"
        elif path.read_text() == code:
            out[rel] = "applied"
        else:
            out[rel] = "foreign"
    return out


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("tree", type=Path)
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--revert", action="store_true")
    mode.add_argument("--check", action="store_true")
    args = parser.parse_args()
    tree = args.tree.resolve()
    for rel in list(APPENDED) + list(CREATED):
        if rel in APPENDED and not (tree / rel).exists():
            parser.error(f"{tree / rel} is missing: is {tree} a fisher source tree?")
    now = state(tree)
    if args.check:
        for rel, s in now.items():
            print(f"{s:8} {rel}")
        return 0 if all(s == "applied" for s in now.values()) else 1
    if any(s == "foreign" for s in now.values()):
        parser.error("a different shim is present: " + ", ".join(r for r, s in now.items() if s == "foreign"))
    for rel, code in APPENDED.items():
        path = tree / rel
        src = path.read_text()
        if args.revert and now[rel] == "applied":
            path.write_text(src[: -len(code)])
            print("reverted", rel)
        elif not args.revert and now[rel] == "clean":
            path.write_text(src + code)
            print("applied ", rel)
    for rel, code in CREATED.items():
        path = tree / rel
        if args.revert and now[rel] == "applied":
            path.unlink()
            print("removed ", rel)
        elif not args.revert and now[rel] == "clean":
            path.write_text(code)
            print("created ", rel)
    return 0


if __name__ == "__main__":
    sys.exit(main())
