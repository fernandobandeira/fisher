---- MODULE Pondering ----
EXTENDS Naturals

VARIABLE session

\* Two accepted go commands cover a stopped search and its successor.
MaxSearches == 2

Modes == {"normal", "ponder", "infinite", "ponder infinite"}
BareTimeShapes == {"movetime 0", "own clock 0", "other clock 0"}
TimeShapesWithNodes ==
    {"movetime 0 with nodes", "own clock 0 with nodes", "other clock 0 with nodes"}
Work ==
    {"none", "depth 0", "nodes 0", "depth 2", "positive", "terminal"}
        \union BareTimeShapes \union TimeShapesWithNodes
Fallback == {"depth 0", "nodes 0"}
Timed == {"movetime 0", "own clock 0", "movetime 0 with nodes", "own clock 0 with nodes"}
PonderingModes == {"ponder", "ponder infinite"}
InfiniteModes == {"infinite", "ponder infinite"}
ExitCommands == {"quit", "eof"}
ReleaseCommands == {"stop"} \union ExitCommands
WorkerEvents == {"report", "time limit", "finished depth"}

Go(mode, work) == <<"go", mode, work>>
Events ==
    {Go(mode, work) : mode \in Modes, work \in Work}
    \union {<<event>> : event \in WorkerEvents \union ReleaseCommands
        \union {"ponderhit", "isready", "position", "closed"}}

Initial ==
    [phase |-> "idle", mode |-> "normal", work |-> "none",
     pondering |-> FALSE, hit |-> FALSE, release |-> "none",
     accepted |-> 0, sent |-> 0, reply |-> "none"]

Init == session = Initial

WaitingForReport(s) == s.phase = "searching" /\ s.release \in ReleaseCommands

CanHandle(s, e) ==
    CASE s.phase = "closed" -> e = <<"closed">>
      [] e = <<"closed">> -> FALSE
      \* In a bare time witness there is no depth or node limit beside the time.
      [] e = <<"report">> ->
            s.phase = "searching" /\
                (s.work \notin BareTimeShapes \/ ~s.pondering \/ WaitingForReport(s))
      [] e = <<"time limit">> ->
            s.phase = "searching" /\ s.work \in Timed /\ ~s.pondering
      [] e = <<"finished depth">> ->
            s.phase = "searching" /\ s.work \notin (Fallback \union {"terminal"})
      \* While releasing, the session takes worker reports and defers commands.
      [] WaitingForReport(s) -> FALSE
      [] e[1] = "go" /\ s.phase = "idle" -> s.accepted < MaxSearches
      [] OTHER -> TRUE

Start(s, mode, work) ==
    [s EXCEPT !.phase = "searching", !.mode = mode, !.work = work,
              !.pondering = (mode \in PonderingModes),
              !.hit = FALSE, !.release = "none", !.accepted = @ + 1]

BestMove(s) ==
    CASE s.work = "terminal" -> "bestmove 0000"
      [] s.work \in Fallback -> "bestmove fallback"
      [] OTHER -> "bestmove"

SendBestMove(s) ==
    [s EXCEPT !.phase = IF s.release \in ExitCommands THEN "closed" ELSE "idle",
              !.sent = @ + 1, !.reply = BestMove(s)]

ReportMove(s) ==
    IF s.release = "none" /\ (s.pondering \/ s.mode \in InfiniteModes)
    THEN [s EXCEPT !.phase = "held"]
    ELSE SendBestMove(s)

PonderHit(s) ==
    IF s.phase = "idle" \/ ~s.pondering THEN s
    ELSE
        LET resumed == [s EXCEPT !.pondering = FALSE, !.hit = TRUE]
        IN IF s.phase = "held" /\ s.mode \notin InfiniteModes
           THEN SendBestMove(resumed)
           ELSE resumed

Release(s, command) ==
    CASE s.phase = "idle" ->
            IF command \in ExitCommands THEN [s EXCEPT !.phase = "closed"] ELSE s
      [] s.phase = "held" -> SendBestMove([s EXCEPT !.release = command])
      [] OTHER -> [s EXCEPT !.release = command]

Handle(s, e) ==
    LET current == [s EXCEPT !.reply = "none"]
    IN CASE e[1] = "go" ->
                IF s.phase = "idle" THEN Start(current, e[2], e[3])
                ELSE [current EXCEPT !.reply = "go rejected"]
          [] e[1] = "position" ->
                IF s.phase = "idle" THEN current
                ELSE [current EXCEPT !.reply = "position rejected"]
          [] e[1] = "isready" -> [current EXCEPT !.reply = "readyok"]
          [] e[1] = "finished depth" -> [current EXCEPT !.reply = "info depth"]
          [] e[1] \in {"report", "time limit"} -> ReportMove(current)
          [] e[1] = "ponderhit" -> PonderHit(current)
          [] e[1] \in ReleaseCommands -> Release(current, e[1])
          [] e[1] = "closed" -> current

Step(e) == CanHandle(session, e) /\ session' = Handle(session, e)
Next == \E e \in Events : Step(e)

ReportAfterRelease == WaitingForReport(session) /\ Step(<<"report">>)

\* The interrupted worker is assumed eventually to report its move.
Spec == Init /\ [][Next]_session /\ WF_session(ReportAfterRelease)

Replied(s) == s.reply \in {"bestmove", "bestmove fallback", "bestmove 0000"}

\* The authority to release comes from the handled input, including on a second go.
CommandRecord ==
    \A e \in Events : CanHandle(session, e) =>
        LET after == Handle(session, e)
            active == session.phase \in {"searching", "held"}
            recordsHit == active /\ e[1] = "ponderhit" /\
                              session.mode \in {"ponder", "ponder infinite"}
            recordsRelease == active /\ e[1] \in {"stop", "quit", "eof"}
        IN IF e[1] = "go" /\ session.phase = "idle"
           THEN /\ after.phase = "searching"
                /\ after.accepted = session.accepted + 1
                /\ after.mode = e[2] /\ after.work = e[3]
                /\ after.pondering = (e[2] \in {"ponder", "ponder infinite"})
                /\ ~after.hit /\ after.release = "none"
           ELSE /\ after.accepted = session.accepted
                /\ after.mode = session.mode /\ after.work = session.work
                /\ after.hit = (session.hit \/ recordsHit)
                /\ after.release = (IF recordsRelease THEN e[1] ELSE session.release)

\* Rule 2 checks authority from the original go and handled commands.
\* In particular, the worker's mutable pondering flag cannot authorize a reply.
NoEarlyPonderBestMove ==
    (Replied(session) /\ session.mode \in PonderingModes)
    => (session.hit \/ session.release \in ReleaseCommands)

NoEarlyInfiniteBestMove ==
    (Replied(session) /\ session.mode \in InfiniteModes)
    => session.release \in ReleaseCommands

HoldFollowsCommands ==
    session.phase \in {"searching", "held"}
    => (session.pondering = (session.mode \in PonderingModes /\ ~session.hit))

HoldContinues(s) ==
    s.release = "none" /\
        (s.mode \in InfiniteModes \/ (s.mode \in PonderingModes /\ ~s.hit))

HeldRequiresHold == session.phase = "held" => HoldContinues(session)

\* Rule 1 allows one outstanding go while searching or holding its result.
OneBestMovePerGo ==
    session.accepted = session.sent +
        (IF session.phase \in {"searching", "held"} THEN 1 ELSE 0)

SentMatchesReply ==
    \A e \in Events :
        CanHandle(session, e) =>
            LET after == Handle(session, e)
            IN IF Replied(after)
               THEN /\ session.phase \in {"searching", "held"}
                    /\ after.sent = session.sent + 1
               ELSE after.sent = session.sent

ReleasedAt(s, command) ==
    /\ Replied(s)
    /\ s.phase = (IF command \in ExitCommands THEN "closed" ELSE "idle")

WorkerReportOrder ==
    \A event \in {"report", "time limit"} :
        CanHandle(session, <<event>>) =>
            LET after == Handle(session, <<event>>)
            IN IF HoldContinues(session)
               THEN after.phase = "held" /\ after.reply = "none"
               ELSE ReleasedAt(after, session.release) /\ after.reply = BestMove(session)

WorkingSearchEndsOnReport ==
    session.phase = "searching" =>
        \A e \in Events :
            e \notin {<<"report">>, <<"time limit">>}
            => ~ENABLED (Step(e) /\ session'.phase # "searching")

WorkingSearchExitHasReport ==
    [][(session.phase = "searching" /\ session'.phase # "searching")
       => \E event \in {"report", "time limit"} : Step(<<event>>) ]_session

\* Rules 1 and 8. List the supported inputs independently of Events.
IdleGoStartsSearch ==
    \* Idle includes a search already released by stop, whose record stays.
    (session.phase = "idle" /\ session.accepted < 2) =>
        \A mode \in {"normal", "ponder", "infinite", "ponder infinite"},
           work \in {"none", "depth 0", "nodes 0", "depth 2", "positive", "terminal",
                     "movetime 0", "own clock 0", "other clock 0",
                     "movetime 0 with nodes", "own clock 0 with nodes",
                     "other clock 0 with nodes"} :
            LET go == <<"go", mode, work>>
            IN /\ go \in Events
               /\ ENABLED (Step(go)
                           /\ Next
                           /\ session'.phase = "searching"
                           /\ session'.accepted = session.accepted + 1
                           /\ session'.mode = mode
                           /\ session'.work = work)

ReleaseCommandOrder ==
    \A command \in ReleaseCommands :
        (session.phase # "closed" /\ ~WaitingForReport(session)) =>
            /\ CanHandle(session, <<command>>)
            /\ LET after == Handle(session, <<command>>)
               IN CASE session.phase = "held" ->
                           ReleasedAt(after, command) /\ after.reply = BestMove(session)
                     [] session.phase = "searching" ->
                           WaitingForReport(after) /\ after.release = command /\
                               after.reply = "none"
                     [] command \in ExitCommands ->
                           after.phase = "closed" /\ after.reply = "none"
                     [] OTHER -> TRUE

\* Rules 11 and 12 distinguish continuing work from releasing a held move.
PonderHitOrder ==
    LET hit == <<"ponderhit">>
        before == [session EXCEPT !.reply = "none"]
        after == Handle(session, hit)
    IN (session.phase # "closed" /\ ~WaitingForReport(session)) =>
        /\ CanHandle(session, hit)
        /\ IF session.phase = "idle" \/ ~session.pondering THEN after = before
           ELSE
               LET resumed == [before EXCEPT !.pondering = FALSE, !.hit = TRUE]
               IN IF session.phase = "held" /\ session.mode = "ponder"
                  THEN after = [resumed EXCEPT !.phase = "idle", !.sent = @ + 1,
                                               !.reply = BestMove(session)]
                  ELSE after = resumed

RejectBusyCommands ==
    \A e \in Events :
        (e[1] \in {"go", "position"} /\ session.phase \in {"searching", "held"}
         /\ ~WaitingForReport(session))
        => /\ CanHandle(session, e)
           /\ Handle(session, e) =
                [session EXCEPT !.reply =
                    IF e[1] = "go" THEN "go rejected" ELSE "position rejected"]

ReleaseBarrier ==
    /\ (WaitingForReport(session)
        => \A e \in Events : CanHandle(session, e) => e[1] \in WorkerEvents)
    /\ (session.phase = "closed"
        => \A e \in Events : CanHandle(session, e) =>
            LET after == Handle(session, e)
            IN e = <<"closed">> /\ after.phase = "closed" /\ after.reply = "none")

\* A report after an interruption owes a reply and the destination of that command.
ReleaseCompletes ==
    \A command \in ReleaseCommands :
        (WaitingForReport(session) /\ session.release = command)
            ~> ReleasedAt(session, command)

====
