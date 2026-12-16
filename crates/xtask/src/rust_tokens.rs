use ra_ap_rustc_lexer::{FrontmatterAllowed, TokenKind, strip_shebang, tokenize};

pub(crate) struct Token<'a> {
    pub(crate) text: &'a str,
    kind: TokenKind,
    pub(crate) line: usize,
}

impl Token<'_> {
    pub(crate) fn is_identifier(&self) -> bool {
        matches!(self.kind, TokenKind::Ident | TokenKind::RawIdent)
    }
}

pub(crate) fn lex(source: &str) -> Result<Vec<Token<'_>>, &'static str> {
    let source = source.strip_prefix('\u{feff}').unwrap_or(source);
    let (shebang, mut remaining) = source
        .split_at_checked(strip_shebang(source).unwrap_or_default())
        .ok_or("invalid Rust shebang boundary")?;
    let mut line = shebang.matches('\n').count() + 1;
    let mut tokens = Vec::new();
    for token in tokenize(remaining, FrontmatterAllowed::Yes) {
        let (text, rest) = usize::try_from(token.len)
            .ok()
            .and_then(|len| remaining.split_at_checked(len))
            .ok_or("invalid Rust token boundary")?;
        remaining = rest;
        if !matches!(
            token.kind,
            TokenKind::Whitespace | TokenKind::LineComment { .. } | TokenKind::BlockComment { .. }
        ) {
            tokens.push(Token {
                text,
                kind: token.kind,
                line,
            });
        }
        line += text.matches('\n').count();
    }
    Ok(tokens)
}
