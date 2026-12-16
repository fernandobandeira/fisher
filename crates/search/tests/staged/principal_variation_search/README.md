# First replies for fisher-qda.3

D197 changes eight first-reply requirements for the D196 move order inside
the depth. The [expectation README](../../../../../verification/expectations/principal-variation-search/README.md#first-repliestsv)
records the independent derivation and the approved sites.
`first_replies.rs` and `activate.patch` record the staged activation. The
fisher-qda.3 trial uses the copied module in the active test directory.

The patch registers the module and changes the shared reader and
comparisons in `plays.rs`. Both observation tests already call those
comparisons. The reader matches each overlay entry by node and move, checks
that the retained name agrees, and requires one staged cutoff at that site.
The two comparisons require a quiet move or a named move as specified.
Their reply counts, scored replies, and handling of table answers still
come from `plays.tsv`. The rule check uses shakmaty's legal captures to
check the order independently of the candidate. It checks 97 searches
and 45 first-reply requirements, 41 by name and four by class.

## Activation

To reproduce the current activation before production changes, start in a
disposable Git worktree at retained `main` revision `8afc2b59`. The original
pre-production verifier was `553f851d`. Verify all digests under **Digests**
in the expectation README. From the repository root, reproduce the retained
and successor values with python-chess 1.11.2.

```sh
evidence=verification/expectations/principal-variation-search
python3 -I -B "$evidence/derive.py" --check
python3 -I -B "$evidence/first_replies.py" --check
```

Prepend exactly one `#![cfg(test)]` line to the staged `first_replies.rs`.
The coverage layout check requires it under `src/tests/`. If the reviewed
verifier revision is available, you can copy its corrected staged source
byte for byte instead.

```sh
staged=crates/search/tests/staged/principal_variation_search
{
    printf '%s\n' '#![cfg(test)]'
    git show "8afc2b59:$staged/first_replies.rs"
} > "$staged/first_replies.rs"
shasum -a 256 "$staged/activate.patch" "$staged/first_replies.rs"
```

Compare both staged files against the first two current digests below.
Verify that stripping the first line recovers the exact bytes at `8afc2b59`.
Apply the patch and copy the staged file byte for byte with the line included.
Run these commands from the repository root before changing the search.

```sh
staged=crates/search/tests/staged/principal_variation_search
active=crates/search/src/tests/principal_variation_search
test "$(head -n 1 "$staged/first_replies.rs")" = '#![cfg(test)]'
test "$(tail -n +2 "$staged/first_replies.rs" | git hash-object --stdin)" = \
  "$(git rev-parse "8afc2b59:$staged/first_replies.rs")"
git apply --check "$staged/activate.patch"
git apply "$staged/activate.patch"
cp "$staged/first_replies.rs" "$active/first_replies.rs"
cmp "$staged/first_replies.rs" "$active/first_replies.rs"
git apply --reverse --check "$staged/activate.patch"
shasum -a 256 "$staged/activate.patch" "$staged/first_replies.rs" \
  "$active.rs" "$active/plays.rs" "$active/first_replies.rs"
```

Compare the activated bytes with the three current destination digests. If
either patch destination has drifted, raise it with the coordinator before
altering the staged check.

### Current activation

| Path | SHA-256 |
|---|---|
| Staged `activate.patch` | `d82ecd45ac9dc618b12e819265e1e799f0f9e1e8271d92b86b626947b404cb81` |
| Staged `first_replies.rs` | `3912b81573a37fd60614c7756e2ce1267e1483857d3fbe397f318333b5d516eb` |
| Active `principal_variation_search.rs` | `2d1cd0f5e4ff086fb93793132f305cb900f29474e417ff24ab0a501a64c46e91` |
| Active `principal_variation_search/plays.rs` | `3cdc75c23620e504d73ab1659e029b1af00009c20e8b4ccbc0c853ddcd0e95f5` |
| Active `principal_variation_search/first_replies.rs` | `3912b81573a37fd60614c7756e2ce1267e1483857d3fbe397f318333b5d516eb` |

### Activation after relocation at `8afc2b59`

These digests describe activation before the coverage layout correction.
Reproduce them by running the patch and copy commands in an export of
`8afc2b59`.

| Path | SHA-256 |
|---|---|
| Staged `activate.patch` | `d82ecd45ac9dc618b12e819265e1e799f0f9e1e8271d92b86b626947b404cb81` |
| Staged `first_replies.rs` | `2d6a4644be5cbbef0be8eb0dfdbe97e418615f9ec904cd82965947864faa7ce4` |
| Active `principal_variation_search.rs` | `2d1cd0f5e4ff086fb93793132f305cb900f29474e417ff24ab0a501a64c46e91` |
| Active `principal_variation_search/plays.rs` | `3cdc75c23620e504d73ab1659e029b1af00009c20e8b4ccbc0c853ddcd0e95f5` |
| Active `principal_variation_search/first_replies.rs` | `2d6a4644be5cbbef0be8eb0dfdbe97e418615f9ec904cd82965947864faa7ce4` |

### Reviewed activation at `571df96f`

These digests describe the original paths and activation at that revision.
Reproduce them by running the same patch and copy commands in an export of
`571df96f`.

| Path | SHA-256 |
|---|---|
| Staged `activate.patch` | `2534ff23f9940b2680b5d034002520ae2269c95a28b665fe428823707c9e4557` |
| Staged `first_replies.rs` | `ef2d2ddf37a9ee4881375b4c83832d5f48526eabe589288cf02f0fb0c09926dc` |
| Active `principal_variation_search.rs` | `2ff8434bb6d3424c07d6130b1ba01f3942dd4f23dfb5ab709a94dba790fdfe6c` |
| Active `principal_variation_search/plays.rs` | `7d86920c55e829507b0c135f06eda933d9b17e0e315edb80d8f651090babf115` |
| Active `principal_variation_search/first_replies.rs` | `ef2d2ddf37a9ee4881375b4c83832d5f48526eabe589288cf02f0fb0c09926dc` |

```sh
cargo test --locked -p search --lib principal_variation_search
```

The command on retained search must fail the live play observation at the
eight overlay sites. The rule check and other principal variation search
tests should pass. The live observation returns its first error. For the
full census in a disposable copy, collect the first-reply mismatches from
`check_below` and `check_one_search` and fail at the end of
`each_staged_node_plays_what_the_rule_says_in_each_search`. Leave all other
errors immediate. Compare the unique node and move pairs in each check
with the keys of `first-replies.tsv`, in both table starts.

Before relying on the successor, run the same test command and census on
the real candidate in a disposable copy with the original checks. It must
differ at exactly those same eight pairs, with the score and bounds checks
passing. On the candidate with the successor active, exercise a wrong named
reply, the losing capture at each quiet site with one reply still played,
and a second reply at an affected site. Show the individual failures and a
passing run on the intact candidate. Record the revision, each fault,
command and diagnostic on fisher-qda.3.

If the candidate is kept, its pull request retires the old first-reply
checks by activating this patch. The original eight values remain in
`plays.tsv` as the overlay's input and for reproducing the retained
derivation. The overlay supplies the active first-reply requirement at
those sites. Keep both TSVs byte for byte. If the order is dropped, the
retained revision keeps its existing reader and checks.
