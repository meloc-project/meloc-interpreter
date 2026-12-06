# meloc-interpreter

The official Rust interpreter for the [Meloc](https://github.com/meloc-project/meloc) specification. It validates and executes self-contained declarative software modules.

MVP scope: a `.meloc` module receives inputs and produces one output. Immutable `static` properties are supported; `data`, `derived`, operations, actions, `selects` and mutation are not implemented yet.

## Build

```bash
cargo build
# optimized binary
cargo build --release
```

The CLI binary is `meloc` (`target/debug/meloc` or `target/release/meloc`).

## Usage

```bash
meloc [OPTIONS] [FILE]
```

The CLI has three modes:

- `meloc <FILE> [--input ...]` executes a `.meloc` module.
- `meloc -e "FORMULA"` (or `--eval`) evaluates one formula and prints it.
- `meloc` with no arguments starts an interactive REPL.

The REPL stores no variables: every line is evaluated in an empty context. Type `exit` or `quit` to leave it. `--input` is available only in file mode.

Run `meloc --help` for the full help, or `meloc -h` for a short summary. The native property/function reference at the end of `--help` is generated from the registry in `meloc-core/src/native.rs`.

### Arguments

- `<FILE>`: path to the `.meloc` module to execute, or `-` to read the module source from stdin. The document is parsed as NestedText and `doctype` must be its first field.
- `-e`, `--eval <FORMULA>`: evaluate a formula directly, without a module file.
- `--input <NAME=VALUE>`: provide a module input. Repeat the option once per input. Requires `<FILE>`.

Input values are parsed as **Meloc expressions**, not plain strings:

| Type | Valid CLI value | Notes |
|---|---|---|
| `text` | `"some text"` | Quotes are required. Escape them for the shell: `--input person=\"world\"`. A bare `person=world` is invalid because `world` is a property reference. |
| `number` | `5`, `-8.75`, `0.3...` | Integers, decimals and repeating decimals (`...` means the preceding digits repeat). Fractions such as `1/3` are not accepted. |
| `assertion` | `yes`, `no` | Only these two values. |
| optional | `none` | Only for optional types (`text?`, `number?`, `list(text)?`, ...). |
| `list` | `list(1, 2, 3)` | All items must have the same type. |

In a call, arguments may be positional or named (`--input` values are top-level inputs, not method calls), but named and positional arguments cannot be mixed inside a function call.

## Examples

```bash
# Text input: escape quotes so the shell passes them to Meloc.
meloc hello.meloc --input person=\"world\"

# Number and assertion inputs.
meloc hello.meloc --input favorite-number=4.50 --input flag=yes

# Optional input with absence.
meloc hello.meloc --input middle=none

# Repeating decimal: one third.
meloc hello.meloc --input ratio=0.3...

# Evaluate one formula directly.
meloc -e "2.divide(3)"
# 0.6...

# REPL: only formula evaluation. No arguments, no stored data.
meloc
meloc> 2.add(3)
5
meloc> exit
```

A minimal module:

```meloc
doctype: meloc@0.0.0/module
name: hello

output:
    type: text
    formula: "Hello, {person}!"

inputs:
    -
        name: person
        type: text?
        default-value: "world"
```

Run it with no inputs to get `"Hello, world!"`, or override `person`:

```bash
meloc hello.meloc --input person=\"Ada\"
# "Hello, Ada!"
```

## Output

The output is printed to stdout as a Meloc value:

- text: `"some text"`
- assertion: `yes` / `no`
- number: `5`, `-8.75`, `0.3...`
- presence: `none` / `some` (`some` cannot be a concrete output or default)
- list: `list(1, 2, 3)`

## Diagnostics and exit status

Success exits with code `0`. Errors are written to stderr and exit with code `1`. Diagnostic kinds:

- `Invalid module`
- `Missing input`
- `Unknown input`
- `Invalid input`
- `Type mismatch`
- `Nested text parse error`

IO errors are reported by the CLI, which reads files; the core is runtime-agnostic and only receives module source text.

Diagnostics may include `note`, `help` and source `span` information. NestedText errors already carry line and column; Meloc formula spans are still being added.

## Tests

```bash
cargo test
```

Tests cover reading, validation, type expressions, execution, native properties/functions, diagnostics, CLI behavior and `to_meloc` roundtrip.

## WebAssembly

Build the WASM bindings with:

```bash
cargo build -p meloc-wasm --target wasm32-unknown-unknown --release
```

The crate exposes:

- `parseModule(source: string): WasmModule`
- `evaluate(formula: string): string`
- `WasmModule.execute(inputs?: Record<string, string>): string`

Input values are Meloc expression strings, so text values need embedded quotes, e.g. `{ person: '"Ada"' }`.

## Project layout

- `crates/meloc-core`: parser, validation, execution engine and runtime values.
- `crates/meloc-cli`: console implementation (`meloc`).
- `crates/meloc-wasm`: WebAssembly bindings.
