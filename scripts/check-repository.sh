# Sourced by scripts/check after it clears the inherited Git environment.

repository_file_checksum() {
    if [ -f "$1" ]; then
        cksum <"$1"
    else
        printf '%s\n' missing
    fi
}

repository_git() {
    git -C "$repository_root" --git-dir="$repository_git_dir" "$@"
}

repository_snapshot() {
    repository_root=$PWD
    repository_git_dir=$(git -C "$repository_root" rev-parse --absolute-git-dir)
    repository_common_dir=$(repository_git rev-parse --path-format=absolute --git-common-dir)
    config_before=$(repository_file_checksum "$repository_common_dir/config")
    shallow_before=$(repository_git rev-parse --is-shallow-repository)
    boundary_before=$(repository_file_checksum "$repository_common_dir/shallow")
    branch_before=$(repository_git symbolic-ref -q HEAD) || [ "$?" -eq 1 ]
    worktrees_before=$(repository_git worktree list --porcelain)
    refs_before=$(repository_git for-each-ref --format='%(refname) %(objectname) %(symref)')
}

repository_verify() {
    changed=0
    if [ "$(repository_file_checksum "$repository_common_dir/config")" != "$config_before" ]; then
        printf '%s\n' 'Repository shared config changed during scripts/check.' \
            'Inspect the shared config. If core.bare was set to true, run git config --local core.bare false from the main checkout.' >&2
        changed=1
    fi
    if ! shallow_after=$(repository_git rev-parse --is-shallow-repository); then
        printf '%s\n' 'Could not read the repository shallow state after scripts/check.' >&2
        changed=1
    elif [ "$shallow_after" != "$shallow_before" ] ||
        [ "$(repository_file_checksum "$repository_common_dir/shallow")" != "$boundary_before" ]; then
        printf '%s\n' 'Repository shallow state or boundary changed during scripts/check.' >&2
        if [ "$shallow_before" = false ] && [ "$shallow_after" = true ]; then
            printf '%s\n' 'To restore full history, run git fetch --unshallow origin from the main checkout.' >&2
        fi
        changed=1
    fi

    if ! worktrees_after=$(repository_git worktree list --porcelain) ||
        ! refs_after=$(repository_git for-each-ref --format='%(refname) %(objectname) %(symref)'); then
        printf '%s\n' 'Could not read repository refs after scripts/check.' >&2
        return 1
    fi
    # A snapshot has no writer identity. Allow routine fetches and branches
    # checked out in another worktree at either observation. The T3 harness
    # also writes checkpoint refs independently of the checks it launches.
    if ! refs_changed=$(
        {
            printf '%s\n%s\n' "$worktrees_before" "$worktrees_after"
            printf '%s\n' '---before---' "$refs_before" '---after---' "$refs_after"
        } | REPOSITORY_ROOT="$repository_root" REPOSITORY_BRANCH="$branch_before" awk '
            BEGIN { allowed[ENVIRON["REPOSITORY_BRANCH"]] = 1 }
            /^---before---$/ { phase = 1; next }
            /^---after---$/ { phase = 2; next }
            !phase && /^worktree / { other = substr($0, 10) != ENVIRON["REPOSITORY_ROOT"] }
            !phase && other && $1 == "branch" { allowed[$2] = 1 }
            !phase || !NF || ($1 in allowed) || /^refs\/remotes\// { next }
            $1 ~ /^refs\/t3\/orchestration-v2\/checkpoints\/[^\/]+\/ordinal\/[0-9]+$/ { next }
            phase == 1 { before[$1] = $0; next }
            { if (!($1 in before) || before[$1] != $0) print $1; delete before[$1] }
            END { for (ref in before) print ref }
        '
    ); then
        printf '%s\n' 'Could not compare repository refs after scripts/check.' >&2
        return 1
    fi
    if [ -n "$refs_changed" ]; then
        printf '%s\n' 'Repository refs changed during scripts/check:' >&2
        printf '%s\n' "$refs_changed" | LC_ALL=C sort >&2
        changed=1
    fi
    return "$changed"
}

repository_finish() {
    check_status=$1
    if ! repository_verify && [ "$check_status" -eq 0 ]; then
        check_status=1
    fi
    exit "$check_status"
}
