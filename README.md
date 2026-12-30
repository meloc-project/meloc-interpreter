# meloc-interpreter

Rust interpreter for Meloc modules. It supports version 0.1.0 of the specification. MVP scope: immutable `static`, `inputs`, `derived`, `output`, `structures`, `rules`, formula evaluation, type checking, and deterministic values (`assertion`, `number`, `text`, `list`, `none/some`). `data`, operations, actions, `selects`, mutation, REPL/eval/batch, `info/check/fmt`, `--explain`, WASM, and external publishing are left to separate branches or future work.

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

The module source is NestedText, `doctype` must come first, and the file must have the same name as the module: `hello.meloc` for `name: hello`. Input values are Meloc expressions: `"text"`, `5`, `-8.75`, `0.3...`, `yes`, `no`, `none`, `list(1, 2, 3)`. Output prints in Meloc syntax.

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

Tests:

```bash
cargo test
```
