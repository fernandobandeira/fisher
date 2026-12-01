#!/usr/bin/env python3
"""Classifies difference groups against the decided classes.

    python classify.py <groups.json> [<minimized.json>]

Rebuild addition: the pilot classified by hand. The classes are the ones decided
in the pilot results comment on fisher-6bx ("Covered by a decision") and the five
decisions in the fisher-cke epic body. Anything a rule here does not name is
UNDECIDED, and any reader disagreement is reported as one whatever its class:
after PR #213 the readers should agree on every class.
"""
import json
import re
import sys

STRICTER = "fisher stays stricter than Stockfish (fisher-qy2 decision, fisher-og6, fisher-2ou)"
CLASSES = {
    "clocks": "Halfmove clock or fullmove number malformed, fullmove 0, Unicode whitespace in a clock: "
              "stricter on clocks (fisher-qy2 decision; fisher-b0b)",
    "castling": "Castling letters, duplicates, or rights without the king and rook at home: "
                "stricter on castling (fisher-qy2 decision; fisher-4h7)",
    "en-passant": "En passant field malformed, or without the pawns: stricter on en passant (fisher-qy2 decision)",
    "word-before-position": "A word before position: fisher reads the command, Stockfish answers Unknown command "
                            "(UCI specification; expectations/uci/unknown-input.uci)",
    "startpos-word": "position startpos <word>: Stockfish consumes the word, fisher rejects "
                     "(expectations/uci/rejected-position.uci; fisher-aii, confirmed 2026-11-30)",
    "ec3-large-counters": "Halfmove clock above 32767 or game ply out of Stockfish's range: "
                          "accept up to u64 (fisher-ec3 decision)",
}


def classify(sig, example):
    parts = sig.split(" | ")
    f, r, c, s = parts[:4]
    rest = parts[4:]
    readers_agree = f == r == c and "F!=R" not in rest and "F!=C" not in rest
    if not readers_agree:
        return "READER-DISAGREEMENT"
    msg = rest[0] if f == "R" and rest else ""
    sfmsg = next((p for p in rest if p.startswith(("Unsupported", "Invalid", "Illegal", "Unknown"))), "")
    if f == "A" and s == "R" and ("Rule50 counter out of range" in sfmsg or "Game ply out of range" in sfmsg):
        return "ec3-large-counters"
    if f == "R" and s == "A":
        if "halfmove" in msg or "fullmove" in msg:
            return "clocks"
        if "castling" in msg:
            return "castling"
        if "en passant" in msg:
            return "en-passant"
        if "expected moves after startpos" in msg:
            return "startpos-word"
    if f == "A" and s == "I" and not re.match(r"^[\t\x0b\x0c ]*position(?:[\t\x0b\x0c ]|$)", example):
        return "word-before-position"
    return "UNDECIDED"


def main():
    groups = json.load(open(sys.argv[1]))
    minimized = {}
    if len(sys.argv) > 2:
        minimized = {m["signature"]: m for m in json.load(open(sys.argv[2]))}
    for g in groups:
        g["class"] = classify(g["signature"], g["example"])
        m = minimized.get(g["signature"])
        if m is not None:
            g["minimized"] = m["minimized"]
            g["fresh_signature"] = m["fresh_signature"]
            g["replay"] = m["replay"]
    json.dump(groups, open(sys.argv[1], "w"), indent=1, ensure_ascii=False)
    by = {}
    for g in groups:
        by.setdefault(g["class"], []).append(g)
    for cls, gs in sorted(by.items(), key=lambda kv: -sum(g["count"] for g in kv[1])):
        print(f"\n## {cls}: {sum(g['count'] for g in gs)} commands, {len(gs)} signatures")
        print("   ", CLASSES.get(cls, "no decision covers this"))
        for g in gs:
            print(f"   {g['count']:6}  {g['signature'][:130]}")
            if "minimized" in g:
                print(f"           min {json.dumps(g['minimized'], ensure_ascii=True)}")


if __name__ == "__main__":
    main()
