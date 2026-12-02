use std::{collections::BTreeMap, env, error::Error, fs, io, path::PathBuf};

use syn::{ImplItem, Item, Type, spanned::Spanned};

fn main() -> Result<(), Box<dyn Error>> {
    let mut files = Vec::new();
    let mut args = env::args_os().skip(1).peekable();
    let methods = args.next_if(|arg| arg == "--inherent-methods").is_some();
    for path in args.map(PathBuf::from) {
        let source =
            fs::read_to_string(&path).map_err(|error| format!("{}: {error}", path.display()))?;
        let file =
            syn::parse_file(&source).map_err(|error| format!("{}: {error}", path.display()))?;
        let source = spanned_source(&source, &file);
        let items = if methods {
            serde_json::to_value(inherent_methods(source, &file.items)?)?
        } else {
            let mut bindings = Vec::new();
            collect(source, &file.items, &mut bindings)?;
            serde_json::to_value(bindings)?
        };
        files.push(items);
    }
    serde_json::to_writer(io::stdout().lock(), &files)?;
    Ok(())
}

fn spanned_source<'a>(source: &'a str, file: &syn::File) -> &'a str {
    // Syn strips the BOM and shebang before recording byte offsets.
    let source = source.strip_prefix('\u{feff}').unwrap_or(source);
    file.shebang
        .as_deref()
        .and_then(|shebang| source.strip_prefix(shebang))
        .unwrap_or(source)
}

fn inherent_methods<'a>(
    source: &'a str,
    items: &[Item],
) -> Result<BTreeMap<String, Vec<&'a str>>, &'static str> {
    let mut methods = BTreeMap::<_, Vec<_>>::new();
    for item in items {
        let Item::Impl(implementation) = item else {
            continue;
        };
        if implementation.trait_.is_some() {
            continue;
        }
        let Type::Path(owner) = implementation.self_ty.as_ref() else {
            continue;
        };
        let Some(owner) = owner.path.get_ident() else {
            continue;
        };
        for item in &implementation.items {
            if let ImplItem::Fn(method) = item {
                let name = format!("{owner}::{}", method.sig.ident);
                let function = source
                    .get(method.span().byte_range())
                    .ok_or("invalid Rust method span")?;
                methods.entry(name).or_default().push(function);
            }
        }
    }
    Ok(methods)
}

fn collect(source: &str, items: &[Item], bindings: &mut Vec<String>) -> Result<(), &'static str> {
    for item in items {
        let mut range = match item {
            Item::Use(_) | Item::Mod(_) => item.span().byte_range(),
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
        let text = source
            .get(range)
            .filter(|text| !text.is_empty())
            .ok_or("invalid Rust binding span")?;
        bindings.push(text.to_owned());
        if let Some((_, items)) = nested {
            collect(source, items, bindings)?;
            bindings.push("}".to_owned());
        }
    }
    Ok(())
}
