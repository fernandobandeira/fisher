"""Inject one fault at a time in an activated disposable checkout."""

from pathlib import Path
from subprocess import PIPE, STDOUT, run

SEARCH = ("-p", "search", "--lib")
TRANSCRIPTS = ("-p", "fisher", "--test", "transcripts")
UCI = ("-p", "uci", "--test", "threaded_session")
DEEPENING = ("-p", "deepening", "--lib")
SITES = "crates/search/src/tests/static_exchange_evaluation/horizon_sites.rs"
ASPIRATION = "crates/search/src/tests/aspiration_windows.rs"
RULE = "crates/search/src/tests/support/principal_variation.rs"
FISHER_RULE = "crates/fisher/tests/support/principal_variation.rs"
FISHER_EXCHANGE = "crates/fisher/tests/support/horizon_eligibility.rs"

def check(name, path, before, after, target, test, diagnostic):
    path = Path(path)
    original = path.read_bytes()
    before, after = before.encode(), after.encode()
    if original.count(before) != 1:
        raise ValueError(f"{name}: source anchor occurs {original.count(before)} times")
    try:
        path.write_bytes(original.replace(before, after, 1))
        result = run(
            ["cargo", "test", "--locked", *target, test],
            stdout=PIPE, stderr=STDOUT,
        )
        output = result.stdout.decode(errors="replace")
        if result.returncode == 0 or diagnostic not in output or "test result: FAILED." not in output:
            raise ValueError(f"{name}: expected {diagnostic!r}\n{output}")
        print(f"{name}: {diagnostic}", flush=True)
    finally:
        path.write_bytes(original)


def change_plays(name, site, expression):
    check(name, SITES, "let (score, played) = observe(witness)?;",
          f'let (score, mut played) = observe(witness)?;\n'
          f'        if witness.site.name == "{site}" {{ {expression} }}',
          SEARCH, "the_horizon_keeps_exactly_the_staged_plays", site)


def main():
    change_plays("kept losing capture", "eligible-quiescence-search", 'played.insert(3, "f1b5".into());')
    change_plays("discarded equality", "equal-alone", 'played.retain(|movement| movement != "c3d2");')
    change_plays("discarded winning capture", "defended-and-winning", "played.clear();")
    change_plays("discarded queen promotion", "queen-promotion-into-attack", "played.clear();")
    change_plays("lost sole evasion", "in-check-only-a-losing-capture", "played.clear();")
    change_plays("discarded inside the depth", "eligible-inside-the-depth", 'played.retain(|movement| movement != "a2c2");')
    change_plays("discarded at the root", "alone-at-the-root", 'played.retain(|movement| movement != "e1e5");')
    change_plays("ended the position on a loss", "eligible-quiescence-search", "played.clear();")
    change_plays("ended the move loop on a loss", "eligible-quiescence-search", 'played.retain(|movement| movement != "c7c8q");')
    change_plays("losing last among captures", "eligible-two-captures-in-check", "played.swap(0, 1);")
    change_plays("losing last among evasions", "eligible-two-captures-in-check", "played.rotate_left(1);")
    change_plays("charged a queen for captured underpromotions", "capture-promotions",
                 'played.retain(|movement| !["h7g8n", "h7g8b", "h7g8r"].contains(&movement.as_str()));')
    change_plays("kept the capture two plies past the horizon", "two-plies-past-the-horizon", 'played.push("f3g3".into());')
    check("wrong parent of the forced evasion", SITES,
          "let reached = play_here(record, site.path)?;",
          'let reached = play_here(record, "b5h5 h4g3")?;',
          SEARCH, "the_horizon_keeps_exactly_the_staged_plays", "expected one play reaching b5h5 h4g3")
    original = "let (score, played) = observe(&witness)?;"
    for name, fault, diagnostic in [
        ("kept the sole legal capture", 'let _original = played; let played = vec![String::from("a8b7")];', '["a8b7"]'),
        ("false stalemate", 'let _original = score; let score = "cp 0";', '"cp 0"'),
    ]:
        check(name, SITES, original, original + "\n    " + fault, SEARCH,
              "the_only_legal_move_can_lose_without_stalemate", diagnostic)
    for path, crate in [(RULE, SEARCH), (FISHER_RULE, TRANSCRIPTS)]:
        check("accepted score-correct losing principal variation", path,
              "if position.is_check() || eligible_outside_check(position, legal) {",
              "if position.is_check() || legal.is_capture() || eligible_outside_check(position, legal) {",
              crate, "a_score_correct_principal_variation_cannot_use", "left: Ok(())")
    check("accepted losing aspiration play", ASPIRATION,
          "&& !eligible_outside_check(position, movement)",
          "&& !movement.is_capture() && !eligible_outside_check(position, movement)",
          SEARCH, "replayed_plays_apply_the_horizon_rule_after_the_root", "admitted the score-correct cp -494 path")
    check("wrong actual table path", ASPIRATION,
          'eq(["c1b1", "a3b2"])', 'eq(["c1b1", "a3a2"])',
          SEARCH, "every_finished_depth_matches_plain_minimax", "no exact table draw on c1b1 a3b2")
    check("early refusal", ASPIRATION, "asks > limit", "asks >= limit",
          SEARCH, "the_d181_refusal_follows_the_mating_root_move", "D181 refused at a different callback")
    check("one nonempty exchange cell", "crates/search/src/tests/past_the_horizon/exchanges.rs",
          "g1f2 cp 430, the reference cp 411", "g1f2 cp 431, the reference cp 411",
          SEARCH, "every_broken_reference_fails_an_exchange", "g1f2 cp 431")
    check("bad deepening FORK bound", "crates/deepening/src/tests.rs", "15 + 557).contains", "15 + 14).contains",
          DEEPENING, "the_fork_keeps_the_last_finished_depth_under_the_tables", "FAILED")
    check("bad threaded FORK bound", "crates/uci/tests/threaded_session.rs", "15 + 557).contains", "15 + 14).contains",
          UCI, "commands_on_either_side_of_the_depth_limit_under_the_tables", "FAILED")


def additional_controls():
    session = "verification/expectations/go-mate/sessions/interrupted-depth.uci"
    nodes = "verification/expectations/uci-depth-and-nodes/sessions/go-nodes.uci"
    data = Path("verification/expectations/past-the-horizon/iteration-17/active/aspiration-roots.tsv")

    check("published interruption score", session, "score cp 1306 nodes {nodes}", "score cp 1307 nodes {nodes}",
          TRANSCRIPTS, "go_mate_interrupted_depth", "score cp 1307")
    check("published 19/20 node boundary", nodes,
          "> go nodes 20\n< info depth 1 multipv 1 score cp 36 nodes 20",
          "> go nodes 20\n< info depth 1 multipv 1 score cp 36 nodes 21",
          TRANSCRIPTS, "go_nodes", "score cp 36 nodes 21")
    check("full window from union of origins at depth five", ASPIRATION,
          "let (result, hits) = result?;\n        Ok(ObservedDepth {",
          """let (result, hits) = result?;
            let mut record = record;
            if (self.run.name, depth) == ("selected-origin-tie", 5) {
                let root = record.roots.first_mut().ok_or("missing tie attempt")?;
                root.reason = observer::RootReason::Bypass(vec![observer::Bypass::OtherOrigin]);
                record.attempts.get_mut(root.index).ok_or("missing bounds")?.bounds = FULL_BOUNDS;
            }
            Ok(ObservedDepth {""",
          SEARCH, "natural_runs_use_the_staged_root_attempts", "child searched at wrong depth or effective window")
    check("lost retained move at depth four", ASPIRATION,
          "let (result, hits) = result?;",
          '''let (mut result, hits) = result?;
            if (self.run.name, depth) == ("selected-origin-tie", 4)
                && let Some(finished) = &mut result
                && let Some(first) = finished.variations.first_mut()
            {
                let alternative = self.eligible.iter().copied().find(|&movement| move_text(movement) == "c1b1").ok_or("missing alternative")?;
                first.1 = vec![alternative];
            }''',
          SEARCH, "every_finished_depth_matches_plain_minimax", "selected-origin-tie depth 4")
    for name in ("selected-origin", "selected-origin-tie"):
        line = next(line for line in data.read_text().splitlines(keepends=True)
                    if line.startswith(f"depth\t{name}\t1\t"))
        check("missing " + name + " depth", data, line, "", SEARCH,
              "every_staged_aspiration_root_record_is_present", "(26, 124, 5,")


def stored_origin_controls():
    after_search = "let (result, hits) = result?;\n        Ok(ObservedDepth {"
    before_observation = "let (result, hits) = result?;"
    cases = [
        (4, "self.order.previous_depth.as_mut().ok_or(\"missing stored depth\")?.origin = crate::ScoreOrigin::Evaluation;",
         "selected-origin-tie depth 4: stored depth 4 origin eval, replayed rule"),
        (5, """let finished = result.as_ref().ok_or("missing selected result")?;
            let chosen = &finished.variations.first().ok_or("missing selected path")?.1;
            let source = self.replayed_origin(depth, chosen)?;
            self.order.previous_depth.as_mut().ok_or("missing stored depth")?.origin =
                if source == "rule" { crate::ScoreOrigin::Tablebase } else { crate::ScoreOrigin::DrawByRule };""",
         "selected-origin-tie depth 5: stored depth 5 origin"),
        (5, "self.order.previous_depth = None;",
         "selected-origin-tie depth 5: no stored depth for replayed"),
        (5, "self.order.previous_depth.as_mut().ok_or(\"missing stored depth\")?.depth = 4;",
         "selected-origin-tie depth 5: stored depth 4 origin"),
    ]
    for depth, mutation, diagnostic in cases:
        replacement = (
            f"{before_observation}\n"
            f'        if (self.run.name, depth) == ("selected-origin-tie", {depth}) {{\n'
            f"            {mutation}\n"
            "        }\n"
            "        Ok(ObservedDepth {"
        )
        check(diagnostic, ASPIRATION, after_search, replacement, SEARCH,
              "every_finished_depth_matches_plain_minimax_and_replays_every_place", diagnostic)


def fisher_exchange_controls():
    exchange_test = "independently_calculated_exchanges_equal_the_published_and_chosen_values"
    attacker_key = "(material(movement.role()), movement.from())"
    for name, before, after, diagnostic in [
        ("cannot stop recapturing", "from_forced_capture(position, reply).max(0)",
         "from_forced_capture(position, reply)", "leorik-2 d6f4\n  left: -100\n right: 0"),
        ("reversed origin-square order", attacker_key,
         "(material(movement.role()), std::cmp::Reverse(movement.from()))",
         "leorik-45 f5c2\n  left: 100\n right: -100"),
        ("most valuable attacker first", attacker_key,
         "(std::cmp::Reverse(material(movement.role())), movement.from())",
         "leorik-4 h5g4\n  left: 100\n right: 0"),
    ]:
        check(name, FISHER_EXCHANGE, before, after, TRANSCRIPTS, exchange_test, diagnostic)
    check("admits a mild losing capture", FISHER_EXCHANGE,
          "exchange(position, movement) >= 0", "exchange(position, movement) >= -200",
          TRANSCRIPTS, "outside_check_the_staged_losing_capture_is_ineligible_and_zero_and_winning_are_eligible",
          "equal-winning-losing e4b4 at exchange value -100\n  left: true\n right: false")


if __name__ == "__main__":
    main()
    additional_controls()
    stored_origin_controls()
    fisher_exchange_controls()
