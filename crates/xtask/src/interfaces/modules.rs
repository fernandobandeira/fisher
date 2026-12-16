use std::fs;
use std::io::ErrorKind;
use std::path::Path;

use crate::glossary::is_keyword;
use crate::rust_tokens::{Token, lex};

pub(super) fn check_crate(
    root: &Path,
    directory: &Path,
    diagnostics: &mut Vec<String>,
) -> Result<(), String> {
    scan_directory(root, &directory.join("src"), false, diagnostics)?;
    scan_directory(root, &directory.join("tests"), true, diagnostics)
}

fn scan_directory(
    root: &Path,
    directory: &Path,
    in_tests: bool,
    diagnostics: &mut Vec<String>,
) -> Result<(), String> {
    let io_error = |error| format!("{}: {error}", directory.display());
    let entries = match fs::read_dir(directory) {
        Ok(entries) => entries,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(io_error(error)),
    };
    for entry in entries {
        let entry = entry.map_err(io_error)?;
        let kind = entry.file_type().map_err(io_error)?;
        let path = entry.path();
        if kind.is_dir() {
            scan_directory(
                root,
                &path,
                in_tests || test_name(path.file_name()),
                diagnostics,
            )?;
        } else if kind.is_file() && path.extension().is_some_and(|ext| ext == "rs") {
            let source = fs::read_to_string(&path)
                .map_err(|error| format!("{}: {error}", path.display()))?;
            let in_tests = in_tests || test_name(path.file_stem());
            let path = path.strip_prefix(root).unwrap_or(&path);
            let tokens = lex(&source).map_err(|error| format!("{}: {error}", path.display()))?;
            scan_scope(&tokens, in_tests, path, diagnostics);
        }
    }
    Ok(())
}

fn test_name(name: Option<&std::ffi::OsStr>) -> bool {
    name.and_then(std::ffi::OsStr::to_str)
        .is_some_and(|name| name == "tests" || name.ends_with("_tests"))
}

fn scan_scope<'a>(
    tokens: &'a [Token<'a>],
    in_tests: bool,
    path: &Path,
    diagnostics: &mut Vec<String>,
) -> &'a [Token<'a>] {
    let (scope_is_test, mut remaining) = test_attributes(tokens, true);
    let in_tests = in_tests || scope_is_test;
    while !remaining.is_empty() {
        let (item_is_test, item) = test_attributes(remaining, false);
        let item_is_test = in_tests || item_is_test;
        let [token, rest @ ..] = without_visibility(item) else {
            break;
        };
        remaining = match (token.text, rest) {
            ("}", _) => return rest,
            ("{", _) => scan_scope(rest, item_is_test, path, diagnostics),
            (
                "mod",
                [
                    name,
                    end @ Token {
                        text: "{" | ";", ..
                    },
                    rest @ ..,
                ],
            ) => {
                check_module(name, item_is_test, path, diagnostics);
                if end.text == "{" {
                    scan_scope(rest, item_is_test, path, diagnostics)
                } else {
                    rest
                }
            }
            // Precise capture bounds start with `use<` in an opaque type.
            ("use", [Token { text: "<", .. }, ..]) => rest,
            ("use", _) => check_use(rest, item_is_test, path, token.line, diagnostics),
            _ => macro_tail(token, rest).unwrap_or(rest),
        };
    }
    remaining
}

fn check_module(name: &Token<'_>, in_tests: bool, path: &Path, diagnostics: &mut Vec<String>) {
    let name_text = name.text.trim_start_matches("r#");
    let last_word = name_text.rsplit('_').next().unwrap_or_default();
    let numbered = is_number(last_word) || last_word.strip_prefix("part").is_some_and(is_number);
    let generic = matches!(
        last_word,
        "helpers" | "utils" | "misc" | "common" | "support"
    );
    let test_support = in_tests && (last_word == "support" || name_text == "common");
    let reason = if numbered {
        "is a numbered part"
    } else if generic && !test_support {
        "is a generic bucket"
    } else {
        return;
    };
    diagnostics.push(format!(
        "{}:{}: module {name_text:?} {reason}. Name it for the responsibility it owns.",
        path.display(),
        name.line,
    ));
}

fn is_number(text: &str) -> bool {
    !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_digit())
}

fn check_use<'a>(
    tokens: &'a [Token<'a>],
    in_tests: bool,
    path: &Path,
    line: usize,
    diagnostics: &mut Vec<String>,
) -> &'a [Token<'a>] {
    let end = tokens
        .iter()
        .position(|token| token.text == ";")
        .unwrap_or(tokens.len());
    let Some((tree, end)) = tokens.split_at_checked(end) else {
        return tokens;
    };
    if !in_tests && imports_parent_glob(tree) {
        diagnostics.push(format!(
            "{}:{line}: import by name from the parent module instead of using a parent glob.",
            path.display(),
        ));
    }
    end
}

fn imports_parent_glob(tree: &[Token<'_>]) -> bool {
    // A comma restores the path prefix shared by the rest of its group.
    let mut groups = Vec::new();
    let mut parent = false;
    for token in tree {
        match token.text {
            "super" => parent = true,
            "{" => groups.push(parent),
            "}" => {
                groups.pop();
            }
            "," => parent = groups.last().copied().unwrap_or_default(),
            ":" => {}
            "*" if parent => return true,
            _ => parent = false,
        }
    }
    false
}

fn test_attributes<'a>(mut tokens: &'a [Token<'a>], inner: bool) -> (bool, &'a [Token<'a>]) {
    let mut test = false;
    while let (
        true,
        [
            Token { text: "#", .. },
            Token { text: "!", .. },
            opening @ ..,
        ],
    )
    | (false, [Token { text: "#", .. }, opening @ ..]) = (inner, tokens)
    {
        let [Token { text: "[", .. }, ..] = opening else {
            break;
        };
        let Some((body, rest)) = delimited(opening) else {
            break;
        };
        test |= matches!(
            body,
            [
                Token { text: "cfg", .. },
                Token { text: "(", .. },
                Token { text: "test", .. },
                Token { text: ")", .. }
            ]
        );
        tokens = rest;
    }
    (test, tokens)
}

fn without_visibility<'a>(tokens: &'a [Token<'a>]) -> &'a [Token<'a>] {
    match tokens {
        [Token { text: "pub", .. }, rest @ ..] => {
            if let [Token { text: "(", .. }, ..] = rest
                && let Some((_, tail)) = delimited(rest)
            {
                return tail;
            }
            rest
        }
        _ => tokens,
    }
}

fn macro_tail<'a>(name: &Token<'_>, rest: &'a [Token<'a>]) -> Option<&'a [Token<'a>]> {
    let opening = match rest {
        [Token { text: "!", .. }, _, opening @ ..] if name.text == "macro_rules" => opening,
        [Token { text: "!", .. }, opening @ ..]
            if name.is_identifier() && !is_keyword(name.text) =>
        {
            opening
        }
        _ => return None,
    };
    delimited(opening).map(|(_, tail)| tail)
}

fn delimited<'a>(tokens: &'a [Token<'a>]) -> Option<(&'a [Token<'a>], &'a [Token<'a>])> {
    let [open, rest @ ..] = tokens else {
        return None;
    };
    let close = match open.text {
        "(" => ")",
        "[" => "]",
        "{" => "}",
        _ => return None,
    };
    let mut depth = 1;
    let end = rest.iter().position(|token| {
        if token.text == open.text {
            depth += 1;
        } else if token.text == close {
            depth -= 1;
        }
        depth == 0
    })?;
    let (body, close) = rest.split_at_checked(end)?;
    Some((body, close.get(1..)?))
}
