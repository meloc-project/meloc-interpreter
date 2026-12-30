use std::fs;
use std::io::Write;
use std::process::Command;

fn temp_meloc(name: &str, source: &str) -> std::path::PathBuf {
    let mut path = std::env::temp_dir();
    path.push(format!(
        "meloc-cli-test-{}-{name}.meloc",
        std::process::id()
    ));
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

const HELLO: &str = r#"doctype: meloc@0.0.0/module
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
    let _ = fs::remove_file(path);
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
    let _ = fs::remove_file(path);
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
    assert!(stderr(&out).contains("error:"));
    let _ = fs::remove_file(path);

    let path = temp_meloc("bad-input", HELLO);
    let arg = path.to_str().unwrap().to_string();
    let out = Command::new(env!("CARGO_BIN_EXE_meloc"))
        .args(["--input", "person=1"])
        .arg(&arg)
        .output()
        .unwrap();
    assert!(!out.status.success());
    assert!(stderr(&out).contains("Type mismatch"));
    let _ = fs::remove_file(path);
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
}
