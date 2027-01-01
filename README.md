# meloc-interpreter

Rust interpreter for Meloc modules. It supports version 0.1.0 of the specification. MVP scope: immutable `static`, `inputs`, `derived`, `output`, `selects`, `structures`, `rules`, `intention`, `tests`, formula evaluation, type checking, and deterministic values (`assertion`, `number`, `text`, `list`, `none/some`). `data`, operations, actions, mutation, REPL/eval/batch, `info/check/fmt`, `--explain`, and external publishing are left to separate branches or future work.

## Build

```bash
cargo build
# or
cargo build --release
```

## Usage

```bash
meloc FILE.meloc [--input name=value]...
```

The module source is NestedText, `doctype` must come first, and the file must have the same name as the module: `hello.meloc` for `name: hello`. Input values are Meloc expressions: `"text"`, `5`, `-8.75`, `0.(3)`, `yes`, `no`, `none`, `list(1, 2, 3)`. Output prints in Meloc syntax.

Example:

```meloc
doctype: meloc@0.1.0/module
name: hello
output:
    type: text
    formula: if person = some then "Hello, {person}!" else "Hello, world!"
inputs:
    -
        name: person
        type: text?
```

```bash
meloc hello.meloc
meloc hello.meloc --input person=\"Ada\"
```

A module can include tests, which are run before every execution. If one of them does not pass, the module is not executed:

```meloc
tests:
    -
        intention: A person is greeted by name.
        inputs:
            person: "Ada"
        expected-output: "Hello, Ada!"
```

To know how far the tests go, ask for the cases that none of them covers. They are not errors:

```bash
meloc hello.meloc --untested
```

```text
1 untested case:

1. output: 'person = some' is never no
```

## Web browsers

`crates/meloc-web` is the interpreter compiled to WebAssembly. It needs the `wasm32-unknown-unknown` target of Rust:

```bash
cargo build --release --target wasm32-unknown-unknown -p meloc-web
```

The page reserves memory for a request with `reserve`, executes it with `run`, and frees the answer with `release`. The request and the answer are described in [`lib.rs`](crates/meloc-web/src/lib.rs).

## Tests of the interpreter

```bash
cargo test
```

The examples of the specification can also be run, if its repository is next to this one:

```bash
cargo build
python3 scripts/check_spec_examples.py ../meloc/spec/index.md
```

An example that is only a part of a module needs a template in that script. GitHub runs both checks on every change.
