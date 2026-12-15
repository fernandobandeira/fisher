---- MODULE PonderingWitnesses ----
EXTENDS Pondering, Sequences, TLC

Begin(mode, work) == <<Go(mode, work), "none">>
On(event, reply) == <<<<event>>, reply>>
Silent(event) == On(event, "none")
Ready == On("isready", "readyok")
Held == Silent("report")
Depth == On("finished depth", "info depth")
Quit == Silent("quit")

HeldUntil(work, best, release) ==
    <<Begin("ponder", work), Held, Ready, On(release, best), Ready, Quit>>

\* W1. Depth 0 and nodes 0 produce a fallback. With zero time and nodes 1
\* the report comes from the node limit.
BeforeRelease ==
    {HeldUntil(work, "bestmove fallback", release) :
        work \in Fallback, release \in {"ponderhit", "stop"}}
    \union {HeldUntil(work, "bestmove", "ponderhit") :
        work \in TimeShapesWithNodes \union {"positive"}}
    \union {HeldUntil("terminal", "bestmove 0000", "ponderhit")}

HitWhileWorking ==
    \* W2. The worker can finish another depth after the hit.
    <<Begin("ponder", "depth 2"), Depth, Silent("ponderhit"), Ready,
      Depth, On("report", "bestmove"), Ready, Quit>>

InfiniteAfterHit(mode) ==
    \* W4. Holding survives the hit, with and without the ponder token.
    <<Begin(mode, "positive"), Held, Ready, Silent("ponderhit"), Ready,
      On("stop", "bestmove"), Ready, Quit>>

\* W5. Before the report, stop defers commands while waiting for the worker.
\* After the report, the HeldUntil schedules exercise the other order.
StopWhileWorking ==
    <<Begin("ponder", "positive"), Ready, Silent("stop"), On("report", "bestmove"),
      Silent("position"), Begin("normal", "positive"), On("report", "bestmove"),
      Ready, Quit>>

\* W6. Exit writes the owed bestmove in either order.
ExitWithMove(command) ==
    <<Begin("ponder", "positive"), Held, Ready, On(command, "bestmove")>>
ExitWhileWorking(command) ==
    <<Begin("ponder", "positive"), Ready, Silent(command), On("report", "bestmove")>>

InfiniteExitWithMove(mode, command) ==
    <<Begin(mode, "positive"), Held, Ready, Silent("ponderhit"), Ready,
      On(command, "bestmove")>>

BusyCommands ==
    \* W7. Replies reject the attempted changes, preserving the held search.
    <<Begin("ponder", "positive"), Held, On("position", "position rejected"),
      <<Go("normal", "positive"), "go rejected">>,
      <<Go("ponder", "positive"), "go rejected">>,
      Ready, On("ponderhit", "bestmove"), Quit>>

IdleHit ==
    \* W8. A hit after a completed search must not send another bestmove.
    <<Begin("normal", "positive"), On("report", "bestmove"), Ready,
      Silent("ponderhit"), Ready, Quit>>

Witnesses ==
    BeforeRelease \union {HitWhileWorking, StopWhileWorking, BusyCommands, IdleHit}
    \union {InfiniteAfterHit(mode) : mode \in InfiniteModes}
    \union {ExitWithMove(command) : command \in ExitCommands}
    \union {ExitWhileWorking(command) : command \in ExitCommands}
    \union {InfiniteExitWithMove(mode, command) :
        mode \in InfiniteModes, command \in ExitCommands}

RECURSIVE Replays(_, _)
Replays(s, trace) ==
    IF trace = <<>> THEN s.phase = "closed"
    ELSE
        LET event == Head(trace)[1]
            reply == Head(trace)[2]
        IN IF event \in Events /\ CanHandle(s, event)
           THEN LET after == Handle(s, event)
                IN after.reply = reply /\ Replays(after, Tail(trace))
           ELSE FALSE

\* Time cannot end the work during pondering. In the bare witness, a
\* report before the hit would also lack a depth or node limit.
TimeDoesNotEndPondering ==
    \A work \in BareTimeShapes \union TimeShapesWithNodes :
        LET started == Handle(Initial, Go("ponder", work))
            hit == Handle(started, <<"ponderhit">>)
        IN /\ ~CanHandle(started, <<"time limit">>)
           /\ CanHandle(started, <<"report">>) = (work \in TimeShapesWithNodes)
           /\ CanHandle(hit, <<"time limit">>) = (work \in Timed)

\* W1-time-b uses a completed depth before hit and a timed worker report
\* after hit. The other color's zero clock permits work to continue.
BareTimeWitness(work) ==
    <<Begin("ponder", work), Depth, Ready, Silent("ponderhit")>>
    \o IF work \in Timed
        THEN <<On("time limit", "bestmove"), Ready, Quit>>
        ELSE <<Ready, Depth, Silent("stop"), On("report", "bestmove"), Ready, Quit>>

\* Export the inputs only. The real session is judged by its staged checker.
WitnessInit ==
    /\ Init
    /\ Assert(TimeDoesNotEndPondering, "a zero clock or movetime ended pondering")
    /\ \A work \in BareTimeShapes :
          Assert(Replays(Initial, BareTimeWitness(work)), ToString(<<"W1-time-b", work>>))
    /\ \A trace \in Witnesses :
          /\ Assert(Replays(Initial, trace), ToString(trace))
          /\ PrintT(<<"pondering replay", [i \in 1..Len(trace) |-> trace[i][1]]>>)

WitnessNext == UNCHANGED session

====
