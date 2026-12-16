use std::{env, error::Error, fs, io, ops::Range, path::PathBuf};

use syn::{ImplItem, Item, TraitItem, spanned::Spanned};

fn main() -> Result<(), Box<dyn Error>> {
    let mut files = Vec::new();
    for path in env::args_os().skip(1).map(PathBuf::from) {
        let source =
            fs::read_to_string(&path).map_err(|error| format!("{}: {error}", path.display()))?;
        let items = bindings(&source).map_err(|error| format!("{}: {error}", path.display()))?;
        files.push(items);
    }
    serde_json::to_writer(io::stdout().lock(), &files)?;
    Ok(())
}

fn bindings(source: &str) -> Result<Vec<String>, Box<dyn Error>> {
    let file = syn::parse_file(source)?;
    // Syn strips the BOM and shebang before recording byte offsets.
    let source = source.strip_prefix('\u{feff}').unwrap_or(source);
    let source = file
        .shebang
        .as_deref()
        .and_then(|shebang| source.strip_prefix(shebang))
        .unwrap_or(source);
    let mut bindings = Vec::new();
    collect(source, &file.items, &mut bindings)?;
    Ok(bindings)
}

fn collect(source: &str, items: &[Item], bindings: &mut Vec<String>) -> Result<(), &'static str> {
    for item in items {
        let mut range = match item {
            Item::Use(_)
            | Item::Mod(_)
            | Item::Const(_)
            | Item::Static(_)
            | Item::Type(_)
            | Item::Macro(_) => item.span().byte_range(),
            Item::Impl(item) => {
                for member in &item.items {
                    if matches!(member, ImplItem::Const(_) | ImplItem::Type(_)) {
                        push_binding(source, member.span().byte_range(), bindings)?;
                    }
                }
                continue;
            }
            Item::Trait(item) => {
                for member in &item.items {
                    if matches!(member, TraitItem::Const(_) | TraitItem::Type(_)) {
                        push_binding(source, member.span().byte_range(), bindings)?;
                    }
                }
                continue;
            }
            _ => continue,
        };
        let nested = match item {
            Item::Mod(module) => module.content.as_ref(),
            _ => None,
        };
        if let Some((brace, _)) = nested {
            // Include the declaration and the nested bindings without hashing
            // unrelated functions in the inline module.
            range.end = brace.span.open().byte_range().end;
        }
        push_binding(source, range, bindings)?;
        if let Some((_, items)) = nested {
            collect(source, items, bindings)?;
            bindings.push("}".to_owned());
        }
    }
    Ok(())
}

fn push_binding(
    source: &str,
    range: Range<usize>,
    bindings: &mut Vec<String>,
) -> Result<(), &'static str> {
    let text = source
        .get(range)
        .filter(|text| !text.is_empty())
        .ok_or("invalid Rust binding span")?;
    bindings.push(text.to_owned());
    Ok(())
}
