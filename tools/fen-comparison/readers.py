"""Run the fisher binary and the two test-only readers on identical lines."""

import subprocess


TESTS = {"runner": "fen_comparison_runner", "checker": "fen_comparison_checker"}
REJECTION = "info string position rejected:"
TIMEOUT = 60


def run_reader(name, command, data):
    try:
        result = subprocess.run(command, input=data.encode("utf-8"), capture_output=True, timeout=TIMEOUT)
    except subprocess.TimeoutExpired as error:
        raise RuntimeError(f"{name} timed out after {TIMEOUT} seconds") from error
    if result.returncode:
        stderr = result.stderr.decode("utf-8", errors="replace")
        raise RuntimeError(f"{name} exited with status {result.returncode}: {stderr}")
    # Only line feeds delimit protocol records. The generated commands also
    # contain other characters that str.splitlines would count as line breaks.
    return result.stdout.decode("utf-8").split("\n")


def binary_verdicts(binary, lines):
    data = "".join(f"{line}\nisready\n" for line in lines) + "quit\n"
    verdicts = []
    rejection = None
    for line in run_reader("binary", [binary], data):
        if line == "readyok":
            verdicts.append(rejection or "no rejection")
            rejection = None
        elif line.startswith(REJECTION) and rejection is None:
            rejection = line
        elif line:
            raise RuntimeError(f"unexpected fisher output: {line!r}")
    if len(verdicts) != len(lines) or rejection is not None:
        raise RuntimeError(f"expected {len(lines)} readyok responses, got {len(verdicts)}")
    return verdicts


def reference_verdicts(name, binary, lines):
    command = [binary, "--ignored", "--exact", TESTS[name], "--nocapture", "--test-threads=2"]
    output = run_reader(name, command, "".join(f"{line}\n" for line in lines))
    verdicts = [line.removeprefix("@@ ") for line in output if line.startswith("@@ ")]
    if len(verdicts) != len(lines):
        raise RuntimeError(f"expected {len(lines)} {name} verdicts, got {len(verdicts)}")
    for result in verdicts:
        verdict, _, payload = result.partition(" ")
        if verdict == "accept" and len(payload.split()) == (6 if name == "runner" else 4):
            continue
        if verdict == "reject" or result == "ignored":
            continue
        raise RuntimeError(f"unexpected {name} verdict: {result!r}")
    return verdicts


def compare_readers(binaries, lines):
    binary = binary_verdicts(binaries["binary"], lines)
    runner = reference_verdicts("runner", binaries["runner"], lines)
    checker = reference_verdicts("checker", binaries["checker"], lines)
    return zip(binary, runner, checker, strict=True)


def signature(results):
    binary, runner, checker = results
    runner_verdict, _, runner_fen = runner.partition(" ")
    checker_verdict, _, checker_fen = checker.partition(" ")
    positions_agree = None
    if runner_verdict == checker_verdict == "accept":
        positions_agree = runner_fen.split()[:4] == checker_fen.split()
    return binary.startswith(REJECTION), runner_verdict, checker_verdict, positions_agree


def disagreement(results):
    binary_rejected, runner, checker, positions_agree = signature(results)
    return runner != checker or binary_rejected != (runner == "reject") or positions_agree is False
