use std::{
    fs, io,
    path::PathBuf,
    process::{self, Command, Output},
    sync::atomic::{AtomicUsize, Ordering},
};

struct Workspace(PathBuf);

impl Workspace {
    fn new() -> io::Result<Self> {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let path = std::env::temp_dir().join(format!(
            "fisher-xtask-{}-{}",
            process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&path)?;
        let workspace = Self(path);
        fs::create_dir_all(workspace.0.join("crates/example/src"))?;
        fs::write(
            workspace.0.join("GLOSSARY.md"),
            include_str!("../fixtures/glossary.md"),
        )?;
        Ok(workspace)
    }

    fn write_root(&self, source: &str) -> io::Result<()> {
        fs::write(self.0.join("crates/example/src/lib.rs"), source)
    }

    fn write_source(&self, path: &str, source: &str) -> io::Result<()> {
        let path = self.0.join("crates/example").join(path);
        if let Some(directory) = path.parent() {
            fs::create_dir_all(directory)?;
        }
        fs::write(path, source)
    }

    fn run(&self, check: &str) -> io::Result<Output> {
        Command::new(env!("CARGO_BIN_EXE_xtask"))
            .args([check, "--root"])
            .arg(&self.0)
            .output()
    }
}

impl Drop for Workspace {
    fn drop(&mut self) {
        drop(fs::remove_dir_all(&self.0));
    }
}

fn accepts(output: &Output) {
    assert!(output.status.success(), "{output:?}");
    assert!(output.stderr.is_empty(), "{output:?}");
}

fn rejects(output: &Output, diagnostic: &str) {
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains(diagnostic), "{stderr}");
}

#[test]
fn glossary_reports_identifiers_and_accepts_near_misses() -> io::Result<()> {
    let workspace = Workspace::new()?;
    workspace.write_root(include_str!("../fixtures/bad.rs"))?;
    rejects(
        &workspace.run("glossary")?,
        "crates/example/src/lib.rs:1:4: identifier \"row\" uses \"row\". The glossary term is \"Rank\" (GLOSSARY.md:3). Rename it.",
    );
    workspace.write_root(include_str!("../fixtures/near_misses.rs"))?;
    accepts(&workspace.run("glossary")?);
    Ok(())
}

#[test]
fn interfaces_reports_public_modules_and_accepts_re_exports() -> io::Result<()> {
    let workspace = Workspace::new()?;
    workspace.write_root("pub mod implementation;")?;
    rejects(
        &workspace.run("interfaces")?,
        "crates/example/src/lib.rs:1: use a private module and explicitly re-export its public items at the crate root.",
    );
    workspace.write_root("mod implementation; pub use implementation::Position;")?;
    accepts(&workspace.run("interfaces")?);
    Ok(())
}

#[test]
fn interfaces_rejects_numbered_and_generic_module_names() -> io::Result<()> {
    let workspace = Workspace::new()?;
    workspace.write_source(
        "src/search/order.rs",
        include_str!("../fixtures/modules/names.rs"),
    )?;
    workspace.write_source("tests/search.rs", "mod search_part_4 {}\nmod helpers {}")?;
    let output = workspace.run("interfaces")?;
    for (line, name) in [
        (2, "search_2"),
        (3, "search_part3"),
        (4, "part_2"),
        (5, "part3"),
        (6, "helpers"),
        (7, "utils"),
        (8, "search_misc"),
        (9, "common"),
        (10, "search_support"),
    ] {
        rejects(
            &output,
            &format!("crates/example/src/search/order.rs:{line}: module {name:?}"),
        );
    }
    rejects(
        &output,
        "crates/example/tests/search.rs:1: module \"search_part_4\"",
    );
    rejects(
        &output,
        "crates/example/tests/search.rs:2: module \"helpers\"",
    );
    Ok(())
}

#[test]
fn interfaces_rejects_parent_globs_outside_tests() -> io::Result<()> {
    let workspace = Workspace::new()?;
    workspace.write_source(
        "src/search.rs",
        include_str!("../fixtures/modules/imports.rs"),
    )?;
    let output = workspace.run("interfaces")?;
    let lines = [2, 3, 6, 7, 8, 11, 14, 16, 18, 20, 21, 23, 26, 28, 29];
    for line in lines {
        rejects(
            &output,
            &format!("crates/example/src/search.rs:{line}: import by name"),
        );
    }
    assert_eq!(
        String::from_utf8_lossy(&output.stderr).lines().count(),
        lines.len(),
    );
    Ok(())
}

#[test]
fn interfaces_requires_test_configuration_in_source_files() -> io::Result<()> {
    let workspace = Workspace::new()?;
    for path in [
        "src/legal_tests.rs",
        "src/legal_tests/order.rs",
        "src/tests.rs",
    ] {
        workspace.write_source(path, "use super::*;")?;
        rejects(
            &workspace.run("interfaces")?,
            &format!("crates/example/{path}:1: import by name"),
        );
    }
    Ok(())
}

#[test]
fn interfaces_accepts_meaningful_names_and_test_imports() -> io::Result<()> {
    let workspace = Workspace::new()?;
    workspace.write_source(
        "src/search.rs",
        include_str!("../fixtures/modules/near_misses.rs"),
    )?;
    for path in ["src/search/tests.rs", "src/search/tests/observed.rs"] {
        workspace.write_source(path, "#![cfg(test)]\nuse super::*; mod support;")?;
    }
    workspace.write_source("src/witness.rs", "#![cfg(test)]\nuse super::*; mod common;")?;
    workspace.write_source("tests/support/mod.rs", "use super::*;")?;
    workspace.write_source("tests/search.rs", "use super::*; mod support; mod common;")?;
    workspace.write_source("fixtures/unchecked.rs", "mod helpers; use super::*;")?;
    workspace.write_source("src/notes.txt", "mod helpers; use super::*;")?;
    accepts(&workspace.run("interfaces")?);
    Ok(())
}

#[test]
fn reports_missing_inputs_and_invalid_commands() -> io::Result<()> {
    let workspace = Workspace::new()?;
    fs::remove_dir_all(workspace.0.join("crates"))?;
    rejects(&workspace.run("interfaces")?, "/crates:");
    fs::remove_file(workspace.0.join("GLOSSARY.md"))?;
    rejects(&workspace.run("glossary")?, "/GLOSSARY.md:");
    rejects(&workspace.run("unknown")?, "Usage: cargo xtask");
    Ok(())
}

#[test]
fn uses_the_workspace_by_default_and_rejects_an_unknown_option() -> io::Result<()> {
    let command = || Command::new(env!("CARGO_BIN_EXE_xtask"));
    accepts(&command().arg("glossary").output()?);
    accepts(&command().arg("interfaces").output()?);
    accepts(&command().arg("thin-binary").output()?);
    let workspace = Workspace::new()?;
    rejects(
        &command()
            .args(["glossary", "--other"])
            .arg(&workspace.0)
            .output()?,
        "Usage: cargo xtask",
    );
    Ok(())
}

#[test]
fn glossary_checks_only_rust_sources_and_skips_fixture_and_build_paths() -> io::Result<()> {
    let workspace = Workspace::new()?;
    for directory in ["crates/example/target", "crates/xtask/fixtures"] {
        fs::create_dir_all(workspace.0.join(directory))?;
        fs::write(workspace.0.join(directory).join("bad.rs"), "fn row() {}")?;
    }
    fs::write(workspace.0.join("crates/example/notes.txt"), "fn row() {}")?;
    accepts(&workspace.run("glossary")?);
    Ok(())
}

#[test]
fn interfaces_skips_binary_crates_but_reports_other_read_errors() -> io::Result<()> {
    let workspace = Workspace::new()?;
    fs::write(
        workspace.0.join("crates/example/src/main.rs"),
        "fn main() {}",
    )?;
    accepts(&workspace.run("interfaces")?);
    fs::create_dir(workspace.0.join("crates/example/src/lib.rs"))?;
    rejects(&workspace.run("interfaces")?, "crates/example/src/lib.rs:");
    Ok(())
}

#[test]
fn interfaces_reports_a_source_directory_that_cannot_be_read() -> io::Result<()> {
    let workspace = Workspace::new()?;
    workspace.write_source("tests", "This must be a directory.")?;
    rejects(&workspace.run("interfaces")?, "crates/example/tests:");
    Ok(())
}

#[test]
fn interfaces_counts_the_shebang_before_the_public_module() -> io::Result<()> {
    let workspace = Workspace::new()?;
    workspace.write_root("#!/usr/bin/env script\npub mod implementation;")?;
    rejects(
        &workspace.run("interfaces")?,
        "crates/example/src/lib.rs:2: use a private module",
    );
    Ok(())
}

const FISHER_MANIFEST: &str = "crates/fisher/Cargo.toml";
const FISHER_MAIN: &str = "crates/fisher/src/main.rs";

fn fisher_workspace() -> io::Result<Workspace> {
    let workspace = Workspace::new()?;
    fs::create_dir_all(workspace.0.join("crates/fisher/src"))?;
    fs::write(
        workspace.0.join("Cargo.toml"),
        "[workspace]\nresolver = \"3\"\nmembers = [\"crates/fisher\"]\n",
    )?;
    fs::write(
        workspace.0.join(FISHER_MANIFEST),
        "[package]\nname = \"fisher\"\nversion = \"0.1.0\"\nedition = \"2024\"\n",
    )?;
    fs::write(
        workspace.0.join(FISHER_MAIN),
        include_str!("../fixtures/thin-binary/wiring.rs"),
    )?;
    Ok(workspace)
}

#[test]
fn thin_binary_reports_the_historical_main_and_accepts_wiring() -> io::Result<()> {
    let workspace = fisher_workspace()?;
    let tests = workspace.0.join("crates/fisher/tests");
    fs::create_dir(&tests)?;
    fs::write(tests.join("protocol.rs"), "fn helper() {}")?;
    fs::write(workspace.0.join("crates/fisher/src/notes.txt"), "notes")?;
    accepts(&workspace.run("thin-binary")?);

    let main = workspace.0.join(FISHER_MAIN);
    fs::write(&main, include_str!("../fixtures/thin-binary/bad.rs"))?;
    rejects(
        &workspace.run("thin-binary")?,
        "Only main may be declared as a named function. Move the logic to the library crate that owns it.",
    );

    fs::write(
        &main,
        include_str!("../fixtures/thin-binary/near_misses.rs"),
    )?;
    accepts(&workspace.run("thin-binary")?);
    Ok(())
}

#[test]
fn thin_binary_rejects_each_banned_source_form() -> io::Result<()> {
    let workspace = fisher_workspace()?;
    for (source, line, diagnostic) in [
        (
            "fn main() { fn r#helper() {} }",
            1,
            "Only main may be declared",
        ),
        ("fn main() { fn main() {} }", 1, "Only main may be declared"),
        ("fn main() {}\nmod parser;", 2, "Module declarations"),
        (
            "use std::include as x;\nfn main() {}",
            1,
            "The include identifier",
        ),
        (
            "fn main() { include!(\"parser.rs\"); }",
            1,
            "The include identifier",
        ),
        (
            "use core::{include as x};\nfn main() {}",
            1,
            "The include identifier",
        ),
        (
            "fn main() { let _ = include_str!(\"data\"); }",
            1,
            "The include_str identifier",
        ),
        (
            "use std::r#include_str as x;\nfn main() {}",
            1,
            "The include_str identifier",
        ),
        (
            "fn main() { let _ = r#include_bytes /* data */ !(\"data\"); }",
            1,
            "The include_bytes identifier",
        ),
        (
            "use core::{r#include_bytes as x};\nfn main() {}",
            1,
            "The include_bytes identifier",
        ),
        (
            "#[ /* module path */ path = \"parser.rs\"]\nfn main() {}",
            1,
            "The #[path] attribute",
        ),
        (
            "#![path = \"parser.rs\"]\nfn main() {}",
            1,
            "The #[path] attribute",
        ),
        ("#[path]\nfn main() {}", 1, "The #[path] attribute"),
        (
            "\u{feff}#!/usr/bin/env script\nfn main() {}\nmod parser;",
            3,
            "Module declarations",
        ),
        (
            "fn main() {}\nmacro_rules! helper { () => {} }",
            2,
            "macro_rules!",
        ),
        ("fn main() {}\nimpl Parser {}", 2, "impl"),
        ("// No entry point", 1, "Declare fn main"),
    ] {
        fs::write(workspace.0.join(FISHER_MAIN), source)?;
        rejects(
            &workspace.run("thin-binary")?,
            &format!("{FISHER_MAIN}:{line}: {diagnostic}"),
        );
    }
    Ok(())
}

#[test]
fn thin_binary_reports_source_diagnostics_in_line_order() -> io::Result<()> {
    let workspace = fisher_workspace()?;
    fs::write(
        workspace.0.join(FISHER_MAIN),
        "fn main() {}\nmod parser;\n\n\n\n\n\n\n\nimpl Parser {}",
    )?;
    let output = workspace.run("thin-binary")?;
    rejects(&output, &format!("{FISHER_MAIN}:2: Module declarations"));
    let stderr = String::from_utf8_lossy(&output.stderr);
    let locations: Vec<_> = stderr.lines().map(|line| line.split(": ").next()).collect();
    assert_eq!(
        locations,
        [
            Some("crates/fisher/src/main.rs:2"),
            Some("crates/fisher/src/main.rs:10")
        ],
    );
    Ok(())
}

#[test]
fn thin_binary_rejects_extra_rust_source_in_nested_directories() -> io::Result<()> {
    let workspace = fisher_workspace()?;
    let nested = "crates/fisher/src/command";
    fs::create_dir(workspace.0.join(nested))?;
    fs::write(workspace.0.join(nested).join("parser.rs"), "fn parse() {}")?;
    rejects(
        &workspace.run("thin-binary")?,
        "crates/fisher/src/command/parser.rs: Keep src/main.rs as the only Rust source",
    );
    Ok(())
}

#[test]
fn thin_binary_checks_explicit_targets_and_build_scripts() -> io::Result<()> {
    let workspace = fisher_workspace()?;
    let manifest_path = workspace.0.join(FISHER_MANIFEST);
    let manifest = fs::read_to_string(&manifest_path)?;
    fs::write(workspace.0.join("crates/fisher/other.rs"), "fn main() {}")?;
    for package_options in ["", "autobins = false\n"] {
        fs::write(
            &manifest_path,
            format!(
                "{manifest}{package_options}\n[[bin]]\nname = \"other\"\npath = \"other.rs\"\n"
            ),
        )?;
        rejects(
            &workspace.run("thin-binary")?,
            "fisher must have exactly one binary target at src/main.rs",
        );
    }
    fs::write(
        &manifest_path,
        format!("{manifest}autobins = false\n\n[lib]\npath = \"other.rs\"\n"),
    )?;
    rejects(
        &workspace.run("thin-binary")?,
        "fisher must have exactly one binary target at src/main.rs",
    );

    fs::write(&manifest_path, &manifest)?;
    fs::write(workspace.0.join("crates/fisher/build.rs"), "fn main() {}")?;
    rejects(
        &workspace.run("thin-binary")?,
        "fisher cannot have a build script",
    );
    fs::write(&manifest_path, format!("{manifest}build = \"other.rs\"\n"))?;
    rejects(
        &workspace.run("thin-binary")?,
        "fisher cannot have a build script",
    );
    fs::write(&manifest_path, format!("{manifest}build = false\n"))?;
    accepts(&workspace.run("thin-binary")?);
    Ok(())
}

#[test]
fn thin_binary_reports_missing_metadata_and_source() -> io::Result<()> {
    let empty = Workspace::new()?;
    rejects(&empty.run("thin-binary")?, "cargo metadata failed");
    fs::remove_dir_all(&empty.0)?;
    rejects(
        &empty.run("thin-binary")?,
        &format!("{}:", empty.0.display()),
    );
    let workspace = fisher_workspace()?;
    let manifest_path = workspace.0.join(FISHER_MANIFEST);
    let manifest = fs::read_to_string(&manifest_path)?;
    fs::write(&manifest_path, manifest.replace("fisher", "other"))?;
    rejects(
        &workspace.run("thin-binary")?,
        "could not find the fisher package",
    );
    fs::write(&manifest_path, &manifest)?;
    fs::write(workspace.0.join(FISHER_MAIN), [0xff])?;
    rejects(
        &workspace.run("thin-binary")?,
        "src/main.rs: stream did not contain valid UTF-8",
    );
    fs::remove_dir_all(workspace.0.join("crates/fisher/src"))?;
    fs::write(workspace.0.join("crates/fisher/other.rs"), "fn main() {}")?;
    fs::write(
        &manifest_path,
        format!("{manifest}\n[[bin]]\nname = \"other\"\npath = \"other.rs\"\n"),
    )?;
    rejects(&workspace.run("thin-binary")?, "crates/fisher/src:");
    Ok(())
}

fn todo_workspace() -> io::Result<Workspace> {
    let workspace = Workspace::new()?;
    for directory in [
        "scripts",
        "strength/subdirectory",
        "verification/models/pondering",
        "crates/xtask/fixtures",
        "crates/target",
    ] {
        fs::create_dir_all(workspace.0.join(directory))?;
    }
    Ok(workspace)
}

fn rejected_lines(output: &Output, expected: &[(&str, usize)]) {
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    let stderr = String::from_utf8_lossy(&output.stderr);
    let locations: Vec<_> = stderr
        .lines()
        .map(|line| line.splitn(3, ':').take(2).collect::<Vec<_>>().join(":"))
        .collect();
    let expected: Vec<_> = expected
        .iter()
        .map(|(path, line)| format!("{path}:{line}"))
        .collect();
    assert_eq!(locations, expected, "{stderr}");
    assert!(
        stderr.contains("TODO(fisher-<id>): <nonblank description>"),
        "{stderr}"
    );
}

#[test]
fn todos_rejects_each_bad_rust_comment() -> io::Result<()> {
    let workspace = todo_workspace()?;
    workspace.write_root(include_str!("../fixtures/todo_bad.rs"))?;
    rejected_lines(
        &workspace.run("todos")?,
        &[1, 2, 3, 5, 6, 8, 9, 10, 11, 12, 13, 14].map(|line| ("crates/example/src/lib.rs", line)),
    );
    Ok(())
}

#[test]
fn todos_checks_script_comments_by_extension_and_shebang() -> io::Result<()> {
    let workspace = todo_workspace()?;
    let python = include_str!("../fixtures/todo_bad.py");
    let shell = include_str!("../fixtures/todo_bad.sh");
    fs::write(workspace.0.join("scripts/example.py"), python)?;
    fs::write(workspace.0.join("scripts/example.sh"), shell)?;
    fs::write(workspace.0.join("strength/subdirectory/python"), python)?;
    fs::write(
        workspace.0.join("strength/subdirectory/shell.script"),
        shell,
    )?;
    fs::write(
        workspace.0.join("verification/models/pondering/check"),
        python,
    )?;
    let python_lines: &[usize] = &[2, 3, 4];
    let shell_lines: &[usize] = &[2, 3, 4, 7, 11, 12, 16, 17, 18];
    let expected: Vec<_> = [
        ("scripts/example.py", python_lines),
        ("scripts/example.sh", shell_lines),
        ("strength/subdirectory/python", python_lines),
        ("strength/subdirectory/shell.script", shell_lines),
        ("verification/models/pondering/check", python_lines),
    ]
    .into_iter()
    .flat_map(|(path, lines)| lines.iter().map(move |&line| (path, line)))
    .collect();
    rejected_lines(&workspace.run("todos")?, &expected);
    Ok(())
}

#[test]
fn todos_accepts_near_misses_and_ignores_out_of_scope_paths() -> io::Result<()> {
    let workspace = todo_workspace()?;
    workspace.write_root(include_str!("../fixtures/todo_near_misses.rs"))?;
    for (path, source) in [
        (
            "scripts/example",
            include_str!("../fixtures/todo_near_misses.py"),
        ),
        (
            "strength/example.sh",
            include_str!("../fixtures/todo_near_misses.sh"),
        ),
        ("crates/xtask/fixtures/skipped.rs", "// TODO"),
        ("crates/target/skipped.rs", "// TODO"),
        ("crates/example/notes.txt", "// TODO"),
        ("scripts/notes.md", "#!/bin/sh\n# TODO"),
        ("scripts/notes", "# An extensionless document\n# TODO"),
        ("strength/example.rs", "// TODO"),
    ] {
        fs::write(workspace.0.join(path), source)?;
    }
    accepts(&workspace.run("todos")?);
    Ok(())
}

#[test]
fn todos_counts_shebang_and_reports_missing_inputs() -> io::Result<()> {
    let workspace = todo_workspace()?;
    workspace.write_root("\u{feff}#!/usr/bin/env rust-script\n/** TODO */")?;
    rejected_lines(
        &workspace.run("todos")?,
        &[("crates/example/src/lib.rs", 2)],
    );
    fs::remove_dir_all(workspace.0.join("crates"))?;
    rejects(&workspace.run("todos")?, "/crates:");
    fs::create_dir(workspace.0.join("crates"))?;
    fs::remove_dir_all(workspace.0.join("scripts"))?;
    rejects(&workspace.run("todos")?, "scripts");
    Ok(())
}

#[test]
fn todos_reports_an_unreadable_rust_source() -> io::Result<()> {
    let workspace = todo_workspace()?;
    fs::write(workspace.0.join("crates/example/src/lib.rs"), [0xFF])?;
    rejects(&workspace.run("todos")?, "crates/example/src/lib.rs:");
    Ok(())
}

#[test]
fn todos_reports_an_undecodable_script() -> io::Result<()> {
    let workspace = todo_workspace()?;
    for (path, source) in [
        ("scripts/example.sh", b"# \xff\n".as_slice()),
        ("scripts/example.py", b"pass\npass\n# \xff\n".as_slice()),
        ("scripts/example.py", b"# \xff\n".as_slice()),
    ] {
        let script = workspace.0.join(path);
        fs::write(&script, source)?;
        let output = workspace.run("todos")?;
        rejects(&output, &format!("{path}: cannot decode script:"));
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert_eq!(stderr.lines().count(), 1, "{stderr}");
        fs::remove_file(script)?;
    }
    Ok(())
}

#[test]
fn todos_accepts_a_python_encoding_declaration() -> io::Result<()> {
    let workspace = todo_workspace()?;
    fs::write(
        workspace.0.join("scripts/example.py"),
        b"# coding: latin-1\n# TODO(fisher-0a): \xff\n",
    )?;
    accepts(&workspace.run("todos")?);
    Ok(())
}

#[test]
fn todos_reports_a_missing_python_interpreter() -> io::Result<()> {
    let workspace = todo_workspace()?;
    fs::create_dir(workspace.0.join("empty-path"))?;
    rejects(
        &Command::new(env!("CARGO_BIN_EXE_xtask"))
            .args(["todos", "--root"])
            .arg(&workspace.0)
            .env("PATH", workspace.0.join("empty-path"))
            .output()?,
        "could not run python3 to read script comments:",
    );
    Ok(())
}
