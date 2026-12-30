use meloc_core::{ErrorCode, MelocDiagnostic, Span};

#[test]
fn rust_style_diagnostic_note_help_span() {
    let err = MelocDiagnostic::new(ErrorCode::TypeMismatch, "expected number, found text")
        .with_note("type inferred from `list(1, \"x\")`")
        .with_help("use `list(1.as-text, \"x\")` or `list(1, 2)`")
        .with_span(
            Span::new(Some(3), Some(5), Some("list(1, \"x\")".to_string()))
                .with_file("hello.meloc"),
        );
    let s = err.to_string();
    assert!(s.contains("error[type/mismatch]: expected number, found text"));
    assert!(s.contains("--> hello.meloc:3:5"));
    assert!(s.contains("note: type inferred from `list(1, \"x\")`"));
    assert!(s.contains("help: use `list(1.as-text, \"x\")` or `list(1, 2)`"));
    assert!(s.contains("list(1, \"x\")"));
}

#[test]
fn adding_note_help_span_to_existing_error() {
    let err = MelocDiagnostic::new(ErrorCode::InputMissing, "no value")
        .within("input 'answer'")
        .with_note("type is `assertion`, not optional")
        .with_help("pass `--input answer=yes` or `--input answer=no`");
    let s = err.to_string();
    assert!(s.contains("error[input/missing]: input 'answer': no value"));
    assert!(s.contains("note: type is `assertion`, not optional"));
    assert!(s.contains("help: pass `--input answer=yes` or `--input answer=no`"));
}
