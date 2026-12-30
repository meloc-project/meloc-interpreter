use std::fs;
use std::io::Write;
use std::process::Command;

/// Writes the source in its own folder, in a file named like the module.
fn temp_meloc(case: &str, source: &str) -> std::path::PathBuf {
    let name = source
        .lines()
        .find_map(|line| line.strip_prefix("name: "))
        .unwrap();
    let dir = std::env::temp_dir().join(format!("meloc-cli-test-{}-{case}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let path = dir.join(format!("{name}.meloc"));
    let mut file = fs::File::create(&path).unwrap();
    file.write_all(source.as_bytes()).unwrap();
    path
}

fn stdout(out: &std::process::Output) -> String {
    String::from_utf8_lossy(&out.stdout).into_owned()
}

fn stderr(out: &std::process::Output) -> String {
    String::from_utf8_lossy(&out.stderr).into_owned()
}

const HELLO: &str = r#"doctype: meloc@0.1.0/module
name: hello
output:
    type: text
    formula: if person = some then "Hello, {person}!" else "Hello, world!"
inputs:
    -
        name: person
        type: text?
"#;

#[test]
fn executes_module_with_and_without_inputs() {
    let path = temp_meloc("hello", HELLO);
    let arg = path.to_str().unwrap().to_string();

    let out = Command::new(env!("CARGO_BIN_EXE_meloc"))
        .arg(&arg)
        .output()
        .unwrap();
    assert!(out.status.success(), "stderr: {}", stderr(&out));
    assert_eq!(stdout(&out), "Hello, world!\n");

    let out = Command::new(env!("CARGO_BIN_EXE_meloc"))
        .args(["--input", "person=\"Ada\""])
        .arg(&arg)
        .output()
        .unwrap();
    assert!(out.status.success(), "stderr: {}", stderr(&out));
    assert_eq!(stdout(&out), "Hello, Ada!\n");
    let _ = fs::remove_dir_all(path.parent().unwrap());
}

#[test]
fn prints_text_with_newlines_as_plain_text() {
    let source = r#"doctype: meloc@0.1.0/module
name: t
output:
    type: text
    formula: "line1\nline2\nline3"
"#;
    let path = temp_meloc("newlines", source);
    let arg = path.to_str().unwrap().to_string();

    let out = Command::new(env!("CARGO_BIN_EXE_meloc"))
        .arg(&arg)
        .output()
        .unwrap();
    assert!(out.status.success(), "stderr: {}", stderr(&out));
    assert_eq!(stdout(&out), "line1\nline2\nline3\n");
    let _ = fs::remove_dir_all(path.parent().unwrap());
}

#[test]
fn rejects_invalid_module_and_bad_input() {
    let path = temp_meloc("invalid", "name: nope\n");
    let arg = path.to_str().unwrap().to_string();
    let out = Command::new(env!("CARGO_BIN_EXE_meloc"))
        .arg(&arg)
        .output()
        .unwrap();
    assert!(!out.status.success());
    assert!(stderr(&out).contains("error["));
    let _ = fs::remove_dir_all(path.parent().unwrap());

    let path = temp_meloc("bad-input", HELLO);
    let arg = path.to_str().unwrap().to_string();
    let out = Command::new(env!("CARGO_BIN_EXE_meloc"))
        .args(["--input", "person=1"])
        .arg(&arg)
        .output()
        .unwrap();
    assert!(!out.status.success());
    assert!(stderr(&out).contains("error[input/type-mismatch]"));
    let _ = fs::remove_dir_all(path.parent().unwrap());
}

#[test]
fn rejects_files_named_differently_from_the_module() {
    let path = temp_meloc("other-name", HELLO);
    let other = path.with_file_name("other.meloc");
    fs::rename(&path, &other).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_meloc"))
        .arg(&other)
        .output()
        .unwrap();
    assert!(!out.status.success());
    assert!(stderr(&out).contains("error[format/file-name-mismatch]"));
    let _ = fs::remove_dir_all(path.parent().unwrap());
}

#[test]
fn rejects_other_file_extensions() {
    let path = temp_meloc("extension", HELLO);
    let other = path.with_extension("txt");
    fs::rename(&path, &other).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_meloc"))
        .arg(&other)
        .output()
        .unwrap();
    assert!(!out.status.success());
    assert!(stderr(&out).contains("error[format/file-name-mismatch]"));
    let _ = fs::remove_dir_all(path.parent().unwrap());
}

#[test]
fn rejects_repeated_inputs() {
    let path = temp_meloc("repeated-input", HELLO);
    let out = Command::new(env!("CARGO_BIN_EXE_meloc"))
        .arg(&path)
        .args(["--input", "a=1", "--input", "a=2"])
        .output()
        .unwrap();
    assert!(!out.status.success());
    assert!(stderr(&out).contains("error[input/repeated]: input 'a': "));
    let _ = fs::remove_dir_all(path.parent().unwrap());
}

#[test]
fn help_is_available() {
    let out = Command::new(env!("CARGO_BIN_EXE_meloc"))
        .arg("--help")
        .output()
        .unwrap();
    assert!(out.status.success());
    assert!(stdout(&out).contains("meloc"));
    assert!(stdout(&out).contains("--input"));
    assert!(stdout(&out).contains("Supported specification version: 0.1.0"));
}
