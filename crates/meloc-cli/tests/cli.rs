use std::ffi::OsString;
use std::fs;
use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Output, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};

static NEXT: AtomicUsize = AtomicUsize::new(0);

fn temp_meloc(name: &str, source: &str) -> PathBuf {
    let id = NEXT.fetch_add(1, Ordering::Relaxed);
    let mut path = std::env::temp_dir();
    path.push(format!(
        "meloc-cli-test-{}-{id}-{name}.meloc",
        std::process::id()
    ));
    fs::write(&path, source).unwrap();
    path
}

fn run_on_source(source: &str, args: &[&str]) -> Output {
    let path = temp_meloc("case", source);
    let mut cmd_args: Vec<OsString> = vec![path.clone().into()];
    cmd_args.extend(args.iter().map(OsString::from));
    let out = Command::new(env!("CARGO_BIN_EXE_meloc"))
        .args(cmd_args)
        .output()
        .unwrap();
    let _ = fs::remove_file(path);
    out
}

fn stdout(out: &Output) -> String {
    String::from_utf8_lossy(&out.stdout).into_owned()
}

fn stderr(out: &Output) -> String {
    String::from_utf8_lossy(&out.stderr).into_owned()
}

fn assert_success(out: &Output, expected_stdout: &str) {
    assert!(out.status.success(), "stderr: {}", stderr(out));
    assert_eq!(stdout(out), expected_stdout);
    assert_eq!(stderr(out), "");
}

fn assert_failure(out: &Output, expected_stderr: &str) {
    assert!(!out.status.success(), "stdout: {}", stdout(out));
    assert_eq!(stdout(out), "");
    assert_eq!(stderr(out), expected_stderr);
}

const HELLO_TEXT: &str = r#"doctype: meloc@0.0.0/module
name: hello
output:
    type: text
    formula: "Hello, {person}!"
inputs:
    -
        name: person
        type: text?
        default-value: "world"
"#;

#[test]
fn cli_long_help_is_exhaustive() {
    let out = Command::new(env!("CARGO_BIN_EXE_meloc"))
        .arg("--help")
        .output()
        .unwrap();
    assert!(out.status.success());
    let text = stdout(&out);
    for needle in [
        "File execution pipeline:",
        "Usage: meloc [OPTIONS] [FILE]",
        "--input <NAME=VALUE>",
        "parsed as a Meloc expression",
        "Examples:",
        "Input value rules:",
        "Output and diagnostics:",
        "0.3...",
        "Native reference (generated from meloc-core):",
    ] {
        assert!(text.contains(needle), "missing help section: {needle}");
    }
    for native in meloc_core::NATIVES {
        assert!(
            text.contains(native.signature),
            "missing native in help: {}",
            native.signature
        );
    }
}

#[test]
fn cli_eval_formula_directly() {
    let out = Command::new(env!("CARGO_BIN_EXE_meloc"))
        .args(["-e", "2.divide(3)"])
        .output()
        .unwrap();
    assert!(out.status.success(), "stderr: {}", stderr(&out));
    assert_eq!(stdout(&out), "0.6...\n");

    let out = Command::new(env!("CARGO_BIN_EXE_meloc"))
        .args(["--eval", "\"hello\".uppercase"])
        .output()
        .unwrap();
    assert!(out.status.success());
    assert_eq!(stdout(&out), "\"HELLO\"\n");

    let out = Command::new(env!("CARGO_BIN_EXE_meloc"))
        .args(["-e", "1/3"])
        .output()
        .unwrap();
    assert!(!out.status.success());
    assert!(stderr(&out).contains("unexpected character in formula"));
}

#[test]
fn cli_fmt_canonical_nestedtext_stdout_and_write() {
    let id = NEXT.fetch_add(1, Ordering::Relaxed);
    let mut path = std::env::temp_dir();
    path.push(format!(
        "meloc-cli-test-{}-{id}-fmt.meloc",
        std::process::id()
    ));
    fs::write(
        &path,
        "doctype: meloc@0.0.0/module\nname: t\noutput:\n  type: text\n  formula: \"x\"\n",
    )
    .unwrap();
    let path_arg = path.to_str().unwrap().to_string();

    let out = Command::new(env!("CARGO_BIN_EXE_meloc"))
        .args(["fmt", &path_arg])
        .output()
        .unwrap();
    assert!(out.status.success(), "stderr: {}", stderr(&out));
    assert!(stdout(&out).contains("    type: text\n"));

    let out = Command::new(env!("CARGO_BIN_EXE_meloc"))
        .args(["fmt", &path_arg, "--write"])
        .output()
        .unwrap();
    assert!(out.status.success(), "stderr: {}", stderr(&out));
    assert_eq!(stdout(&out), "");
    let rewritten = fs::read_to_string(&path).unwrap();
    assert!(rewritten.contains("    type: text\n"));
    let _ = fs::remove_file(&path);
}

#[test]
fn cli_fmt_reads_module_from_stdin() {
    let source = "doctype: meloc@0.0.0/module\nname: t\noutput:\n  type: text\n  formula: \"x\"\n";
    let out = run_with_stdin(&["fmt", "-"], source);
    assert!(out.status.success(), "stderr: {}", stderr(&out));
    assert!(stdout(&out).contains("    type: text\n"));
}

#[test]
fn cli_explain_prints_trace() {
    let out = Command::new(env!("CARGO_BIN_EXE_meloc"))
        .args(["-e", "1.divide(3)", "--explain"])
        .output()
        .unwrap();
    assert!(out.status.success(), "stderr: {}", stderr(&out));
    let text = stdout(&out);
    assert!(text.contains("formula: 1.divide(3)"));
    assert!(text.contains("context.inputs: <empty>"));
    assert!(text.contains("ast: MethodCall"));
    assert!(text.contains("result: 0.3..."));
}

#[test]
fn cli_eval_cannot_be_combined_with_file_or_input() {
    let path = temp_meloc("conflict", HELLO_TEXT);
    let out = Command::new(env!("CARGO_BIN_EXE_meloc"))
        .arg(&path)
        .args(["-e", "yes"])
        .output()
        .unwrap();
    assert!(!out.status.success());
    let _ = fs::remove_file(path);

    let out = Command::new(env!("CARGO_BIN_EXE_meloc"))
        .args(["-e", "yes", "--input", "x=yes"])
        .output()
        .unwrap();
    assert!(!out.status.success());
}

#[test]
fn cli_repl_has_no_state() {
    let mut child = Command::new(env!("CARGO_BIN_EXE_meloc"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    {
        let stdin = child.stdin.as_mut().unwrap();
        writeln!(stdin, "yes").unwrap();
        writeln!(stdin, "exit").unwrap();
    }
    let out = child.wait_with_output().unwrap();
    assert!(out.status.success(), "stderr: {}", stderr(&out));
    let text = stdout(&out);
    assert!(text.starts_with("meloc> "));
    assert!(text.contains("yes"));
    // no variables: a bare name is an error, not a stored value
    let mut child = Command::new(env!("CARGO_BIN_EXE_meloc"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    {
        let stdin = child.stdin.as_mut().unwrap();
        writeln!(stdin, "x").unwrap();
        writeln!(stdin, "quit").unwrap();
    }
    let out = child.wait_with_output().unwrap();
    assert!(stderr(&out).contains("unknown property 'x'"));
}

#[test]
fn cli_hello_default_and_input() {
    let out = run_on_source(HELLO_TEXT, &[]);
    assert_success(&out, "\"Hello, world!\"\n");

    let out = run_on_source(HELLO_TEXT, &["--input", r#"person="4.50""#]);
    assert_success(&out, "\"Hello, 4.50!\"\n");
}

#[test]
fn cli_text_input_must_be_meloc_text_not_number() {
    let out = run_on_source(HELLO_TEXT, &["--input", "person=4.50"]);
    assert_failure(
        &out,
        "error: Type mismatch: value '4.50' is type [number], but 'text?' was expected\n",
    );
}

#[test]
fn cli_text_input_allows_escaped_quotes() {
    let source = r#"doctype: meloc@0.0.0/module
name: t
output:
    type: text
    formula: "Hello, my {name}!"
inputs:
    -
        name: name
        type: text
"#;
    let out = run_on_source(source, &["--input", r#"name="\"amigo\"""#]);
    assert_success(&out, "\"Hello, my \\\"amigo\\\"!\"\n");
}

#[test]
fn cli_number_type_exact_integer_and_decimal() {
    let source = r#"doctype: meloc@0.0.0/module
name: t
output:
    type: number
    formula: value
inputs:
    -
        name: value
        type: number
"#;
    let out = run_on_source(source, &["--input", "value=600500400300200100"]);
    assert_success(&out, "600500400300200100\n");
    let out = run_on_source(source, &["--input", "value=-8.75"]);
    assert_success(&out, "-8.75\n");
    let out = run_on_source(source, &["--input", "value=1"]);
    assert_success(&out, "1\n");
}

#[test]
fn cli_assertion_only_yes_no_and_missing_required() {
    let source = r#"doctype: meloc@0.0.0/module
name: t
output:
    type: assertion
    formula: answer
inputs:
    -
        name: answer
        type: assertion
"#;
    assert_failure(
        &run_on_source(source, &[]),
        "error: Missing input 'answer'\n",
    );
    assert_success(&run_on_source(source, &["--input", "answer=yes"]), "yes\n");
    assert_success(&run_on_source(source, &["--input", "answer=no"]), "no\n");
    assert!(
        !run_on_source(source, &["--input", "answer=true"])
            .status
            .success()
    );
}

#[test]
fn cli_assertion_text_difference_and_not_equal() {
    let assertion = r#"doctype: meloc@0.0.0/module
name: t
output:
    type: assertion
    formula: no
"#;
    assert_success(&run_on_source(assertion, &[]), "no\n");

    let text = r#"doctype: meloc@0.0.0/module
name: t
output:
    type: text
    formula: "no"
"#;
    assert_success(&run_on_source(text, &[]), "\"no\"\n");

    let neq = r#"doctype: meloc@0.0.0/module
name: t
output:
    type: assertion
    formula: 1 != 2
"#;
    assert_success(&run_on_source(neq, &[]), "yes\n");
}

#[test]
fn cli_none_some_and_list_output_meloc_format() {
    let none = r#"doctype: meloc@0.0.0/module
name: t
output:
    type: text?
    formula: none
"#;
    assert_success(&run_on_source(none, &[]), "none\n");

    let list = r#"doctype: meloc@0.0.0/module
name: t
output:
    type: list(number)
    formula: list(1, 2, 3)
"#;
    assert_success(&run_on_source(list, &[]), "list(1, 2, 3)\n");

    let list_text = r#"doctype: meloc@0.0.0/module
name: t
output:
    type: list(text)
    formula: list("no", "yes")
"#;
    assert_success(&run_on_source(list_text, &[]), "list(\"no\", \"yes\")\n");
}

#[test]
fn cli_some_cannot_be_output_or_default_but_keyword_works() {
    let some_output = r#"doctype: meloc@0.0.0/module
name: t
output:
    type: text
    formula: some
"#;
    assert!(!run_on_source(some_output, &[]).status.success());

    let some_default = r#"doctype: meloc@0.0.0/module
name: t
output:
    type: text
    formula: "x"
inputs:
    -
        name: x
        type: text?
        default-value: some
"#;
    assert!(!run_on_source(some_default, &[]).status.success());

    let presence = r#"doctype: meloc@0.0.0/module
name: t
output:
    type: assertion
    formula: 5 = some
"#;
    assert_success(&run_on_source(presence, &[]), "yes\n");
}

#[test]
fn cli_native_functions_as_text_as_number_add_join_text() {
    let source = r#"doctype: meloc@0.0.0/module
name: t
output:
    type: text
    formula: "{1.as-text} {\"5\".as-number} {\"a\".add(\"b\")} {list(\"a\", \"b\").join-as-text(\", \")}"
"#;
    assert_success(&run_on_source(source, &[]), "\"1 5 ab a, b\"\n");
}

#[test]
fn cli_if_then_else_and_embedded_logic() {
    let source = r#"doctype: meloc@0.0.0/module
name: t
output:
    type: text
    formula: "answer {if no then \"a\" else \"b\"}"
"#;
    assert_success(&run_on_source(source, &[]), "\"answer b\"\n");
}

#[test]
fn cli_named_and_positional_cannot_be_mixed() {
    let source = r#"doctype: meloc@0.0.0/module
name: t
output:
    type: text
    formula: "a".add("b", text: "c")
"#;
    assert!(!run_on_source(source, &[]).status.success());
}

#[test]
fn cli_invalid_default_value_type_message() {
    let source = r#"doctype: meloc@0.0.0/module
name: t
inputs:
    -
        name: answer
        type: assertion?
        default-value: "yes"
"#;
    assert_failure(
        &run_on_source(source, &[]),
        "error: Type mismatch: input 'answer': default-value '\"yes\"' is type [text], but 'assertion?' was expected\n",
    );
}

#[test]
fn cli_list_constructor_rejects_multi_type_and_output_type_mismatch() {
    let source = r#"doctype: meloc@0.0.0/module
name: t
output:
    type: list(number)
    formula: list(1, "1")
"#;
    assert!(!run_on_source(source, &[]).status.success());

    let source = r#"doctype: meloc@0.0.0/module
name: t
output:
    type: list(number)
    formula: list(1, 2).add("x")
"#;
    assert!(!run_on_source(source, &[]).status.success());
}

#[test]
fn cli_malformed_formula_and_type_errors() {
    let bad_formula = r#"doctype: meloc@0.0.0/module
name: t
output:
    type: text
    formula: "unterminated
"#;
    assert!(!run_on_source(bad_formula, &[]).status.success());

    let bad_type = r#"doctype: meloc@0.0.0/module
name: t
inputs:
    -
        name: x
        type: list
"#;
    assert!(!run_on_source(bad_type, &[]).status.success());

    let output_mismatch = r#"doctype: meloc@0.0.0/module
name: t
output:
    type: number
    formula: "5"
"#;
    assert!(!run_on_source(output_mismatch, &[]).status.success());
}

#[test]
fn cli_unknown_input_rejected() {
    let out = run_on_source(HELLO_TEXT, &["--input", "nope=\"x\""]);
    assert!(!out.status.success());
    assert!(stderr(&out).contains("Unknown input 'nope'"));
}

fn run_with_stdin(args: &[&str], stdin_data: &str) -> Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_meloc"))
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    {
        let mut stdin = child.stdin.take().unwrap();
        stdin.write_all(stdin_data.as_bytes()).unwrap();
    }
    child.wait_with_output().unwrap()
}

#[test]
fn cli_module_from_stdin() {
    let out = run_with_stdin(&["-"], HELLO_TEXT);
    assert!(out.status.success(), "stderr: {}", stderr(&out));
    assert_eq!(stdout(&out), "\"Hello, world!\"\n");
}

#[test]
fn cli_module_from_stdin_with_input() {
    let out = run_with_stdin(&["-", "--input", "person=\"Ada\""], HELLO_TEXT);
    assert!(out.status.success(), "stderr: {}", stderr(&out));
    assert_eq!(stdout(&out), "\"Hello, Ada!\"\n");
}

#[test]
fn cli_module_from_stdin_with_batch() {
    let id = NEXT.fetch_add(1, Ordering::Relaxed);
    let mut batch_path = std::env::temp_dir();
    batch_path.push(format!(
        "meloc-cli-test-{}-{id}-batch.nt",
        std::process::id()
    ));
    fs::write(
        &batch_path,
        "-\n    person: \"Ada\"\n-\n    person: \"Grace\"\n",
    )
    .unwrap();
    let batch_arg = batch_path.to_str().unwrap().to_string();
    let out = run_with_stdin(&["-", "--batch", &batch_arg], HELLO_TEXT);
    let _ = fs::remove_file(&batch_path);
    assert!(out.status.success(), "stderr: {}", stderr(&out));
    assert_eq!(stdout(&out), "\"Hello, Ada!\"\n\"Hello, Grace!\"\n");
}

#[test]
fn cli_check_accepts_static_module() {
    let source = r#"doctype: meloc@0.0.0/module
name: t
static:
    -
        name: base
        type: number
        value: 10
output:
    type: number
    formula: base.add(1)
"#;
    let path = temp_meloc("check-static", source);
    let path_arg = path.to_str().unwrap().to_string();
    let out = Command::new(env!("CARGO_BIN_EXE_meloc"))
        .args(["check", &path_arg])
        .output()
        .unwrap();
    let _ = fs::remove_file(&path);
    assert!(out.status.success(), "stderr: {}", stderr(&out));
    assert_eq!(stdout(&out), "");
}

#[test]
fn cli_info_shows_static_properties() {
    let source = r#"doctype: meloc@0.0.0/module
name: t
static:
    -
        name: base
        type: number
        value: 10
        access: open
output:
    type: number
    formula: base
"#;
    let path = temp_meloc("info-static", source);
    let path_arg = path.to_str().unwrap().to_string();
    let out = Command::new(env!("CARGO_BIN_EXE_meloc"))
        .args(["info", &path_arg])
        .output()
        .unwrap();
    let _ = fs::remove_file(&path);
    assert!(out.status.success(), "stderr: {}", stderr(&out));
    let text = stdout(&out);
    assert!(text.contains("statics.count: 1"));
    assert!(text.contains("static.0.name: base"));
    assert!(text.contains("static.0.type: number"));
    assert!(text.contains("static.0.access: open"));
    assert!(text.contains("static.0.value: 10"));
}

#[test]
fn cli_fmt_preserves_static() {
    let source = r#"doctype: meloc@0.0.0/module
name: t
static:
    -
        name: base
        type: number
        value: 10
output:
    type: number
    formula: base
"#;
    let path = temp_meloc("fmt-static", source);
    let path_arg = path.to_str().unwrap().to_string();
    let out = Command::new(env!("CARGO_BIN_EXE_meloc"))
        .args(["fmt", &path_arg])
        .output()
        .unwrap();
    let _ = fs::remove_file(&path);
    assert!(out.status.success(), "stderr: {}", stderr(&out));
    let text = stdout(&out);
    assert!(text.contains("static:\n"));
    assert!(text.contains("        name: base\n"));
    assert!(text.contains("        value: 10\n"));
}

#[test]
fn cli_info_does_not_expose_private_static() {
    let source = r#"doctype: meloc@0.0.0/module
name: t
static:
    -
        name: secret
        type: number
        value: 10
        access: private
output:
    type: number
    formula: secret
"#;
    let path = temp_meloc("info-private-static", source);
    let path_arg = path.to_str().unwrap().to_string();
    let out = Command::new(env!("CARGO_BIN_EXE_meloc"))
        .args(["info", &path_arg])
        .output()
        .unwrap();
    let _ = fs::remove_file(&path);
    assert!(out.status.success(), "stderr: {}", stderr(&out));
    let text = stdout(&out);
    assert!(text.contains("statics.count: 0"));
    assert!(!text.contains("static.0"));
    assert!(!text.contains("value: 10"));
}

#[test]
fn cli_check_rejects_malformed_formula() {
    let source = r#"doctype: meloc@0.0.0/module
name: t
output:
    type: number
    formula: 1.add(2
"#;
    let path = temp_meloc("check-malformed", source);
    let path_arg = path.to_str().unwrap().to_string();
    let out = Command::new(env!("CARGO_BIN_EXE_meloc"))
        .args(["check", &path_arg])
        .output()
        .unwrap();
    let _ = fs::remove_file(&path);
    assert!(!out.status.success());
    assert!(stderr(&out).contains("error:"));
}

#[test]
fn cli_complex_list_input() {
    let source = r#"doctype: meloc@0.0.0/module
name: t
output:
    type: list(list(number))
    formula: value
inputs:
    -
        name: value
        type: list(list(number))
"#;
    let out = run_on_source(source, &["--input", "value=list(list(1, 2), list(3, 4))"]);
    assert!(out.status.success(), "stderr: {}", stderr(&out));
    assert_eq!(stdout(&out), "list(list(1, 2), list(3, 4))\n");
}

#[test]
fn cli_module_without_output() {
    let source = r#"doctype: meloc@0.0.0/module
name: t
inputs:
    -
        name: x
        type: number
"#;
    let out = run_on_source(source, &["--input", "x=1"]);
    assert!(out.status.success(), "stderr: {}", stderr(&out));
    assert_eq!(stdout(&out), "");
}
