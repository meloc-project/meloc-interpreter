use clap::{CommandFactory, FromArgMatches, Parser};
use meloc_core::{ExecutionResult, RuntimeValue, execute_module, parse_module, render_native_help};
use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;

const LONG_ABOUT: &str = r#"
Meloc executes self-contained modules: a `.meloc` document receives inputs and produces one output.
Only file execution is included in this simplified build. `static`, `inputs`, `output`, `formula`,
type checking and deterministic evaluation are supported; `data`, `derived`, `operations`, `actions`,
`selects` and mutation are not implemented.
"#;

const FILE_LONG_HELP: &str = r#"
Path to a `.meloc` module in NestedText format, with `doctype` as its first field.
"#;

const INPUT_LONG_HELP: &str = r#"
Provide a module input as NAME=VALUE. Repeat the option once per input.
VALUE is a Meloc expression: text needs quotes, number uses `5`/`-8.75`/`0.3...`,
assertion uses `yes`/`no`, optional values may use `none`, lists use `list(...)`.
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
}

fn parse_provided_inputs(raw: &[String]) -> Result<BTreeMap<String, String>, String> {
    let mut map = BTreeMap::new();
    for entry in raw {
        let (name, value) = entry
            .split_once('=')
            .ok_or_else(|| format!("invalid input '{entry}': expected name=value"))?;
        if name.is_empty() {
            return Err(format!("invalid input '{entry}': empty name"));
        }
        map.insert(name.to_string(), value.to_string());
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

fn run_file(path: &std::path::Path, raw_inputs: &[String]) {
    let provided = match parse_provided_inputs(raw_inputs) {
        Ok(v) => v,
        Err(err) => fail(&err),
    };

    let source = match fs::read_to_string(path) {
        Ok(s) => s,
        Err(err) => fail(&format!("IO error: {err}")),
    };

    let module = match parse_module(&source) {
        Ok(m) => m,
        Err(err) => fail(&err.to_string()),
    };

    match execute_module(&module, &provided) {
        Ok(result) => print_result(&result),
        Err(err) => fail(&err.to_string()),
    }
}

fn fail(message: &str) -> ! {
    eprintln!("error: {message}");
    std::process::exit(1);
}

fn main() {
    let mut command = Cli::command().after_help(render_native_help());
    let matches = command.get_matches_mut();
    let cli = Cli::from_arg_matches(&matches).expect("clap validated arguments");
    run_file(&cli.file, &cli.inputs);
}
