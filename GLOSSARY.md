# Fisher

The language of a chess engine: the game as the rules describe it, and the few words engine programmers add to it.

This is a seed. Each entry is here because mixing it up with its neighbour causes bugs. Challenge them in grilling, and add a term only when confusing it has a cost.

A `_Banned in code_` line is enforced by `scripts/check` on every identifier under `crates/`. An `_Avoid_` line is guidance for prose.

## Language

### The board

**Square**:
One of the 64 places on the board where a piece can stand, named by its file and rank, such as e4.
_Avoid_: field, cell, tile
_Banned in code_: tile

**File**:
One of the eight vertical lines of squares, lettered a to h. Never a file on disk, which is always called a path or a document.
_Avoid_: column
_Banned in code_: column, col

**Rank**:
One of the eight horizontal lines of squares, numbered 1 to 8 starting from White's side.
_Avoid_: row
_Banned in code_: row

### Pieces

**Color**:
White or Black.
_Avoid_: side, player

**Piece kind**:
Pawn, knight, bishop, rook, queen or king, without a color.
_Avoid_: piece type, role, figure
_Banned in code_: piece type, figure

**Piece**:
A piece kind together with a color, such as a white knight. A pawn is a piece here, unlike in a chess player's usage.
_Avoid_: man, figure

### The game

**Position**:
Everything the rules need to continue a game: which piece stands on which square, the side to move, the castling rights, the en passant square, the halfmove clock and the fullmove number.
_Avoid_: board, state, game state

**Starting position**:
The position a game of standard chess starts from, which UCI calls `startpos`. A search can start from any position, and that one is its root.
_Avoid_: initial position, opening position

**Side to move**:
The color that makes the next move in a position.
_Avoid_: turn, active color, player to move
_Banned in code_: turn

**Move**:
One action by one color: a piece goes from one square to another, including castling, an en passant capture and a promotion.
_Avoid_: step, action

**Pseudo-legal move**:
A move that follows the way its piece moves but may leave the mover's own king in check.
_Avoid_: candidate move, possible move

**Legal move**:
A pseudo-legal move that does not leave the mover's own king in check.
_Avoid_: valid move, allowed move
_Banned in code_: valid move

**Opposite check**:
Said of a position in which the king of the color that is not the side to move is attacked. No legal move leads to one, so a FEN that describes one is rejected.
_Avoid_: other king in check, illegal check

**Excess material**:
Said of a position in which one color has more pieces beyond the starting set than it has missing pawns. Every queen above one and every rook, knight or bishop above two counts, whatever the color of a bishop's square, against the pawns the color lacks out of eight. Only a promotion adds such a piece, and it spends a pawn, so no legal move leads to one and a FEN that describes one is rejected, as Stockfish rejects it.
_Avoid_: too many pieces, too much material

**Terminal position**:
A position with no legal move: its side to move is checkmated or stalemated. Repetition, the fifty-move rule and insufficient material can draw a position that still has a legal move.
_Avoid_: final position, game over, end of the game

**Reply**:
A move that answers the move before it, played by the other color. What fisher sends over UCI is a response, never a reply.
_Avoid_: answer, counter-move, response (for a move)

**Fullmove**:
A move by White followed by a move by Black. The fullmove number starts at 1 and goes up after Black moves.
_Avoid_: turn, round

**Halfmove clock**:
The number of plies since the last capture or pawn move, used for the fifty-move rule and to limit how far back repetition can look. The name is the one FEN gives it.
_Avoid_: fifty-move counter, draw counter

**Repetition**:
The same position occurring again, with the same pieces on their squares, side to move, castling rights and legal en passant captures. The third occurrence is a draw.
_Avoid_: threefold on its own

**Fifty-move rule**:
A draw after 100 plies without a pawn move or a capture. A checkmate on the hundredth ply stands.
_Avoid_: move-count draw

**Insufficient material**:
Neither color has the material to checkmate. Fisher counts only the piece kinds and the square colors of bishops, as in king against king or king and bishop against king.
_Avoid_: material draw, dead position on its own

**Earlier positions**:
The positions played through since the start of the game or the supplied FEN, oldest first and excluding the root. The search counts them together with the positions reached along the variation, including the root, when checking for repetition.
_Avoid_: history, game history

### Search

**Bench signature**:
The total of the node counts from the last finished depth of an iterative deepening to a fixed depth on each position in `verification/expectations/perft/perft.epd`. Bench uses `deepening`'s own search, so each count includes the earlier depths as a `go` reports them. The total is compared between revisions to show whether a change altered which nodes the search reaches.
_Avoid_: benchmark, bench number

**Ply**:
One move by one color, used as the unit of distance in the game tree. Depth is counted in plies.
_Avoid_: half-move (except in the name halfmove clock), level

**Root**:
The position a search starts from, at ply 0.
_Avoid_: starting position (which names the position a game of chess starts from), search position

**Root move**:
A legal move of the root. The search chooses one, and every variation it reports starts with one.
_Avoid_: first move, candidate move, top-level move

**Eligible root move**:
A root move the GUI allows the search to choose, by listing it after `searchmoves` in `go`. When `go` lists no move, or none of the listed moves is a legal move of the root, every root move is eligible.
_Avoid_: search move, allowed move, restricted move

**Best move**:
The root move a search chooses, which fisher sends as `bestmove`. A held move is a best move not yet sent.
_Avoid_: chosen move, selected move, top move

**Horizon**:
The ply at which a search stops trying every legal move. A position there with no legal move is scored as a checkmate or a stalemate, and any other position by quiescence search. A draw by rule still applies there and past it.
_Avoid_: frontier, search edge, leaf depth

**Quiescence search**:
The search fisher makes at and past the horizon, before it trusts a score. When the side to move is not in check, it may stand pat or try captures whose static exchange value is zero or higher and promotions to a queen that take nothing. When the side to move is in check, it tries every legal move. A position with no legal move is scored as a checkmate if the side to move is in check, and as a stalemate otherwise.
_Avoid_: qsearch, quiescent search, capture search, tactical search

**Standing pat**:
In quiescence search, the side to move keeping the evaluation of the position as it stands, instead of making a move. Only a side to move that is not in check and has a legal move may stand pat, and the position then scores at least that much.
_Avoid_: stand-pat score, passing

**Null move**:
A hypothetical change of the side to move that lets the search examine the other color's replies. Standing pat keeps the evaluation of the position in hand. A null move is unavailable in play and never appears in a variation.

**Exact search**:
Exact search starts from the eligible root moves and uses the requested depth unless it can settle a score or bound sooner.

**Selective search**:
Search that may skip moves inside the depth or search a reply with less remaining depth before it has proved that doing so cannot change the result.

**Late move reduction**:
Searching the reply to an eligible late quiet move with one ply less remaining depth. The search tries the same reply again at full depth if the shorter search reaches the score needed to stop trying other moves, returns a mate or tablebase score, or gets its result from a tablebase. The shorter search can miss a good move, even one that forces mate.

**Futility pruning**:
In selective search, leaving a quiet move unplayed at a position with one ply of remaining depth that is searched with bounds one point apart, because the evaluation of the position the move would reach, from the view of the side making the move, is below the score needed to stop trying other moves. The move counts toward the position's result with that evaluation and is not a node. A move that gives check, a promotion and the first move tried are always played. If the unplayed move would have repeated a position or stalemated the other color, that draw is missed, and no later depth is certain to find it.
_Avoid_: futility margin (fisher adds none), frontier pruning, razoring

**Remaining depth**:
The number of plies left between a position and the horizon. At the root it is the depth in hand. It normally falls by one with each legal ply. A late move reduction takes one additional ply from the remaining depth without adding a played ply.
_Avoid_: depth left, draft, depth (on its own, for a position below the root)

**Score**:
What a search says a position is worth to that position's side to move: a number of centipawns, or a mate distance. The score fisher reports is the root's.
_Avoid_: rating, assessment

**Mate distance**:
The number of plies from the root to a checkmate the search has found. UCI counts it in moves instead, and gives it a minus sign when the root's side to move is the one checkmated: `mate 2` is three plies and `mate -1` is two.
_Avoid_: mate in N (without saying plies or moves), mate depth

**Minimax**:
The score and principal variation found by playing every legal move to a fixed depth and keeping, at each position, the move best for its side to move. A cutoff does not change its score.
_Avoid_: negamax, brute force, full-width search

**Bound**:
A value that a position's score is known to be at least, or at most, when the score itself is not known. A bound is never reported or compared as a score. An SPRT bound is a different thing, an Elo difference, and its name is always written in full.
_Avoid_: estimate, approximate score

**Cutoff**:
Leaving the remaining moves of a position unplayed, because a reply already found proves the position cannot change the result at the root. It does not interrupt the search: the depth in hand still finishes, with the same score. A score or bound from the transposition table that ends the search of a position is not a cutoff: no reply was tried there.
_Avoid_: cut, refutation, witness

**Move order**:
The order in which the search tries the legal moves of a position, so that moves likely to cause a cutoff can be tried first.
_Avoid_: move ranking, move sort

**Ordering**:
One rule that changes the move order, such as trying captures first, trying killer moves or using history. Each ordering is judged on its own by comparing nodes and time on the same positions against the revision before it.
_Avoid_: move ordering (for the whole order, use move order), ordering (for the memory used by a rule, use move order memory)

**Capture**:
A move that takes an opposing piece, including en passant, which takes a pawn from a square other than the destination square. For move order, captures and promotions to a queen form one group, including promotions to a queen that take no piece.
_Avoid_: take (as a noun), attack

**Static exchange evaluation**:
What a capture wins or loses in material on its destination square, in centipawns, if the two colors then go on taking there, each with its least valuable piece that can legally take and each free to stop. It is worked out without a search. A promotion that takes no piece has none. It is not the evaluation, which values a whole position, and it is never a score.
_Avoid_: SEE, exchange score

**Quiet move**:
For move order, any move outside the group of captures and promotions to a queen. This includes a promotion to a knight, bishop or rook that takes no piece.
_Avoid_: safe move, non-capture (as a name for this group)

**Killer move**:
A move remembered because it caused a cutoff in a position at the same ply. After captures and promotions to a queen, the search tries a matching move among the quiet moves still untried in the position in hand.
_Avoid_: refutation, winning move

**History**:
A record of quiet moves that caused cutoffs within one `go`, across positions and plies. The search uses it to order the quiet moves left after the killer moves.
_Avoid_: history heuristic (for the record), history on its own for command histories, played moves or Git revisions

**Move order memory**:
The one value `search` exports to hold what the search remembers for move order. Its contents are private to `search`, and `deepening` creates it at each `go` and passes it to every depth. The transposition table is separate and survives from one `go` to the next.
_Avoid_: search state, history (which names only the record of quiet moves that caused cutoffs)

**Position hash**:
A 64-bit number computed by Zobrist hashing from the pieces on their squares, the side to move, the castling rights, and the en passant file when a legal en passant capture exists. It leaves out the halfmove clock and the fullmove number, so different positions can share it, and the search uses the full hash alone to decide whether a remembered score or bound belongs to the position in hand.
_Avoid_: Zobrist key, hash key, key, signature

**Transposition table**:
A table of fixed size in which the search looks up, by position hash, a move, a score or a bound it remembered earlier in this `go` or a previous one. It is kept from one `go` to the next and cleared at `ucinewgame`, so it lasts a game, not a session.
_Avoid_: hash table, cache, TT, hash (on its own, which names only the UCI option `Hash`)

**Perft**:
The number of leaf nodes in the tree of legal moves to a fixed depth from a position, used to check move generation against published counts.
_Avoid_: move count, node test

**Search**:
What fisher does between accepting a `go` and sending its `bestmove`: the work of choosing a move, and any wait for `stop` after it.
_Avoid_: thinking, calculation

**Node**:
A position the search reaches by playing a move. The root is not a node.
_Avoid_: visit, child

**Variation**:
A sequence of moves from a position, each one legal after the one before.
_Avoid_: line, continuation, sequence

**Principal variation**:
The moves the search expects both colors to play from the position it searched, starting with the move it chose.
_Avoid_: best line, main line, expected line

**Principal variation search**:
A search that first asks with bounds one point apart whether a later move can improve the result, then searches again if the bound leaves that open.
_Avoid_: PVS, null-window search, zero-window search, scout

**Iterative deepening**:
Searching a position to depth 1, then to depth 2, and so on, each time from the start, and keeping the result of the last finished depth.
_Avoid_: progressive deepening, incremental search

**Aspiration window**:
A pair of bounds around a previous score, widened if the search fails to establish a score between them.
_Avoid_: aspiration search, search window

**Finished depth**:
A depth at which every node was searched. Only a finished depth has a score and a principal variation.
_Avoid_: completed depth, complete depth, iteration

**Selective depth**:
The deepest ply a finished depth reached, past the horizon included. UCI calls it `seldepth`. The depth is the distance from the root to the horizon; the selective depth is how far the search went. It is greater than the depth when quiescence search plays a move past the horizon. It is below the depth when every variation from the root ends before the horizon, in a checkmate, a stalemate or a draw by rule.
_Avoid_: maximum depth, max depth, extended depth, quiescence depth

**Limit**:
What the GUI's `go` allows a search: a depth, a number of nodes, a time for the move, or the clocks.
_Avoid_: budget, allowance, ceiling

**Depth cap**:
The greatest depth fisher searches to, whatever the GUI asks. It is not a limit: a search under `go infinite` that reaches it waits for `stop`.
_Avoid_: maximum depth, cap on its own

**Interrupt**:
To end the work of a search before the depth in hand has finished. A `stop`, a limit, `quit` and the end of input all interrupt, and the unfinished depth is thrown away.
_Avoid_: cancel, abort, stop (which names only the UCI command)

### Evaluation

**Evaluation**:
What fisher says a position is worth to its side to move without searching it: the number of centipawns it gives the pieces on their squares, from the side to move's view. Quiescence search stands pat on it. A score is what a search returns for a position, and it can be the evaluation of a position the search reached.
_Avoid_: static evaluation, eval, static score, material (for the evaluation), score (for the evaluation)

**Piece-square table**:
A value in centipawns for each piece kind on each square, added to the piece kind's base value to give what a piece is worth standing there. PeSTO gives every piece kind one table for the opening and one for the endgame, and its base value can also differ between the two. The tables are written from White's side: a black piece takes the value of the square on the same file with the rank mirrored, so a black knight on f6 is worth what a white knight is worth on f3. An evaluation by piece-square tables makes two totals, one with the opening values and one with the endgame values, each what the side to move's pieces are worth less what the other color's pieces are worth, and mixes them by the game phase.
_Avoid_: PST, positional table, square table, bonus table

**Game phase**:
How much of the opening a position still has, counted from the pieces on the board as PeSTO counts it: 1 for each knight and each bishop, 2 for each rook and 4 for each queen, of both colors. Pawns and kings count nothing. The starting position counts 24, and a count above 24, which only promotions reach, is taken as 24. An evaluation by piece-square tables gives the opening total a weight of the game phase out of 24 and the endgame total the rest, so a game phase of 24 is valued by the opening tables alone and a position of kings and pawns by the endgame tables alone.
_Avoid_: tapered evaluation (for the mix), taper, phase (on its own, for the game phase), game stage, material left (for the game phase)

### The book

**Book**:
A table that lists, for each position it knows, the moves to play there without searching. It is keyed by position, not by the moves that led there, so it holds no opening lines.
_Avoid_: opening book, opening database, repertoire

**Book move**:
A move the book lists for a position, together with a weight that says how strongly the book prefers it.

**Out of book**:
Said of a position for which the book lists no book move.

### Tablebases

**Tablebase**:
The Syzygy tables fisher reads from the directories `SyzygyPath` names. One table covers every position of one set of pieces with no castling right, such as a king and rook against a king, for either color to move. Its WDL table gives each position's result with best play (win, cursed win, draw, blessed loss or loss) and its DTZ table gives the DTZ. A position is in the tablebase when the table for its pieces was found.
_Avoid_: endgame tablebase, EGTB, endgame database, oracle, tablebase (for one table)

**Probe limit**:
The most pieces a position may have for probing in the search or for root ranking: the smaller of SyzygyProbeLimit and the largest table loaded.

**Probe depth**:
The least remaining depth at which the search probes a position whose piece count equals the probe limit: SyzygyProbeDepth, or 0 when SyzygyProbeLimit exceeds the largest table loaded.

**Tablebase rank**:
A root move's standing by its table result, using DTZ or WDL when DTZ is unavailable. The search tries the moves of the best tablebase rank first, and MultiPV reports the ranks in order.

**Win**:
A result a WDL table gives: the side to move can force checkmate before the fifty-move rule lets the other color claim a draw, counted from a halfmove clock of 0. Like every table result, it is said from the side to move's point of view.
_Avoid_: won position or winning (for a score), mate (a win is not a mate distance)

**Cursed win**:
A result a WDL table gives: the side to move can force checkmate, but not before the fifty-move rule lets the other color claim a draw, counted from a halfmove clock of 0. Its DTZ is above 100. The search scores it as a draw a little better than 0 with Syzygy50MoveRule true, and as a win with Syzygy50MoveRule false.
_Avoid_: win (on its own), frustrated win, fifty-move win

**Draw**:
A game that neither color wins. As a result a WDL table gives, neither color can force checkmate. A draw by rule is something else: a third occurrence, the fifty-move rule or insufficient material ends the game whatever best play would give.
_Avoid_: dead draw, tie, drawn ending

**Blessed loss**:
A result a WDL table gives: the other color can force checkmate, but not before the fifty-move rule lets the side to move claim a draw, counted from a halfmove clock of 0. Its DTZ is below -100. The search scores it as a draw a little worse than 0 with Syzygy50MoveRule true, and as a loss with Syzygy50MoveRule false.
_Avoid_: loss (on its own), saved loss, lucky draw

**Loss**:
A result a WDL table gives: the other color can force checkmate before the fifty-move rule lets the side to move claim a draw, counted from a halfmove clock of 0. A checkmated side to move has a loss.
_Avoid_: lost position or losing (for a score)

**DTZ**:
Distance to zeroing, the value a DTZ table gives (the tables' DTZ50'' measure), signed for the side to move. It counts the plies to the next capture or pawn move, which sets the halfmove clock to 0, or to checkmate, when the color that wins plays to keep its result under the fifty-move rule and the other color resists. A checkmate ends the count as a capture or pawn move does: a side to move that can checkmate at once has 1, and a checkmated side to move has -1. A win has 1 to 100 and a loss -1 to -100. A cursed win has more than 100: the next capture or pawn move comes after that many plies, or after that many less 100 when the fifty-move rule decides the result only in a later phase, after that capture or pawn move. A blessed loss has the same below -100. A draw has 0. Rounding: some tables store the count in whole moves, so a DTZ of n or -n can mean n + 1 plies; they never round in a phase where one ply would change the result under the fifty-move rule. A DTZ table may store only one side to move; a probe for the other side then plays each move and probes the positions after it.
_Avoid_: DTM or distance to mate (which Syzygy tables do not hold), depth to zero, distance to conversion

### The protocol

**UCI**:
The Universal Chess Interface, the text protocol a GUI uses to drive an engine. "The protocol" always means UCI.
_Avoid_: chess interface, chess engine protocol

**GUI**:
The program at the other end of UCI, which starts the engine and tells it what to search, whether or not it has a window. A match runner is a GUI. The name is the one the UCI specification gives it.
_Avoid_: host, client, front end, chess app

**Session**:
One run of fisher, from the start of the process to `quit` or the end of standard input. A position carries over from one search to the next within it.
_Avoid_: connection, game

**UCI move**:
A move as UCI writes it: the square a piece leaves, the square it reaches, and a piece kind when a pawn promotes, such as e7e8q. It does not say whether it castles or captures; only a position can turn it into a move.
_Avoid_: long algebraic notation, coordinate move, move string

**Pondering**:
Searching, in the other color's time, the position that follows the ponder move. It starts with `go ponder` and ends with `ponderhit` or `stop`.
_Avoid_: permanent brain, thinking ahead

**Ponder move**:
The reply fisher expects to its best move: the second move of the principal variation of the last finished depth, sent as `ponder` after the move in `bestmove`.
_Avoid_: expected reply, predicted move, guess

**Held move**:
The best move or `0000` withheld after `go infinite` until `stop`, or after `go ponder` until `ponderhit` or `stop`.

### The clock

**Clock**:
The time a color has left for the rest of its moves, as the GUI sends it with `go`.
_Avoid_: timer, time left, clock (for the source fisher reads the time from)

**Increment**:
The time the GUI adds to a color's clock after each move that color makes.
_Avoid_: bonus, delay

**Moves to go**:
The number of moves a color must still make before the GUI refills its clock, counting the move it is about to make. When the GUI sends none, the clock is never refilled.
_Avoid_: moves left, moves remaining

**Time control**:
The rule a game's clocks follow: the starting clock, the increment and the number of moves between refills, if any.
_Avoid_: time format, time control (for the moment a clock is refilled)

**Time for the move**:
How long a search may take from its `go` to its `bestmove`. The GUI gives it with `go movetime`, or fisher works it out from the clock, the increment and the moves to go.
_Avoid_: budget, allocation, think time

**Depth growth factor**:
How many times longer the next depth is expected to take than the last finished depth. The search uses it to decide whether there is enough time on the clock to start another depth.
_Avoid_: forecast factor, clock forecast factor, budget (for the time on the clock)

**Margin**:
The part of a time for the move that fisher does not use, kept back so that `bestmove` reaches the GUI in time.
_Avoid_: overhead (except in the option name Move Overhead), buffer

**Loss on time**:
A game the GUI gives against a color whose clock ran out before its move arrived.
_Avoid_: time forfeit, flag, timeout (which names only the hang timeout)

### Strength

**Series**:
The recorded games between two revisions of fisher under numbered conditions. They are played under a node limit and judge no claim of strength.
_Avoid_: strength test, SPRT (for the record)

**SPRT**:
A test of one claim about a change, played against the revision the change is based on: that it plays stronger, or that it does not play weaker. It plays opening pairs under a time control and gives a verdict, pass or fail, when the results first accept one of the two hypotheses its SPRT bounds fix. A test that plays its most pairs without a verdict is inconclusive, and the claim is not accepted.
_Avoid_: series (for the test)

**SPRT bounds**:
The two Elo differences an SPRT chooses between. They are not the two values of the log-likelihood ratio at which the test ends, which are its thresholds. Always write the name in full.
_Avoid_: decision bounds, bounds on its own for the Elo differences

### Quality checks

**Hang timeout**:
The longest a test waits for fisher before it fails as hung. Never an expected duration.
_Avoid_: hang bound, test deadline

**Mutant**:
One source change generated by the mutation tool to see whether the tests detect it.

**Surviving mutant**:
A mutant that builds and passes the tests. An unexplained survivor is a gap in the evidence.

**Equivalent mutant**:
A surviving mutant with a reviewed proof that the source change preserves all observable behavior.

**Unviable mutant**:
A mutant that fails to build, so the test suite cannot judge it.

**Region coverage**:
The share of LLVM-instrumented source regions executed by the tests. A region can be smaller or larger than a line.

**Coverage floor**:
The minimum region coverage a crate must retain, set from a measured baseline and rounded down to a half percentage point.
