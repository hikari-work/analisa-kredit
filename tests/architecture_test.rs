use std::fs;
use std::path::{Path, PathBuf};

const FORBIDDEN: &str = "crate::modules";

fn rust_files_under(root: &Path) -> Vec<PathBuf> {
    let mut files = Vec::new();
    let mut pending = vec![root.to_path_buf()];
    while let Some(dir) = pending.pop() {
        let entries = fs::read_dir(&dir)
            .unwrap_or_else(|err| panic!("failed to read directory {}: {err}", dir.display()));
        for entry in entries {
            let entry = entry
                .unwrap_or_else(|err| panic!("failed to read entry in {}: {err}", dir.display()));
            let path = entry.path();
            let file_type = entry
                .file_type()
                .unwrap_or_else(|err| panic!("failed to stat {}: {err}", path.display()));
            if file_type.is_dir() {
                pending.push(path);
            } else if path.extension().and_then(|ext| ext.to_str()) == Some("rs") {
                files.push(path);
            }
        }
    }
    files.sort();
    files
}

fn scan(root: &Path) -> Vec<(PathBuf, String)> {
    rust_files_under(root)
        .into_iter()
        .map(|path| {
            let contents = fs::read_to_string(&path)
                .unwrap_or_else(|err| panic!("failed to read {}: {err}", path.display()));
            (path, contents)
        })
        .collect()
}

fn next_is(bytes: &[u8], index: usize, expected: u8) -> bool {
    index + 1 < bytes.len() && bytes[index + 1] == expected
}

fn is_ident_start(byte: u8) -> bool {
    byte.is_ascii_alphabetic() || byte == b'_'
}

fn is_ident_continue(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_'
}

fn skip_line_comment(bytes: &[u8], mut index: usize) -> usize {
    while index < bytes.len() && bytes[index] != b'\n' {
        index += 1;
    }
    index
}

fn skip_block_comment(bytes: &[u8], line: &mut usize, mut index: usize) -> usize {
    index += 2;
    let mut depth = 1usize;
    while index < bytes.len() && depth > 0 {
        if bytes[index] == b'\n' {
            *line += 1;
            index += 1;
        } else if bytes[index] == b'/' && next_is(bytes, index, b'*') {
            depth += 1;
            index += 2;
        } else if bytes[index] == b'*' && next_is(bytes, index, b'/') {
            depth -= 1;
            index += 2;
        } else {
            index += 1;
        }
    }
    index
}

fn raw_string_hashes(bytes: &[u8], index: usize) -> Option<usize> {
    let mut cursor = index;
    if bytes.get(cursor) == Some(&b'b') {
        cursor += 1;
    }
    if bytes.get(cursor) != Some(&b'r') {
        return None;
    }
    cursor += 1;
    let mut hashes = 0usize;
    while bytes.get(cursor) == Some(&b'#') {
        hashes += 1;
        cursor += 1;
    }
    if bytes.get(cursor) == Some(&b'"') {
        Some(hashes)
    } else {
        None
    }
}

fn skip_raw_string(bytes: &[u8], line: &mut usize, index: usize, hashes: usize) -> usize {
    let mut cursor = index;
    if bytes.get(cursor) == Some(&b'b') {
        cursor += 1;
    }
    cursor += 1;
    cursor += hashes;
    cursor += 1;
    while cursor < bytes.len() {
        if bytes[cursor] == b'\n' {
            *line += 1;
        }
        if bytes[cursor] == b'"' {
            let mut probe = cursor + 1;
            let mut found = 0usize;
            while found < hashes && bytes.get(probe) == Some(&b'#') {
                found += 1;
                probe += 1;
            }
            if found == hashes {
                return probe;
            }
        }
        cursor += 1;
    }
    cursor
}

fn utf8_width(byte: u8) -> usize {
    if byte < 0x80 {
        1
    } else if byte >> 5 == 0b110 {
        2
    } else if byte >> 4 == 0b1110 {
        3
    } else if byte >> 3 == 0b11110 {
        4
    } else {
        1
    }
}

fn char_literal_end(bytes: &[u8], index: usize) -> Option<usize> {
    let mut cursor = index + 1;
    if cursor >= bytes.len() || bytes[cursor] == b'\n' {
        return None;
    }
    if bytes[cursor] == b'\\' {
        cursor += 1;
        while cursor < bytes.len() && bytes[cursor] != b'\'' {
            if bytes[cursor] == b'\n' {
                return None;
            }
            cursor += 1;
        }
        return (cursor < bytes.len()).then_some(cursor + 1);
    }
    cursor += utf8_width(bytes[cursor]);
    (bytes.get(cursor) == Some(&b'\'')).then_some(cursor + 1)
}

fn skip_string(bytes: &[u8], line: &mut usize, index: usize) -> usize {
    let mut cursor = index + 1;
    while cursor < bytes.len() {
        match bytes[cursor] {
            b'\\' => cursor += 2,
            b'"' => return cursor + 1,
            b'\n' => {
                *line += 1;
                cursor += 1;
            }
            _ => cursor += 1,
        }
    }
    cursor
}

fn collect_use(bytes: &[u8], mut index: usize, mut line: usize) -> Option<(usize, usize, String)> {
    let mut statement = String::new();
    while index < bytes.len() {
        let byte = bytes[index];
        if byte == b'\n' {
            line += 1;
            statement.push(' ');
            index += 1;
        } else if byte == b'/' && next_is(bytes, index, b'/') {
            index = skip_line_comment(bytes, index);
            statement.push(' ');
        } else if byte == b'/' && next_is(bytes, index, b'*') {
            index = skip_block_comment(bytes, &mut line, index);
            statement.push(' ');
        } else if let Some(hashes) = raw_string_hashes(bytes, index) {
            index = skip_raw_string(bytes, &mut line, index, hashes);
            statement.push(' ');
        } else if byte == b'"' {
            index = skip_string(bytes, &mut line, index);
            statement.push(' ');
        } else if byte == b'\'' {
            match char_literal_end(bytes, index) {
                Some(end) => {
                    statement.push(' ');
                    index = end;
                }
                None => {
                    statement.push('\'');
                    index += 1;
                }
            }
        } else if byte == b';' {
            return Some((index + 1, line, statement));
        } else {
            statement.push(if byte.is_ascii() { byte as char } else { ' ' });
            index += 1;
        }
    }
    None
}

fn use_statements(contents: &str) -> Vec<(usize, String)> {
    let bytes = contents.as_bytes();
    let mut statements = Vec::new();
    let mut index = 0usize;
    let mut line = 1usize;
    while index < bytes.len() {
        let byte = bytes[index];
        if byte == b'\n' {
            line += 1;
            index += 1;
        } else if byte == b'/' && next_is(bytes, index, b'/') {
            index = skip_line_comment(bytes, index);
        } else if byte == b'/' && next_is(bytes, index, b'*') {
            index = skip_block_comment(bytes, &mut line, index);
        } else if let Some(hashes) = raw_string_hashes(bytes, index) {
            index = skip_raw_string(bytes, &mut line, index, hashes);
        } else if byte == b'"' {
            index = skip_string(bytes, &mut line, index);
        } else if byte == b'\'' {
            match char_literal_end(bytes, index) {
                Some(end) => index = end,
                None => index += 1,
            }
        } else if is_ident_start(byte) {
            let start = index;
            index += 1;
            while index < bytes.len() && is_ident_continue(bytes[index]) {
                index += 1;
            }
            let raw_identifier = start > 0 && bytes[start - 1] == b'#';
            if !raw_identifier
                && &contents[start..index] == "use"
                && let Some((end, next_line, statement)) = collect_use(bytes, index, line)
            {
                statements.push((line, statement));
                line = next_line;
                index = end;
            }
        } else {
            index += 1;
        }
    }
    statements
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Token<'a> {
    Ident(&'a str),
    PathSep,
    Open,
    Close,
    Comma,
}

fn use_tokens(statement: &str) -> Vec<Token<'_>> {
    let bytes = statement.as_bytes();
    let mut tokens = Vec::new();
    let mut index = 0usize;
    while index < bytes.len() {
        let byte = bytes[index];
        if byte.is_ascii_whitespace() {
            index += 1;
        } else if is_ident_start(byte) {
            let start = index;
            index += 1;
            while index < bytes.len() && is_ident_continue(bytes[index]) {
                index += 1;
            }
            tokens.push(Token::Ident(&statement[start..index]));
        } else if byte == b':' && next_is(bytes, index, b':') {
            tokens.push(Token::PathSep);
            index += 2;
        } else if byte == b'{' {
            tokens.push(Token::Open);
            index += 1;
        } else if byte == b'}' {
            tokens.push(Token::Close);
            index += 1;
        } else if byte == b',' {
            tokens.push(Token::Comma);
            index += 1;
        } else {
            index += 1;
        }
    }
    tokens
}

fn crate_group_imports_modules(tokens: &[Token<'_>], open: usize) -> bool {
    let mut depth = 1usize;
    let mut expect_item = true;
    let mut index = open + 1;
    while index < tokens.len() {
        match tokens[index] {
            Token::Open => depth += 1,
            Token::Close => {
                depth -= 1;
                if depth == 0 {
                    return false;
                }
                expect_item = false;
            }
            Token::Comma => {
                if depth == 1 {
                    expect_item = true;
                }
            }
            Token::Ident(name) => {
                if depth == 1 && expect_item && name == "modules" {
                    return true;
                }
                if depth == 1 {
                    expect_item = false;
                }
            }
            Token::PathSep => {
                if depth == 1 {
                    expect_item = false;
                }
            }
        }
        index += 1;
    }
    false
}

fn forbidden_use(statement: &str) -> bool {
    let tokens = use_tokens(statement);
    let mut index = 0usize;
    while index + 1 < tokens.len() {
        if tokens[index] == Token::Ident("crate") && tokens[index + 1] == Token::PathSep {
            match tokens.get(index + 2) {
                Some(Token::Ident("modules")) => return true,
                Some(Token::Open) if crate_group_imports_modules(&tokens, index + 2) => {
                    return true;
                }
                _ => {}
            }
        }
        index += 1;
    }
    false
}

fn violations(files: &[(PathBuf, String)]) -> Vec<String> {
    files
        .iter()
        .flat_map(|(path, contents)| {
            use_statements(contents)
                .into_iter()
                .filter(|(_, statement)| forbidden_use(statement))
                .map(move |(line, _)| format!("{}:{}", path.display(), line))
        })
        .collect()
}

#[test]
fn shared_module_never_imports_crate_modules() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/shared");
    let scanned = scan(&root);
    assert!(
        !scanned.is_empty(),
        "no Rust files found under {}",
        root.display()
    );
    let found = violations(&scanned);
    assert!(
        found.is_empty(),
        "`{}` appears {} time(s) in {} file(s) scanned under {}:\n{}",
        FORBIDDEN,
        found.len(),
        scanned.len(),
        root.display(),
        found.join("\n")
    );
    eprintln!(
        "architecture_test scanned {} Rust files under {}",
        scanned.len(),
        root.display()
    );
}

#[test]
fn scan_reports_injected_reference_with_file_and_line() {
    let sandbox = std::env::temp_dir().join(format!("analisa-kredit-arch-{}", std::process::id()));
    let _ = fs::remove_dir_all(&sandbox);
    let nested = sandbox.join("nested");
    fs::create_dir_all(&nested).expect("create sandbox directory");
    fs::write(sandbox.join("clean.rs"), "pub fn ok() {}\n").expect("write clean file");
    let allowed = nested.join("allowed.rs");
    fs::write(
        &allowed,
        "pub fn ok() { let text = \"use crate::modules::auth;\"; }\n// use crate::modules;\nuse crate::modules_extra::thing;\n",
    )
    .expect("write allowed file");
    let brace = nested.join("brace_form.rs");
    fs::write(&brace, "use crate::{mods, modules};\n").expect("write brace form file");
    let multiline = nested.join("multi_line.rs");
    fs::write(
        &multiline,
        "use crate::{\n    error,\n    modules::auth,\n};\n",
    )
    .expect("write multi line file");
    let offending = nested.join("offender.rs");
    fs::write(&offending, "pub fn ok() {}\nuse crate::modules::auth;\n")
        .expect("write offending file");
    let pub_use = sandbox.join("pub_use.rs");
    fs::write(
        &pub_use,
        "pub use crate::modules::audit;\npub(crate) use crate::{config, modules};\n",
    )
    .expect("write pub use file");

    let scanned = scan(&sandbox);
    let found = violations(&scanned);
    let _ = fs::remove_dir_all(&sandbox);

    assert_eq!(
        scanned.len(),
        6,
        "walker must recurse into nested directories"
    );
    assert_eq!(
        found,
        vec![
            format!("{}:1", brace.display()),
            format!("{}:1", multiline.display()),
            format!("{}:2", offending.display()),
            format!("{}:1", pub_use.display()),
            format!("{}:2", pub_use.display()),
        ],
        "violation must name the offending file and line for plain, brace, multi-line, and pub use imports"
    );
}
