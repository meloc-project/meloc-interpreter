//! Metadata for the native properties and functions supported by the MVP.
//!
//! This registry is the single source for generated CLI help and for the static
//! type checker, which reads the types from each `signature`. Runtime dispatch
//! lives in `formula.rs`; `native_metadata_test.rs` checks that every documented
//! entry exists there.

/// Whether the native is written with or without parentheses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NativeKind {
    Property,
    Function,
}

impl NativeKind {
    pub fn label(self) -> &'static str {
        match self {
            NativeKind::Property => "property",
            NativeKind::Function => "function",
        }
    }
}

/// Documentation for one native property or function.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NativeDef {
    pub type_name: &'static str,
    pub name: &'static str,
    pub kind: NativeKind,
    pub signature: &'static str,
    pub summary: &'static str,
    pub example: &'static str,
}

const NUMBER: &str = "number";
const TEXT: &str = "text";
const LIST: &str = "list";
const ASSERTION: &str = "assertion";
pub(crate) const SELECT: &str = "select";
pub(crate) const STRUCTURE: &str = "structure";
pub(crate) const CONSTRUCTOR: &str = "constructor";

/// All natives currently implemented. Keep in sync with `formula.rs`.
pub const NATIVES: &[NativeDef] = &[
    // number: properties
    NativeDef {
        type_name: NUMBER,
        name: "absolute",
        kind: NativeKind::Property,
        signature: "number.absolute → number",
        summary: "Absolute value.",
        example: "(-8.75).absolute",
    },
    NativeDef {
        type_name: NUMBER,
        name: "round",
        kind: NativeKind::Property,
        signature: "number.round → number",
        summary: "Round to the nearest integer; ties move away from zero.",
        example: "8.75.round",
    },
    NativeDef {
        type_name: NUMBER,
        name: "round-down",
        kind: NativeKind::Property,
        signature: "number.round-down → number",
        summary: "Round toward negative infinity.",
        example: "8.75.round-down",
    },
    NativeDef {
        type_name: NUMBER,
        name: "round-up",
        kind: NativeKind::Property,
        signature: "number.round-up → number",
        summary: "Round toward positive infinity.",
        example: "8.75.round-up",
    },
    NativeDef {
        type_name: NUMBER,
        name: "as-text",
        kind: NativeKind::Property,
        signature: "number.as-text → text",
        summary: "Text form: terminating decimals, or canonical repeating form.",
        example: "1.divide(3).as-text",
    },
    NativeDef {
        type_name: NUMBER,
        name: "is-even",
        kind: NativeKind::Property,
        signature: "number.is-even → assertion",
        summary: "Assertion: the number is even.",
        example: "4.is-even",
    },
    NativeDef {
        type_name: NUMBER,
        name: "is-odd",
        kind: NativeKind::Property,
        signature: "number.is-odd → assertion",
        summary: "Assertion: the number is odd.",
        example: "3.is-odd",
    },
    // number: functions
    NativeDef {
        type_name: NUMBER,
        name: "add",
        kind: NativeKind::Function,
        signature: "number.add(number: number) → number",
        summary: "Addition.",
        example: "5.add(3)",
    },
    NativeDef {
        type_name: NUMBER,
        name: "subtract",
        kind: NativeKind::Function,
        signature: "number.subtract(number: number) → number",
        summary: "Subtraction.",
        example: "5.subtract(3)",
    },
    NativeDef {
        type_name: NUMBER,
        name: "multiply",
        kind: NativeKind::Function,
        signature: "number.multiply(number: number) → number",
        summary: "Multiplication.",
        example: "5.multiply(3)",
    },
    NativeDef {
        type_name: NUMBER,
        name: "divide",
        kind: NativeKind::Function,
        signature: "number.divide(by: number) → number",
        summary: "Exact rational division; error on division by zero.",
        example: "1.divide(3)",
    },
    NativeDef {
        type_name: NUMBER,
        name: "modulo",
        kind: NativeKind::Function,
        signature: "number.modulo(by: number) → number",
        summary: "Remainder of division, with the sign of the divisor.",
        example: "7.modulo(3)",
    },
    NativeDef {
        type_name: NUMBER,
        name: "root",
        kind: NativeKind::Function,
        signature: "number.root(degree: number) → number",
        summary: "Exact nth root; error for non-exact roots.",
        example: "9.root(2)",
    },
    NativeDef {
        type_name: NUMBER,
        name: "power",
        kind: NativeKind::Function,
        signature: "number.power(of: number) → number",
        summary: "Integer exponentiation.",
        example: "2.power(3)",
    },
    NativeDef {
        type_name: NUMBER,
        name: "round-to",
        kind: NativeKind::Function,
        signature: "number.round-to(decimal-places: number) → number",
        summary: "Round to a fixed number of decimal places.",
        example: "8.755.round-to(2)",
    },
    NativeDef {
        type_name: NUMBER,
        name: "clamp",
        kind: NativeKind::Function,
        signature: "number.clamp(min: number, max: number) → number",
        summary: "Limit a number to an inclusive range.",
        example: "5.clamp(1, 3)",
    },
    NativeDef {
        type_name: NUMBER,
        name: "with-thousand-separators",
        kind: NativeKind::Property,
        signature: "number.with-thousand-separators → text",
        summary: "Text form with ISO thousand separators (groups of three).",
        example: "4500000000.with-thousand-separators",
    },
    // text: properties
    NativeDef {
        type_name: TEXT,
        name: "count",
        kind: NativeKind::Property,
        signature: "text.count → number",
        summary: "Number of characters, as a person sees them.",
        example: "\"hello\".count",
    },
    NativeDef {
        type_name: TEXT,
        name: "trimmed",
        kind: NativeKind::Property,
        signature: "text.trimmed → text?",
        summary: "Text without leading/trailing whitespace.",
        example: "\" hi \".trimmed",
    },
    NativeDef {
        type_name: TEXT,
        name: "spaces-collapsed",
        kind: NativeKind::Property,
        signature: "text.spaces-collapsed → text",
        summary: "Every run of whitespace becomes one space.",
        example: "\"   hola    yo  \".spaces-collapsed",
    },
    NativeDef {
        type_name: TEXT,
        name: "as-list",
        kind: NativeKind::Property,
        signature: "text.as-list → list(text)",
        summary: "List of one-character texts.",
        example: "\"hi\".as-list",
    },
    NativeDef {
        type_name: TEXT,
        name: "as-text",
        kind: NativeKind::Property,
        signature: "text.as-text → text",
        summary: "The text itself.",
        example: "\"hi\".as-text",
    },
    NativeDef {
        type_name: TEXT,
        name: "lowercase",
        kind: NativeKind::Property,
        signature: "text.lowercase → text",
        summary: "Lowercase copy.",
        example: "\"Hello\".lowercase",
    },
    NativeDef {
        type_name: TEXT,
        name: "uppercase",
        kind: NativeKind::Property,
        signature: "text.uppercase → text",
        summary: "Uppercase copy.",
        example: "\"Hello\".uppercase",
    },
    NativeDef {
        type_name: TEXT,
        name: "capitalized",
        kind: NativeKind::Property,
        signature: "text.capitalized → text",
        summary: "First letter uppercased; the rest unchanged.",
        example: "\"hola\".capitalized",
    },
    NativeDef {
        type_name: TEXT,
        name: "as-number",
        kind: NativeKind::Property,
        signature: "text.as-number → number",
        summary: "Number parsed from the text; error if invalid.",
        example: "\"8.75\".as-number",
    },
    NativeDef {
        type_name: TEXT,
        name: "as-assertion",
        kind: NativeKind::Property,
        signature: "text.as-assertion → assertion",
        summary: "Assertion from yes/no; error otherwise.",
        example: "\"yes\".as-assertion",
    },
    // text: functions
    NativeDef {
        type_name: TEXT,
        name: "contains",
        kind: NativeKind::Function,
        signature: "text.contains(text: text) → assertion",
        summary: "Assertion: contains the exact text.",
        example: "\"hello\".contains(\"ell\")",
    },
    NativeDef {
        type_name: TEXT,
        name: "ends-with",
        kind: NativeKind::Function,
        signature: "text.ends-with(text: text) → assertion",
        summary: "Assertion: ends with the exact text.",
        example: "\"hello\".ends-with(\"lo\")",
    },
    NativeDef {
        type_name: TEXT,
        name: "starts-with",
        kind: NativeKind::Function,
        signature: "text.starts-with(text: text) → assertion",
        summary: "Assertion: starts with the exact text.",
        example: "\"hello\".starts-with(\"he\")",
    },
    NativeDef {
        type_name: TEXT,
        name: "add",
        kind: NativeKind::Function,
        signature: "text.add(text: text) → text",
        summary: "Concatenate a text at the end.",
        example: "\"a\".add(\"b\")",
    },
    NativeDef {
        type_name: TEXT,
        name: "replace-first",
        kind: NativeKind::Function,
        signature: "text.replace-first(occurrence: text, replacement: text?) → text?",
        summary: "Alias for replace with count: 1; replace only the first occurrence.",
        example: "\"hello\".replace-first(\"l\", \"L\")",
    },
    NativeDef {
        type_name: TEXT,
        name: "replace",
        kind: NativeKind::Function,
        signature: "text.replace(occurrence: text, replacement: text?, count: number?) → text?",
        summary: "Replace all occurrences, or at most count; count: 1 replaces first.",
        example: "\"banana\".replace(\"a\", \"o\", count: 1)",
    },
    NativeDef {
        type_name: TEXT,
        name: "replace-all",
        kind: NativeKind::Function,
        signature: "text.replace-all(occurrence: text, replacement: text?) → text?",
        summary: "Alias for replace-all; replace every occurrence.",
        example: "\"banana\".replace-all(\"a\", \"o\")",
    },
    NativeDef {
        type_name: TEXT,
        name: "split",
        kind: NativeKind::Function,
        signature: "text.split(by: text) → list(text?)",
        summary: "List of texts split by a separator.",
        example: "\"a,b\".split(\",\")",
    },
    // list: properties
    NativeDef {
        type_name: LIST,
        name: "count",
        kind: NativeKind::Property,
        signature: "list.count → number",
        summary: "Number of items.",
        example: "list(1, 2).count",
    },
    NativeDef {
        type_name: LIST,
        name: "reverse",
        kind: NativeKind::Property,
        signature: "list.reverse → list(T)",
        summary: "Copy with items in reverse order.",
        example: "list(1, 2).reverse",
    },
    NativeDef {
        type_name: LIST,
        name: "as-list",
        kind: NativeKind::Property,
        signature: "list.as-list → list(T)",
        summary: "Copy of the list itself.",
        example: "list(1, 2).as-list",
    },
    NativeDef {
        type_name: LIST,
        name: "as-text",
        kind: NativeKind::Property,
        signature: "list.as-text → text",
        summary: "Alias for `.join-as-text(separator: \"\")`; items converted.",
        example: "list(1, 2).as-text",
    },
    // list: functions
    NativeDef {
        type_name: LIST,
        name: "get",
        kind: NativeKind::Function,
        signature: "list.get(index: number) → T",
        summary: "Item at a 1-based position.",
        example: "list(1, 2).get(1)",
    },
    NativeDef {
        type_name: LIST,
        name: "add",
        kind: NativeKind::Function,
        signature: "list.add(item: T) → list(T)",
        summary: "Copy with an item appended; item type must match.",
        example: "list(1, 2).add(3)",
    },
    NativeDef {
        type_name: LIST,
        name: "set",
        kind: NativeKind::Function,
        signature: "list.set(index: number, value: T) → list(T)",
        summary: "Copy with one item replaced; value type must match.",
        example: "list(1, 2).set(1, 9)",
    },
    NativeDef {
        type_name: LIST,
        name: "replace",
        kind: NativeKind::Function,
        signature: "list.replace(occurrence: T, replacement: T, count: number?) → list(T)",
        summary: "Copy replacing all matches, or at most count; count: 1 replaces first.",
        example: "list(1, 1, 2).replace(1, 9, count: 1)",
    },
    NativeDef {
        type_name: LIST,
        name: "replace-all",
        kind: NativeKind::Function,
        signature: "list.replace-all(occurrence: T, replacement: T) → list(T)",
        summary: "Copy with every matching item replaced.",
        example: "list(1, 1, 2).replace-all(1, 9)",
    },
    NativeDef {
        type_name: LIST,
        name: "filter",
        kind: NativeKind::Function,
        signature: "list.filter(it expression) → list(T)?",
        summary: "Keep items whose it-expression yields yes.",
        example: "list(1, 2).filter(it.is-even)",
    },
    NativeDef {
        type_name: LIST,
        name: "transform",
        kind: NativeKind::Function,
        signature: "list.transform(it expression) → list(U)",
        summary: "Build a new list by evaluating the it-expression.",
        example: "list(1, 2).transform(it.as-text)",
    },
    NativeDef {
        type_name: LIST,
        name: "every",
        kind: NativeKind::Function,
        signature: "list.every(it expression) → assertion",
        summary: "Assertion: every item satisfies the it-expression.",
        example: "list(1, 2).every(it = some)",
    },
    NativeDef {
        type_name: LIST,
        name: "sum",
        kind: NativeKind::Property,
        signature: "list.sum → number",
        summary: "Total sum of all items; all items must be numbers.",
        example: "list(1, 2, 3).sum",
    },
    NativeDef {
        type_name: LIST,
        name: "join-as-text",
        kind: NativeKind::Function,
        signature: "list.join-as-text(separator: text) → text",
        summary: "Join items with a separator, converting non-text items.",
        example: "list(1, 2).join-as-text(\", \")",
    },
    NativeDef {
        type_name: LIST,
        name: "join",
        kind: NativeKind::Function,
        signature: "list.join(list: list(T)) → list(T)",
        summary: "Concatenate two lists.",
        example: "list(1).join(list(2))",
    },
    NativeDef {
        type_name: LIST,
        name: "count-filtered",
        kind: NativeKind::Function,
        signature: "list.count-filtered(it expression) → number",
        summary: "Number of items whose it-expression yields yes; 0 when none does.",
        example: "list(1, 2).count-filtered(it.is-even)",
    },
    NativeDef {
        type_name: LIST,
        name: "highest",
        kind: NativeKind::Property,
        signature: "list.highest → number",
        summary: "Highest item; all items must be numbers.",
        example: "list(3, 9, 2).highest",
    },
    NativeDef {
        type_name: LIST,
        name: "lowest",
        kind: NativeKind::Property,
        signature: "list.lowest → number",
        summary: "Lowest item; all items must be numbers.",
        example: "list(3, 9, 2).lowest",
    },
    NativeDef {
        type_name: LIST,
        name: "contains",
        kind: NativeKind::Function,
        signature: "list.contains(item: T) → assertion",
        summary: "Assertion: some item equals the given one.",
        example: "list(1, 2).contains(2)",
    },
    NativeDef {
        type_name: LIST,
        name: "sort-ascending",
        kind: NativeKind::Function,
        signature: "list.sort-ascending(it expression) → list(T)",
        summary: "Copy sorted by a number, lowest first; ties keep their order.",
        example: "list(3, 9, 2).sort-ascending(it)",
    },
    NativeDef {
        type_name: LIST,
        name: "sort-descending",
        kind: NativeKind::Function,
        signature: "list.sort-descending(it expression) → list(T)",
        summary: "Copy sorted by a number, highest first; ties keep their order.",
        example: "list(3, 9, 2).sort-descending(it)",
    },
    NativeDef {
        type_name: LIST,
        name: "accumulate",
        kind: NativeKind::Function,
        signature: "list.accumulate(start: U, step: it expression) → U",
        summary: "Result of updating a value, called accumulated, once per item.",
        example: "list(2, 3).accumulate(1, accumulated.multiply(it))",
    },
    // constructors
    NativeDef {
        type_name: CONSTRUCTOR,
        name: "repeated-list",
        kind: NativeKind::Function,
        signature: "repeated-list(value: T, count: number) → list(T)",
        summary: "List with the same value repeated; count must be 1 or more.",
        example: "repeated-list(none, 9)",
    },
    // assertion
    NativeDef {
        type_name: ASSERTION,
        name: "as-text",
        kind: NativeKind::Property,
        signature: "assertion.as-text → text",
        summary: "Text form: yes or no.",
        example: "yes.as-text",
    },
    NativeDef {
        type_name: SELECT,
        name: "as-text",
        kind: NativeKind::Property,
        signature: "select.as-text → text",
        summary: "Name of the option as text.",
        example: "player.x.as-text",
    },
    NativeDef {
        type_name: STRUCTURE,
        name: "values",
        kind: NativeKind::Property,
        signature: "structure.values → list(T)",
        summary: "List of all property values in declaration order.",
        example: "person.values",
    },
];

/// Render the full native reference used by `meloc --help`.
pub fn render_native_help() -> String {
    let mut out = String::from("Native reference (generated from meloc-core):\n");
    for type_name in [
        NUMBER,
        TEXT,
        LIST,
        ASSERTION,
        SELECT,
        STRUCTURE,
        CONSTRUCTOR,
    ] {
        let defs: Vec<&NativeDef> = NATIVES
            .iter()
            .filter(|d| d.type_name == type_name)
            .collect();
        if defs.is_empty() {
            continue;
        }
        out.push_str(&format!("\n[{type_name}]\n"));
        for def in defs {
            out.push_str(&format!(
                "  {:<10} {}\n      {}\n      e.g. {}\n",
                def.kind.label(),
                def.signature,
                def.summary,
                def.example
            ));
        }
    }
    out
}
