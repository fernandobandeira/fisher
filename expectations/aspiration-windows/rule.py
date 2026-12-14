"""The rule for aspiration windows, as the coordinator fixed it on
fisher-2a6.3 on 2026-12-14 at 06:07 UTC (Beads comment 80c773b8), written
as arithmetic by the stager of fisher-2a6.3 before any case was chosen.

It decides, for one depth of one `go`, whether the root starts with narrow
bounds, and which attempts follow from the score the depth really has. It
knows nothing of fisher's search: it is given the depth, the number of
variations requested (before any clipping), whether the root has a
tablebase rank, what the same `go` finished at the depth before (if
anything), and the exact score of this depth from the reference.

`FAULTS` are broken copies of the rule. `derive.py --controls` shows that
each changes at least one staged line, so the staged cases tell each of
them from the rule.
"""

FULL = (-(2**31 - 1), 2**31 - 1)  # (-i32::MAX, i32::MAX)
WIDTHS = (32, 128)
CHECKMATE = 100_000
MATE_BAND = 99_745  # CHECKMATE - 255: a score this far from 0 or further is a mate distance
TABLEBASE = frozenset({"tb-exact", "tb-bound"})
ORDINARY = frozenset({"eval", "rule"})

FAULTS = {
    "from-depth-4": "windows start at depth 4 or later",
    "from-depth-6": "windows start at depth 6 or later",
    "strict-bounds": "an attempt fails only beyond a bound, not on it",
    "lower-equality-passes": "a result equal to the lower bound does not fail",
    "upper-equality-passes": "a result equal to the upper bound does not fail",
    "towards-failure": "after a failure the bounds move towards the failing side only, as Stockfish's do",
    "third-narrow": "after two failures a third narrow attempt (s-512, s+512) comes before full bounds",
    "one-width": "after the first failure, full bounds at once",
    "widths-swapped": "the first attempt is (s-128, s+128) and the second (s-32, s+32)",
    "multipv-ignored": "a window starts whatever the number of variations requested",
    "clipped-multipv": "the number of variations is read after clipping to the eligible moves",
    "ranked-ignored": "a window starts at a root with a tablebase rank",
    "gap-ignored": "a window starts on the last finished score of the go, even with a depth missing between",
    "mate-ignored": "a window starts on a mate distance",
    "tablebase-ignored": "a window starts on a tablebase score",
    "value-only": "the origin is read from the value alone: 0, 1 and -1 never start a window",
    "any-probe": "a window never starts once a table answered a probe in the depth before",
    "restricted-bypass": "a root restricted by searchmoves never starts a window",
}


def is_mate(score):
    return abs(score) >= MATE_BAND


def start(depth, requested, clipped, ranked, previous, fault=None):
    """("narrow", []) or ("full", reasons).

    `previous` is None when the same go finished no depth before, or a dict
    with the depth it finished last, its score, the origin of the selected
    score (the source of the variation the search selected under the move that
    depth keeps first under D73; not the union over every tied move or every
    optimal variation: 3f90c89e as the coordinator settled it after 330c285f;
    "unresolved" when that source is not known), whether its principal
    variation is nonempty, the tablebase hits of that depth, and whether
    the root is restricted."""
    reasons = []
    least = {"from-depth-4": 4, "from-depth-6": 6}.get(fault, 5)
    if depth < least:
        reasons.append("depth below 5")
    count = clipped if fault == "clipped-multipv" else requested
    if count != 1 and fault != "multipv-ignored":
        reasons.append("more than one variation requested")
    if ranked and fault != "ranked-ignored":
        reasons.append("tablebase rank at the root")
        return "full", reasons
    if previous is None or (previous["depth"] != depth - 1 and fault != "gap-ignored"):
        reasons.append("no finished depth d-1 in this go")
        return "full", reasons
    if not previous["pv"]:
        reasons.append("no principal variation at d-1")
    if previous["score"] is None:
        reasons.append("no exact score at d-1")
        return "full", reasons
    # Under a fault that ignores a kind of score, that kind counts as
    # ordinary, so the fault starts a window on it and does not merely fall
    # through to another reason for full bounds.
    ordinary = ORDINARY
    if fault == "mate-ignored":
        ordinary = ordinary | {"mate"}
    if fault == "tablebase-ignored":
        ordinary = ordinary | TABLEBASE
    tags = previous["tags"]
    if is_mate(previous["score"]) and fault != "mate-ignored":
        reasons.append("mate distance at d-1")
    elif "unresolved" in tags:
        # The source of the selected score is not known. The source is the
        # variation the search selected (the coordinator's settlement of
        # 3f90c89e after 330c285f); other optimal variations with other sources
        # never make a known source unresolved.
        reasons.append("origin of the selected score at d-1 unresolved")
    elif tags & TABLEBASE and fault != "tablebase-ignored":
        reasons.append("tablebase score at d-1")
    elif not tags <= ordinary:
        reasons.append("origin at d-1 not known to be ordinary")
    if fault == "value-only" and previous["score"] in (-1, 0, 1):
        reasons.append("value 0, 1 or -1 (fault)")
    if fault == "any-probe" and previous.get("hits", 0) > 0:
        reasons.append("a table answered at d-1 (fault)")
    if fault == "restricted-bypass" and previous.get("restricted"):
        reasons.append("restricted root (fault)")
    return ("full", reasons) if reasons else ("narrow", [])


def fails(low, high, v, fault=None):
    """"fail-low", "fail-high" or None for a result inside."""
    lower_equal = fault not in ("strict-bounds", "lower-equality-passes")
    upper_equal = fault not in ("strict-bounds", "upper-equality-passes")
    if v < low or (v == low and lower_equal):
        return "fail-low"
    if v > high or (v == high and upper_equal):
        return "fail-high"
    return None


def attempts(s, v, fault=None):
    """The attempts at one depth that starts narrow about s, whose exact score
    is v: [(low, high, outcome, reason)], outcome fail-low, fail-high or
    exact. The last is always exact."""
    widths = WIDTHS[::-1] if fault == "widths-swapped" else WIDTHS
    if fault == "one-width":
        widths = widths[:1]
    if fault == "third-narrow":
        widths = widths + (512,)
    result = []
    low, high = s - widths[0], s + widths[0]
    reason = "narrow start"
    for index, width in enumerate(widths):
        if index > 0:
            if fault == "towards-failure":
                previous = result[-1][2]
                low, high = (s - width, high) if previous == "fail-low" else (low, s + width)
            else:
                low, high = s - width, s + width
        outcome = fails(low, high, v, fault)
        if outcome is None:
            result.append((low, high, "exact", reason))
            return result
        result.append((low, high, outcome, reason))
        reason = f"after {outcome}"
    result.append((FULL[0], FULL[1], "exact", f"{reason}, second failure" if len(widths) > 1 else reason))
    return result


def depth_attempts(depth, requested, clipped, ranked, previous, v, fault=None):
    """The attempts of one depth: full bounds once with the reasons, or the
    narrow attempts about the previous score."""
    kind, reasons = start(depth, requested, clipped, ranked, previous, fault)
    if kind == "full":
        return [(FULL[0], FULL[1], "exact", "full: " + "; ".join(reasons))]
    return attempts(previous["score"], v, fault)
