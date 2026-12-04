#!/bin/sh
# Stand-in for the fresh Hash search tests. Run with sh and a mode:
# silent, invalid, or silent-at-64.
size=16
while IFS= read -r command; do
    case "$command" in
        isready) printf '%s\n' readyok ;;
        'setoption name Hash value '*) size=${command##* } ;;
        'go depth 10')
            case "$1:$size" in
                silent:*|silent-at-64:64) ;;
                invalid:*) printf '%s\n' 'unexpected reply' ;;
                *) printf '%s\n' 'bestmove e1d1' ;;
            esac
            ;;
        quit) exit 0 ;;
    esac
done
