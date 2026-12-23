// Prints what Stockfish 19's own Position does on a null move, for each FEN on
// standard input. Written for fisher-d4k.2.2 on 2026-12-23. ../README.md says
// how to build it against the pinned source. fisher's build never sees it.
//
// One line per FEN, tab separated: the FEN, then `unread`, `in check`, or
//   the FEN after do_null_move, as Position::fen prints it
//   gamePly before and after
//   `same` when undo_null_move restores the FEN, key, gamePly and rule50
// do_null_move asserts that the side to move is not in check, so the driver
// asks checkers() first. search.cpp line 975 does the same.

#include <iostream>
#include <string>

#include "attacks.h"
#include "position.h"

using namespace Stockfish;

int main() {
    Attacks::init();
    Position::init();
    for (std::string line; std::getline(std::cin, line);)
    {
        Position  pos;
        StateInfo first, second;
        std::cout << line << '\t';
        if (pos.set(line, false, &first))
        {
            std::cout << "unread\n";
            continue;
        }
        if (pos.checkers())
        {
            std::cout << "in check\n";
            continue;
        }
        const std::string fen   = pos.fen();
        const Key         key   = pos.key();
        const int         ply   = pos.game_ply();
        const int         clock = pos.rule50_count();
        pos.do_null_move(second);
        std::cout << pos.fen() << '\t' << ply << ' ' << pos.game_ply() << '\t';
        pos.undo_null_move();
        const bool same = pos.fen() == fen && pos.key() == key && pos.game_ply() == ply
                       && pos.rule50_count() == clock;
        std::cout << (same ? "same" : "differs") << '\n';
    }
}
