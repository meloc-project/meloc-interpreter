use clap::{CommandFactory, FromArgMatches, Parser, Subcommand};
use meloc_core::{
    EvalContext, ExecutionResult, Module, StaticAccess, evaluate_formula,
    evaluate_formula_with_explain, execute_module, parse_module, render_native_help,
    validate_module,
};
use nested_text::Top;
use std::collections::BTreeMap;
use std::fs;
use std::io::{self, BufRead, Read, Write};
use std::path::PathBuf;

const LONG_ABOUT: &str = r#"
Meloc is a declarative module format: a module receives inputs and produces one output.
This interpreter has four modes: execute a .meloc file, run a batch of input cases,
evaluate one formula with -e, or start an interactive REPL with no arguments. The REPL
keeps no state: each line is evaluated in an empty context.

File execution pipeline:
  1. Parse the document as NestedText.
  2. Validate doctype, names, type expressions, input defaults, formulas and output.
  3. Resolve each declared input from --input values or its default value.
  4. Evaluate the output formula with exact rational arithmetic.
  5. Print the value in Meloc syntax.

The MVP supports inputs, immutable `static` properties and output. `data`, derived
properties, operations, actions, selects and mutation are not implemented yet.
"#;

const AFTER_LONG_HELP: &str = r#"
Examples:
  # Text input. The CLI parses the value as a Meloc expression, so escape
  # the quotes to make the shell pass them through.
  meloc hello.meloc --input person=\"world\"

  # Number and assertion inputs.
  meloc hello.meloc --input favorite-number=4.50 --input flag=yes

  # Optional input with absence.
  meloc hello.meloc --input middle=none

  # Repeating decimal, written with three ASCII dots.
  meloc hello.meloc --input ratio=0.3...

  # Run several input cases from a NestedText list of dictionaries.
  # cases.nt:
  #   -
  #       person: "Ada"
  #   -
  #       person: "Grace"
  meloc hello.meloc --batch cases.nt

  # Evaluate a formula directly, without a module file.
  meloc -e "2.divide(3)"
  # 0.3...

  # Start the REPL: no arguments, no stored variables.
  meloc
  meloc> 2.add(3)
  5
  meloc> exit

Input value rules:
  text        "some text"       quotes are required; bare words are property references
  number      5, -8.75, 0.3...  fractions such as 1/3 are not accepted
  assertion   yes or no
  none        none              only for optional types
  list        list(1, 2, 3)     all items must have the same type

Output and diagnostics:
  The output is printed to stdout in Meloc form: "text", yes/no, numbers,
  none/some, or list(...). Diagnostics go to stderr and exit with code 1.
  Core diagnostic kinds include Invalid module, Missing input, Unknown input,
  Invalid input, Type mismatch and Nested text parse error. IO errors are
  reported by the CLI, which is the component that reads files.

Notes:
  - `-e` and the REPL use an empty context: no properties and no stored variables.
  - Type `exit` or `quit` to leave the REPL; Ctrl-D also exits.
  - `--input` and `--batch` belong to file mode; they cannot be combined.
  - In batch mode, failing cases are reported and skipped; the exit code is 1 if any failed.
  - `some` is a presence value; it cannot be a concrete output or default value.
  - Repeating decimals use three dots: `0.3...` means one third.
  - `expr` is not needed because NestedText preserves text quoting.
  - Call arguments may be positional or named, but the two forms cannot be mixed.
"#;

const FILE_LONG_HELP: &str = r#"
Path to the .meloc module to execute. The file must contain a valid Meloc
module in NestedText format, with `doctype` as its first field. Use `-` to read
the module source from standard input; `--input` and `--batch` still work.
"#;

const INPUT_LONG_HELP: &str = r#"
Provide a module input as NAME=VALUE. Repeat the option once per input.

The VALUE part is parsed as a Meloc expression, not as a plain string. Therefore
text values need quotes: `--input person=\"world\"`. A bare `--input person=world`
is invalid because `world` would be read as a property reference.

Numbers accept integers, decimals and repeating decimals (`0.3...`). Assertions
accept only `yes` and `no`. Optional inputs may be set to `none`. Lists use
`list(...)` and all items must share one type.
"#;

const EVAL_LONG_HELP: &str = r#"
Evaluate one Meloc formula and print its value in Meloc syntax, without loading a module.
For example: `meloc -e "2.divide(3)"` prints `0.3...`.

The formula is evaluated in an empty context: property references and stored variables
are not available. This option cannot be combined with a module file or with --input.
"#;

const BATCH_LONG_HELP: &str = r#"
Path to a NestedText file containing a list of input dictionaries, one per case.
Each value is a Meloc expression string, so text values need embedded quotes:

  -
      person: "Ada"
      flag: yes
  -
      person: "Grace"
      flag: no

One result line is printed per case, in Meloc syntax. If a case fails, an error
is printed and the next case is still executed. The process exits with code 1
if any case failed. This option requires a module file and cannot be combined
with --input or --eval.
"#;

#[derive(Parser, Debug)]
#[command(
    name = "meloc",
    version,
    about = "Validate, execute and evaluate Meloc modules and formulas.",
    long_about = LONG_ABOUT,
    after_long_help = AFTER_LONG_HELP
)]
struct Cli {
    /// Subcommand: `meloc info FILE` or `meloc check FILE`.
    #[command(subcommand)]
    command: Option<Commands>,

    /// Path to a .meloc module file.
    #[arg(value_name = "FILE", long_help = FILE_LONG_HELP, conflicts_with = "formula")]
    file: Option<PathBuf>,

    /// Evaluate a formula directly (REPL if no arguments are given).
    #[arg(
        short = 'e',
        long = "eval",
        value_name = "FORMULA",
        long_help = EVAL_LONG_HELP,
        conflicts_with_all = ["file", "inputs"]
    )]
    formula: Option<String>,

    /// Run a batch of input cases from a NestedText file.
    #[arg(
        long = "batch",
        value_name = "FILE",
        long_help = BATCH_LONG_HELP,
        requires = "file",
        conflicts_with_all = ["formula", "inputs"]
    )]
    batch: Option<PathBuf>,

    /// Print an evaluation trace (formula, context, AST, result) in addition to output.
    #[arg(long = "explain")]
    explain: bool,

    /// Input value in the form NAME=VALUE. Repeatable.
    #[arg(
        long = "input",
        value_name = "NAME=VALUE",
        long_help = INPUT_LONG_HELP,
        requires = "file"
    )]
    inputs: Vec<String>,
}

/// Subcommands that inspect a module without executing it.
#[derive(Subcommand, Debug)]
enum Commands {
    /// Print read-only module metadata. Does not execute the module.
    Info {
        /// Path to a .meloc module file, or `-` for stdin.
        file: PathBuf,
    },

    /// Validate a module without executing it or printing output.
    Check {
        /// Path to a .meloc module file, or `-` for stdin.
        file: PathBuf,
    },

    /// Canonicalize NestedText without validating or executing a module.
    Fmt {
        /// Path to a `.meloc` file, or `-` for stdin.
        file: PathBuf,

        /// Rewrite the file in place instead of printing to stdout.
        #[arg(long = "write")]
        write: bool,
    },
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
        println!("{}", output.to_meloc());
    }
}

fn eval_once(source: &str, explain: bool) {
    let ctx = EvalContext::new(BTreeMap::new());
    if explain {
        match evaluate_formula_with_explain(source, &ctx) {
            Ok(evaluation) => {
                for line in &evaluation.trace {
                    println!("{line}");
                }
            }
            Err(err) => {
                eprintln!("error: {err}");
                std::process::exit(1);
            }
        }
    } else {
        match evaluate_formula(source, &ctx) {
            Ok(value) => println!("{}", value.to_meloc()),
            Err(err) => {
                eprintln!("error: {err}");
                std::process::exit(1);
            }
        }
    }
}

fn run_repl() {
    let stdin = io::stdin();
    let mut input = stdin.lock();
    let mut line = String::new();

    loop {
        print!("meloc> ");
        if io::stdout().flush().is_err() {
            return;
        }
        line.clear();
        match input.read_line(&mut line) {
            Ok(0) => {
                println!();
                break;
            }
            Ok(_) => {}
            Err(err) => {
                eprintln!("error: IO error: {err}");
                return;
            }
        }

        let source = line.trim();
        if source.is_empty() {
            continue;
        }
        if source == "exit" || source == "quit" {
            break;
        }

        let ctx = EvalContext::new(BTreeMap::new());
        match evaluate_formula(source, &ctx) {
            Ok(value) => println!("{}", value.to_meloc()),
            Err(err) => eprintln!("error: {err}"),
        }
    }
}

fn read_module_source(path: &std::path::Path) -> Result<String, String> {
    if path == std::path::Path::new("-") {
        let mut source = String::new();
        io::stdin()
            .read_to_string(&mut source)
            .map_err(|err| format!("IO error: {err}"))?;
        Ok(source)
    } else {
        fs::read_to_string(path).map_err(|err| format!("IO error: {err}"))
    }
}

fn load_validated_module(path: &std::path::Path) -> Result<Module, String> {
    let source = read_module_source(path)?;
    let module = parse_module(&source).map_err(|err| err.to_string())?;
    validate_module(&module).map_err(|err| err.to_string())?;
    Ok(module)
}

fn load_batch_cases(path: &std::path::Path) -> Result<Vec<BTreeMap<String, String>>, String> {
    let source = fs::read_to_string(path).map_err(|err| format!("IO error: {err}"))?;
    let value = nested_text::loads(&source, Top::List)
        .map_err(|err| err.to_string())?
        .ok_or_else(|| "Batch file must contain a list of input dictionaries".to_string())?;
    let items = value
        .as_list()
        .ok_or_else(|| "Batch file must contain a list of input dictionaries".to_string())?;

    let mut cases = Vec::new();
    for (index, item) in items.iter().enumerate() {
        let case_number = index + 1;
        let pairs = item
            .as_dict()
            .ok_or_else(|| format!("Case {case_number} must be a dictionary"))?;
        let mut case = BTreeMap::new();
        for (name, value) in pairs {
            let raw = value.as_str().ok_or_else(|| {
                format!("Case {case_number}: input '{name}' must be a text value")
            })?;
            case.insert(name.clone(), raw.to_string());
        }
        cases.push(case);
    }
    Ok(cases)
}

fn print_explain_file(
    module: &Module,
    result: &ExecutionResult,
    formula: Option<&str>,
    output_type: Option<&str>,
) {
    println!("module.name: {}", module.name);
    println!("module.doctype: {}", module.doctype);
    for (name, value) in &result.statics {
        println!("context.static.{name}: {}", value.to_meloc());
    }
    for (name, value) in &result.inputs {
        println!("context.input.{name}: {}", value.to_meloc());
    }
    if let (Some(formula), Some(output_type)) = (formula, output_type) {
        println!("output.type: {output_type}");
        println!("output.formula: {formula}");
    }
    if let Some(output) = &result.output {
        println!("result: {}", output.to_meloc());
    } else {
        println!("result: none");
    }
}

fn run_file(path: &std::path::Path, raw_inputs: &[String], explain: bool) {
    let provided = match parse_provided_inputs(raw_inputs) {
        Ok(v) => v,
        Err(err) => {
            eprintln!("error: {err}");
            std::process::exit(1);
        }
    };

    let module = match load_validated_module(path) {
        Ok(m) => m,
        Err(err) => {
            eprintln!("error: {err}");
            std::process::exit(1);
        }
    };

    match execute_module(&module, &provided) {
        Ok(result) => {
            if explain {
                let formula = module.output.as_ref().map(|o| o.formula.as_str());
                let output_type = module.output.as_ref().map(|o| o.type_expr.as_str());
                print_explain_file(&module, &result, formula, output_type);
            } else {
                print_result(&result);
            }
        }
        Err(err) => {
            eprintln!("error: {err}");
            std::process::exit(1);
        }
    }
}

fn run_batch(module_path: &std::path::Path, batch_path: &std::path::Path) {
    let module = match load_validated_module(module_path) {
        Ok(m) => m,
        Err(err) => {
            eprintln!("error: {err}");
            std::process::exit(1);
        }
    };

    let cases = match load_batch_cases(batch_path) {
        Ok(c) => c,
        Err(err) => {
            eprintln!("error: {err}");
            std::process::exit(1);
        }
    };

    let mut failed = false;
    for (index, case) in cases.iter().enumerate() {
        match execute_module(&module, case) {
            Ok(result) => {
                let output = result
                    .output
                    .map(|value| value.to_meloc())
                    .unwrap_or_else(|| "none".to_string());
                println!("{output}");
            }
            Err(err) => {
                eprintln!("case {}: {err}", index + 1);
                failed = true;
            }
        }
    }

    if failed {
        std::process::exit(1);
    }
}

fn run_info(path: &std::path::Path) {
    let module = match load_validated_module(path) {
        Ok(m) => m,
        Err(err) => {
            eprintln!("error: {err}");
            std::process::exit(1);
        }
    };

    println!("name: {}", module.name);
    println!("doctype: {}", module.doctype);
    println!("version: <unspecified>");
    let visible_statics: Vec<&meloc_core::Static> = module
        .statics
        .iter()
        .filter(|property| property.access != StaticAccess::Private)
        .collect();
    println!("statics.count: {}", visible_statics.len());
    for (index, property) in visible_statics.iter().enumerate() {
        println!("static.{index}.name: {}", property.name);
        println!("static.{index}.type: {}", property.type_expr);
        println!("static.{index}.access: {}", property.access.as_str());
        println!("static.{index}.value: {}", property.value);
    }
    println!("inputs.count: {}", module.inputs.len());
    for (index, input) in module.inputs.iter().enumerate() {
        println!("input.{index}.name: {}", input.name);
        println!("input.{index}.type: {}", input.type_expr);
        if let Some(default_value) = &input.default_value {
            println!("input.{index}.default-value: {default_value}");
        } else {
            println!("input.{index}.default-value: none");
        }
    }
    if let Some(output) = &module.output {
        println!("output.type: {}", output.type_expr);
        println!("output.formula: {}", output.formula);
    } else {
        println!("output: none");
    }
}

fn run_fmt(path: &std::path::Path, write: bool) {
    if write && path == std::path::Path::new("-") {
        eprintln!("error: cannot use --write when reading from stdin");
        std::process::exit(1);
    }

    let source = match read_module_source(path) {
        Ok(s) => s,
        Err(err) => {
            eprintln!("error: {err}");
            std::process::exit(1);
        }
    };

    let value = match nested_text::loads(&source, Top::Any) {
        Ok(Some(v)) => v,
        Ok(None) => {
            eprintln!("error: cannot format an empty document");
            std::process::exit(1);
        }
        Err(err) => {
            eprintln!("error: {err}");
            std::process::exit(1);
        }
    };

    let formatted = nested_text::dumps(&value, &nested_text::DumpOptions::default());

    if write {
        if let Err(err) = fs::write(path, formatted) {
            eprintln!("error: IO error: {err}");
            std::process::exit(1);
        }
    } else {
        print!("{formatted}");
    }
}

fn run_check(path: &std::path::Path) {
    match load_validated_module(path) {
        Ok(_) => {}
        Err(err) => {
            eprintln!("error: {err}");
            std::process::exit(1);
        }
    }
}

fn main() {
    // Keep the native reference generated from meloc-core instead of duplicating it here.
    let long_help = format!("{}\n\n{}", AFTER_LONG_HELP, render_native_help());
    let mut command = Cli::command().after_long_help(long_help);
    let matches = command.get_matches_mut();
    let cli = Cli::from_arg_matches(&matches).expect("clap validated arguments");

    if let Some(command) = cli.command {
        match command {
            Commands::Info { file } => run_info(&file),
            Commands::Check { file } => run_check(&file),
            Commands::Fmt { file, write } => run_fmt(&file, write),
        }
        return;
    }

    if let Some(formula) = cli.formula {
        eval_once(&formula, cli.explain);
    } else if let Some(path) = cli.file {
        if let Some(batch_path) = cli.batch {
            run_batch(&path, &batch_path);
        } else {
            run_file(&path, &cli.inputs, cli.explain);
        }
    } else {
        run_repl();
    }
}
