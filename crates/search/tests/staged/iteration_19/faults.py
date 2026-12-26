"""Run independent faults on an activated scratch export, restoring each path."""

import argparse
from pathlib import Path
import subprocess

ROOT = Path(__file__).resolve().parents[5]
SEARCH = "crates/search/src/lib.rs"
DEEPENING = "crates/deepening/src/lib.rs"
UCI = "crates/uci/src/lib.rs"
READER = "crates/tablebase/src/probe.rs"
TRANSCRIPTS = "crates/fisher/tests/staged/iteration_19/transcripts.rs"

CHECKS = ("search", "--lib", "discovered_and_castling_checks_receive_the_ordinary_depth")
DIRECT = ("search", "--lib", "direct_controls_retain_their_attempts_and_effects")
ROOTS = ("search", "--lib", "the_actual_root_never_reduces_and_the_exact_mode_never_reduces_below_it")
READER_CHECK = ("search", "--lib", "the_real_reader_refuses_the_staged_damaged_files_at_the_staged_positions")
MATES = ("fisher", "--test=transcripts", "exact_transcripts_prove_mates_and_deliver_legal_variations")
CLAIMS = ("fisher", "--test=transcripts", "the_mate_judge_matches_staged_proofs_for_wins_losses_and_lower_places")

RECEIVER = """                    let value = search_position(
                        position,
                        ply,
                        bounds,
                        progress,
                        replies,"""
CHECKING = "position.is_in_check() && ply == 2"

FAULTS = {
    "extra-shorter-check": (
        SEARCH, RECEIVER,
        f"""                    let remaining = replies.len() - usize::from({CHECKING});
{RECEIVER.removesuffix("replies,")}&mut replies[..remaining],""",
        CHECKS, "discovered-check #4 d6b5: only receiving position, ply and depth",
    ),
    "wrong-receiving-ply": (
        SEARCH, RECEIVER,
        RECEIVER.replace("                        ply,", f"                        ply + u8::from({CHECKING}),"),
        CHECKS, "discovered-check #4 d6b5: only receiving position, ply and depth",
    ),
    "wrong-receiving-bounds": (
        SEARCH, RECEIVER,
        RECEIVER.replace("                        bounds,", f"                        (bounds.0 - i32::from({CHECKING}), bounds.1),"),
        CHECKS, "discovered-check #4 d6b5: only receiving bounds",
    ),
    "lookup-miss-omitted": (
        SEARCH, "        self.table.probe_value_with_repetition(",
        """        if position.is_in_check() && depth.0 == 2 {
            return (None, None);
        }
        self.table.probe_value_with_repetition(""",
        CHECKS, "discovered-check #4 d6b5: missing actual lookup",
    ),
    "reply-on-path-twice": (
        SEARCH, """        progress.earlier.push(position);
        let result = search(position, progress);
        progress.earlier.pop();""",
        f"""        progress.earlier.push(position);
        if {CHECKING} {{
            progress.earlier.push(position);
        }}
        let result = search(position, progress);
        progress.earlier.pop();
        if {CHECKING} {{
            progress.earlier.pop();
        }}""",
        CHECKS, "discovered-check #4 d6b5: only holds the reply once",
    ),
    "leaked-position": (
        SEARCH, """        let result = search(position, progress);
        progress.earlier.pop();""",
        f"""        let result = search(position, progress);
        if !({CHECKING}) {{
            progress.earlier.pop();
        }}""",
        CHECKS, "earlier positions leaked",
    ),
    "double-charge": (
        SEARCH, "    progress.nodes += 1;\n    progress.selective_depth",
        "    progress.nodes += 2;\n    progress.selective_depth",
        DIRECT, "one charge and draw decision per play",
    ),
    "draw-decision-twice": (
        SEARCH, """    search_reached(&position, ply, progress, |position, progress| {
        search(position, progress, before_node)
    })""",
        """    search_reached(&position, ply, progress, |position, progress| {
        search_reached(position, ply, progress, |position, progress| {
            search(position, progress, before_node)
        })
    })""",
        DIRECT, "one charge and draw decision per play",
    ),
    "reply-reset-lost": (
        SEARCH, """        let plies_before_reset = if played.halfmove_clock() == 0 {
            0""",
        """        let plies_before_reset = if played.halfmove_clock() == 0 {
            1""",
        DIRECT, "max of attempts with the move applied once",
    ),
    "length-adjusted-twice": (
        SEARCH, "    .map(|value| value.before_move(&position))",
        "    .map(|value| value.before_move(&position).before_move(&position))",
        DIRECT, "the same play adjusted the length twice",
    ),
    "ordinary-write-omitted": (
        SEARCH, """        if !self.below_null_move {
            self.table.remember_value(""",
        """        if !self.below_null_move && depth.0 == 99 {
            self.table.remember_value(""",
        DIRECT, "ordinary writes from this attempt",
    ),
    "mode-ignored": (
        SEARCH, "    progress.selective_search = selective;\n    if let RootTablebase",
        "    progress.selective_search = true;\n    if let RootTablebase",
        ROOTS, "assertion `left == right` failed",
    ),
    "reader-error-swallowed": (
        READER, "        self.wdl(position, &board)?\n            .map(|result| Wdl::from_value(result.value))",
        "        self.wdl(position, &board).unwrap_or(None)\n            .map(|result| Wdl::from_value(result.value))",
        READER_CHECK, "called `Result::unwrap_err()` on an `Ok` value",
    ),
    "finished-too-soon": (
        DEEPENING, "        if mate_found {", "        if mate_found || depth == 1 {",
        MATES, "wrong stopping depth",
    ),
    "proved-loss-does-not-stop": (
        DEEPENING, "        let mate_found = limits.mate_found(*score);",
        """        let mate_found = limits.mate_found(*score)
            && !matches!(score, Score::Mate { winning: false, .. });""",
        MATES, "the first proved mate did not stop the search",
    ),
    "illegal-variation": (
        UCI, '                    output.write_str(" pv")?;',
        '                    output.write_str(" pv a1a1")?;',
        MATES, "illegal variation move a1a1",
    ),
    "wrong-ponder": (
        UCI, 'write!(output, "bestmove {best_move} ponder {ponder_move}")',
        'write!(output, "bestmove {best_move} ponder {best_move}", best_move = best_move).map(|()| std::hint::black_box(ponder_move)).map(drop)',
        MATES, "bestmove and ponder",
    ),
    "false-first-place-loss": (
        TRANSCRIPTS, "if mate < 0 && place == 1", "if mate < 0 && place == 0",
        CLAIMS, '"verdict": "false"',
    ),
}


def test(command):
    crate, target, name = command
    return subprocess.run(
        ["cargo", "test", "--locked", "-p", crate, target, name, "--", "--nocapture"],
        cwd=ROOT, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True,
    )


def run_fault(name, log_directory):
    relative, old, replacement, command, expected = FAULTS[name]
    path = ROOT / relative
    original = path.read_bytes()
    encoded = old.encode()
    if original.count(encoded) != 1:
        raise ValueError(f"{name}: source edit did not match once in {relative}")
    try:
        path.write_bytes(original.replace(encoded, replacement.encode()))
        result = test(command)
    finally:
        path.write_bytes(original)
    restored = test(command)
    (log_directory / f"{name}-fault.log").write_text(result.stdout)
    (log_directory / f"{name}-restored.log").write_text(restored.stdout)
    if result.returncode == 0 or "running 1 test" not in result.stdout or expected not in result.stdout:
        raise ValueError(f"{name}: fault did not reach its intended failure (see logs)")
    if restored.returncode != 0 or "1 passed; 0 failed" not in restored.stdout:
        raise ValueError(f"{name}: the same test did not pass after restoration (see logs)")
    print(f"{name}: {command[-1]} failed at {expected!r}, then passed", flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("logs", type=Path)
    parser.add_argument("fault", nargs="*", choices=tuple(FAULTS))
    args = parser.parse_args()
    source_check = Path(__file__).with_name("activate.py")
    subprocess.run(["python3", str(source_check), "check"], check=True)
    args.logs.mkdir(parents=True, exist_ok=True)
    for name in args.fault or FAULTS:
        run_fault(name, args.logs)
    subprocess.run(["python3", str(source_check), "check"], check=True)


if __name__ == "__main__":
    main()
