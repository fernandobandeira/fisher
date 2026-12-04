#!/bin/sh
# Stand-in for the three Hash size tests. Install as the fisher executable in
# a disposable Cargo target directory after compiling the transcript tests.
# By default it holds stdout open without replying to the search. Set
# FISHER_FIXTURE_SEARCH=invalid to send an unexpected line instead.
while IFS= read -r command; do
    case "$command" in
        isready) printf '%s\n' readyok ;;
        'go depth 10')
            printf '%s\n' 'stand-in received go depth 10' >&2
            if [ "${FISHER_FIXTURE_SEARCH:-}" = invalid ]; then
                printf '%s\n' 'unexpected reply'
            fi
            ;;
        quit) exit 0 ;;
    esac
done
