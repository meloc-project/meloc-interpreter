use clap::{CommandFactory, FromArgMatches, Parser};
use meloc_core::{
    ErrorCode, ExecutionResult, MelocDiagnostic, Module, RuntimeValue, SPEC_VERSION,
    execute_module, parse_module_bytes, render_native_help, untested_cases,
};
use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;

const LONG_ABOUT: &str = r#"
Meloc executes self-contained modules: a `.meloc` document receives inputs and produces one output.
Only file execution is included in this simplified build. `static`, `inputs`, `derived`,
`output`, `selects`, `structures`, `rules`, `intention`, `tests`, type checking and deterministic
evaluation are supported.
"#;

const LIMITS: &str = "Limits: a formula builds lists of up to 1 000 000 items, including the nested ones, \
texts of up to 10 000 000 bytes, and numbers of up to about 300 000 decimal digits, \
written with up to 300 000 decimals, or 10 000 that repeat. \
A formula or a type has up to 100 levels, one inside another.";

const FILE_LONG_HELP: &str = r#"
Path to a `.meloc` module in NestedText format, with `doctype` as its first field.
The file must have the same name as the module.
"#;

const INPUT_LONG_HELP: &str = r#"
Provide a module input as NAME=VALUE. Repeat the option once per input.
VALUE is written as in Meloc, but it cannot be a formula: text needs quotes, number uses `5`/`-8.75`/`0.(3)`,
assertion uses `yes`/`no`, an option uses `select.option`, optional values may use `none`, lists use `list(...)`.
"#;

const UNTESTED_LONG_HELP: &str = r#"
Show the cases that no test of the module covers, instead of its output:
conditions and results that are never yes or never no, options without a test,
and limits that are never tested exactly. They are not errors, and some may be
impossible.
A case only counts as tested if the test checks a result that depends on it.
"#;

#[derive(Parser, Debug)]
#[command(
    name = "meloc",
    version,
    about = "Validate and execute Meloc modules.",
    long_about = LONG_ABOUT
)]
struct Cli {
    /// Path to a `.meloc` module file.
    #[arg(value_name = "FILE", long_help = FILE_LONG_HELP)]
    file: PathBuf,

    /// Input value in the form NAME=VALUE. Repeatable.
    #[arg(long = "input", value_name = "NAME=VALUE", long_help = INPUT_LONG_HELP)]
    inputs: Vec<String>,

    /// Show the cases that no test of the module covers, instead of its output.
    #[arg(long, conflicts_with = "inputs", long_help = UNTESTED_LONG_HELP)]
    untested: bool,
}

fn parse_provided_inputs(raw: &[String]) -> Result<BTreeMap<String, String>, String> {
    let mut map = BTreeMap::new();
    for entry in raw {
        let (name, value) = entry
            .split_once('=')
            .ok_or_else(|| format!("error: invalid input '{entry}': expected name=value"))?;
        if name.is_empty() {
            return Err(format!("error: invalid input '{entry}': empty name"));
        }
        if map.insert(name.to_string(), value.to_string()).is_some() {
            return Err(MelocDiagnostic::new(
                ErrorCode::InputRepeated,
                "it was provided more than once",
            )
            .within(&format!("input '{name}'"))
            .to_string());
        }
    }
    Ok(map)
}

fn print_result(result: &ExecutionResult) {
    if let Some(output) = &result.output {
        // A text output is rendered as plain text (no quotes, no escapes);
        // any other value is rendered as a Meloc literal.
        match output {
            RuntimeValue::Text(s) => println!("{}", s),
            _ => println!("{}", output.to_meloc()),
        }
    }
}

fn print_untested(module: &Module) {
    let cases = match untested_cases(module) {
        Ok(cases) => cases,
        Err(err) => fail(&err.to_string()),
    };
    if module.tests.is_empty() {
        println!("The module has no tests.");
        return;
    }
    match cases.len() {
        0 => println!("The tests cover every condition, option, limit, and answer."),
        1 => println!("1 untested case:\n"),
        count => println!("{count} untested cases:\n"),
    }
    for (index, case) in cases.iter().enumerate() {
        println!("{}. {case}", index + 1);
    }
}

fn run_file(path: &std::path::Path, raw_inputs: &[String], untested: bool) {
    let provided = match parse_provided_inputs(raw_inputs) {
        Ok(v) => v,
        Err(err) => fail(&err),
    };

    let source = match fs::read(path) {
        Ok(s) => s,
        Err(err) => fail(&format!(
            "error: '{}' cannot be read: {err}",
            path.display()
        )),
    };

    let module = match parse_module_bytes(&source) {
        Ok(m) => m,
        Err(err) => fail(&err.to_string()),
    };

    // The file name must be the module name and the extension (spec §2 and §4.2).
    let expected = format!("{}.meloc", module.name);
    if path.file_name().and_then(|name| name.to_str()) != Some(expected.as_str()) {
        fail(
            &MelocDiagnostic::new(
                ErrorCode::FormatFileNameMismatch,
                format!("the file must be named '{expected}', like the module"),
            )
            .within("module")
            .to_string(),
        );
    }

    if untested {
        return print_untested(&module);
    }
    match execute_module(&module, &provided) {
        Ok(result) => print_result(&result),
        Err(err) => fail(&err.to_string()),
    }
}

fn fail(message: &str) -> ! {
    eprintln!("{message}");
    std::process::exit(1);
}

fn main() {
    let mut command = Cli::command()
        .long_about(format!(
            "{LONG_ABOUT}\nSupported specification version: {SPEC_VERSION}.\n{LIMITS}"
        ))
        .after_help(render_native_help());
    let matches = command.get_matches_mut();
    let cli = Cli::from_arg_matches(&matches).expect("clap validated arguments");
    run_file(&cli.file, &cli.inputs, cli.untested);
}
