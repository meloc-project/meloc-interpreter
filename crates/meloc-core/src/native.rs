//! Metadata for the native properties and functions supported by the MVP.
//!
//! This registry is the single source for generated CLI help. Runtime dispatch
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
const NONE: &str = "none";
const SOME: &str = "some";
const STRUCTURE: &str = "structure";

/// All natives currently implemented. Keep in sync with `formula.rs`.
pub const NATIVES: &[NativeDef] = &[
    // number: properties
    NativeDef {
        type_name: NUMBER,
        name: "absolute",
        kind: NativeKind::Property,
        signature: "number.absolute",
        summary: "Absolute value.",
        example: "(-8.75).absolute",
    },
    NativeDef {
        type_name: NUMBER,
        name: "round",
        kind: NativeKind::Property,
        signature: "number.round",
        summary: "Round to the nearest integer.",
        example: "8.75.round",
    },
    NativeDef {
        type_name: NUMBER,
        name: "round-down",
        kind: NativeKind::Property,
        signature: "number.round-down",
        summary: "Round toward negative infinity.",
        example: "8.75.round-down",
    },
    NativeDef {
        type_name: NUMBER,
        name: "round-up",
        kind: NativeKind::Property,
        signature: "number.round-up",
        summary: "Round toward positive infinity.",
        example: "8.75.round-up",
    },
    NativeDef {
        type_name: NUMBER,
        name: "as-text",
        kind: NativeKind::Property,
        signature: "number.as-text",
        summary: "Text form: terminating decimals, or canonical repeating form.",
        example: "1.divide(3).as-text",
    },
    NativeDef {
        type_name: NUMBER,
        name: "is-even",
        kind: NativeKind::Property,
        signature: "number.is-even",
        summary: "Assertion: the number is even.",
        example: "4.is-even",
    },
    NativeDef {
        type_name: NUMBER,
        name: "is-odd",
        kind: NativeKind::Property,
        signature: "number.is-odd",
        summary: "Assertion: the number is odd.",
        example: "3.is-odd",
    },
    // number: functions
    NativeDef {
        type_name: NUMBER,
        name: "add",
        kind: NativeKind::Function,
        signature: "number.add(number: number)",
        summary: "Addition.",
        example: "5.add(3)",
    },
    NativeDef {
        type_name: NUMBER,
        name: "subtract",
        kind: NativeKind::Function,
        signature: "number.subtract(number: number)",
        summary: "Subtraction.",
        example: "5.subtract(3)",
    },
    NativeDef {
        type_name: NUMBER,
        name: "multiply",
        kind: NativeKind::Function,
        signature: "number.multiply(number: number)",
        summary: "Multiplication.",
        example: "5.multiply(3)",
    },
    NativeDef {
        type_name: NUMBER,
        name: "divide",
        kind: NativeKind::Function,
        signature: "number.divide(by: number)",
        summary: "Exact rational division; error on division by zero.",
        example: "1.divide(3)",
    },
    NativeDef {
        type_name: NUMBER,
        name: "modulo",
        kind: NativeKind::Function,
        signature: "number.modulo(by: number)",
        summary: "Remainder of division.",
        example: "7.modulo(3)",
    },
    NativeDef {
        type_name: NUMBER,
        name: "root",
        kind: NativeKind::Function,
        signature: "number.root(degree: number)",
        summary: "Exact nth root; error for non-exact roots.",
        example: "9.root(2)",
    },
    NativeDef {
        type_name: NUMBER,
        name: "power",
        kind: NativeKind::Function,
        signature: "number.power(of: number)",
        summary: "Integer exponentiation.",
        example: "2.power(3)",
    },
    NativeDef {
        type_name: NUMBER,
        name: "round-to",
        kind: NativeKind::Function,
        signature: "number.round-to(decimal-places: number)",
        summary: "Round to a fixed number of decimal places.",
        example: "8.755.round-to(2)",
    },
    NativeDef {
        type_name: NUMBER,
        name: "clamp",
        kind: NativeKind::Function,
        signature: "number.clamp(min: number, max: number)",
        summary: "Limit a number to an inclusive range.",
        example: "5.clamp(1, 3)",
    },
    NativeDef {
        type_name: NUMBER,
        name: "with-thousand-separators",
        kind: NativeKind::Function,
        signature: "number.with-thousand-separators",
        summary: "Text form with ISO thousand separators (groups of three).",
        example: "4500000000.with-thousand-separators",
    },
    // text: properties
    NativeDef {
        type_name: TEXT,
        name: "count",
        kind: NativeKind::Property,
        signature: "text.count",
        summary: "Number of Unicode characters.",
        example: "\"hello\".count",
    },
    NativeDef {
        type_name: TEXT,
        name: "trimmed",
        kind: NativeKind::Property,
        signature: "text.trimmed",
        summary: "Text without leading/trailing whitespace.",
        example: "\" hi \".trimmed",
    },
    NativeDef {
        type_name: TEXT,
        name: "spaces-collapsed",
        kind: NativeKind::Property,
        signature: "text.spaces-collapsed",
        summary: "Every run of whitespace becomes one space.",
        example: "\"   hola    yo  \".spaces-collapsed",
    },
    NativeDef {
        type_name: TEXT,
        name: "as-list",
        kind: NativeKind::Property,
        signature: "text.as-list",
        summary: "List of one-character texts.",
        example: "\"hi\".as-list",
    },
    NativeDef {
        type_name: TEXT,
        name: "as-text",
        kind: NativeKind::Property,
        signature: "text.as-text",
        summary: "The text itself.",
        example: "\"hi\".as-text",
    },
    NativeDef {
        type_name: TEXT,
        name: "lowercase",
        kind: NativeKind::Property,
        signature: "text.lowercase",
        summary: "Lowercase copy.",
        example: "\"Hello\".lowercase",
    },
    NativeDef {
        type_name: TEXT,
        name: "uppercase",
        kind: NativeKind::Property,
        signature: "text.uppercase",
        summary: "Uppercase copy.",
        example: "\"Hello\".uppercase",
    },
    NativeDef {
        type_name: TEXT,
        name: "capitalized",
        kind: NativeKind::Property,
        signature: "text.capitalized",
        summary: "First letter uppercased; the rest unchanged.",
        example: "\"hola\".capitalized",
    },
    NativeDef {
        type_name: TEXT,
        name: "as-number",
        kind: NativeKind::Property,
        signature: "text.as-number",
        summary: "Number parsed from the text; error if invalid.",
        example: "\"8.75\".as-number",
    },
    NativeDef {
        type_name: TEXT,
        name: "as-assertion",
        kind: NativeKind::Property,
        signature: "text.as-assertion",
        summary: "Assertion from yes/no; error otherwise.",
        example: "\"yes\".as-assertion",
    },
    NativeDef {
        type_name: TEXT,
        name: "as-presence",
        kind: NativeKind::Property,
        signature: "text.as-presence",
        summary: "Presence value from none/some; error otherwise.",
        example: "\"some\".as-presence",
    },
    // text: functions
    NativeDef {
        type_name: TEXT,
        name: "contains",
        kind: NativeKind::Function,
        signature: "text.contains(text: text)",
        summary: "Assertion: contains the exact text.",
        example: "\"hello\".contains(\"ell\")",
    },
    NativeDef {
        type_name: TEXT,
        name: "ends-with",
        kind: NativeKind::Function,
        signature: "text.ends-with(text: text)",
        summary: "Assertion: ends with the exact text.",
        example: "\"hello\".ends-with(\"lo\")",
    },
    NativeDef {
        type_name: TEXT,
        name: "starts-with",
        kind: NativeKind::Function,
        signature: "text.starts-with(text: text)",
        summary: "Assertion: starts with the exact text.",
        example: "\"hello\".starts-with(\"he\")",
    },
    NativeDef {
        type_name: TEXT,
        name: "add",
        kind: NativeKind::Function,
        signature: "text.add(text: text)",
        summary: "Concatenate a text at the end.",
        example: "\"a\".add(\"b\")",
    },
    NativeDef {
        type_name: TEXT,
        name: "replace-first",
        kind: NativeKind::Function,
        signature: "text.replace-first(occurrence: text, replacement: text)",
        summary: "Alias for replace with count=1; replace only the first occurrence.",
        example: "\"hello\".replace-first(\"l\", \"L\")",
    },
    NativeDef {
        type_name: TEXT,
        name: "replace",
        kind: NativeKind::Function,
        signature: "text.replace(occurrence: text, replacement: text, count?)",
        summary: "Replace all occurrences, or at most count; count=1 replaces first.",
        example: "\"banana\".replace(\"a\", \"o\", count: 1)",
    },
    NativeDef {
        type_name: TEXT,
        name: "replace-all",
        kind: NativeKind::Function,
        signature: "text.replace-all(occurrence: text, replacement: text)",
        summary: "Alias for replace-all; replace every occurrence.",
        example: "\"banana\".replace-all(\"a\", \"o\")",
    },
    NativeDef {
        type_name: TEXT,
        name: "split",
        kind: NativeKind::Function,
        signature: "text.split(by: text)",
        summary: "List of texts split by a separator.",
        example: "\"a,b\".split(\",\")",
    },
    NativeDef {
        type_name: TEXT,
        name: "with-thousand-separators",
        kind: NativeKind::Function,
        signature: "text.with-thousand-separators",
        summary: "Parses the text as a number and formats it with ISO thousand separators.",
        example: "\"4500000000\".with-thousand-separators",
    },
    // list: properties
    NativeDef {
        type_name: LIST,
        name: "count",
        kind: NativeKind::Property,
        signature: "list.count",
        summary: "Number of items.",
        example: "list(1, 2).count",
    },
    NativeDef {
        type_name: LIST,
        name: "has-items",
        kind: NativeKind::Property,
        signature: "list.has-items",
        summary: "Assertion: the list is not empty.",
        example: "list(1).has-items",
    },
    NativeDef {
        type_name: LIST,
        name: "reverse",
        kind: NativeKind::Property,
        signature: "list.reverse",
        summary: "Copy with items in reverse order.",
        example: "list(1, 2).reverse",
    },
    NativeDef {
        type_name: LIST,
        name: "as-list",
        kind: NativeKind::Property,
        signature: "list.as-list",
        summary: "Copy of the list itself.",
        example: "list(1, 2).as-list",
    },
    NativeDef {
        type_name: LIST,
        name: "as-text",
        kind: NativeKind::Property,
        signature: "list.as-text",
        summary: "Alias for `.join-as-text(separator: \"\")`; items converted.",
        example: "list(1, 2).as-text",
    },
    // list: functions
    NativeDef {
        type_name: LIST,
        name: "get",
        kind: NativeKind::Function,
        signature: "list.get(index: number)",
        summary: "Item at a 1-based position.",
        example: "list(1, 2).get(1)",
    },
    NativeDef {
        type_name: LIST,
        name: "add",
        kind: NativeKind::Function,
        signature: "list.add(item: value)",
        summary: "Copy with an item appended; item type must match.",
        example: "list(1, 2).add(3)",
    },
    NativeDef {
        type_name: LIST,
        name: "set",
        kind: NativeKind::Function,
        signature: "list.set(index: number, value: value)",
        summary: "Copy with one item replaced; value type must match.",
        example: "list(1, 2).set(1, 9)",
    },
    NativeDef {
        type_name: LIST,
        name: "replace",
        kind: NativeKind::Function,
        signature: "list.replace(occurrence: value, replacement: value, count?)",
        summary: "Copy replacing all matches, or at most count; count=1 replaces first.",
        example: "list(1, 1, 2).replace(1, 9, count: 1)",
    },
    NativeDef {
        type_name: LIST,
        name: "replace-all",
        kind: NativeKind::Function,
        signature: "list.replace-all(occurrence: value, replacement: value)",
        summary: "Copy with every matching item replaced.",
        example: "list(1, 1, 2).replace-all(1, 9)",
    },
    NativeDef {
        type_name: LIST,
        name: "filter",
        kind: NativeKind::Function,
        signature: "list.filter(it expression)",
        summary: "Keep items whose it-expression yields yes.",
        example: "list(1, 2).filter(it.is-even)",
    },
    NativeDef {
        type_name: LIST,
        name: "transform",
        kind: NativeKind::Function,
        signature: "list.transform(it expression)",
        summary: "Build a new list by evaluating the it-expression.",
        example: "list(1, 2).transform(it.as-text)",
    },
    NativeDef {
        type_name: LIST,
        name: "every",
        kind: NativeKind::Function,
        signature: "list.every(it expression)",
        summary: "Assertion: every item satisfies the it-expression.",
        example: "list(1, 2).every(it = some)",
    },
    NativeDef {
        type_name: LIST,
        name: "sum",
        kind: NativeKind::Property,
        signature: "list.sum",
        summary: "Total sum of all items; all items must be numbers.",
        example: "list(1, 2, 3).sum",
    },
    NativeDef {
        type_name: LIST,
        name: "join-as-text",
        kind: NativeKind::Function,
        signature: "list.join-as-text(separator: text)",
        summary: "Join items with a separator, converting non-text items.",
        example: "list(1, 2).join-as-text(\", \")",
    },
    NativeDef {
        type_name: LIST,
        name: "join",
        kind: NativeKind::Function,
        signature: "list.join(list: list)",
        summary: "Concatenate two lists.",
        example: "list(1).join(list(2))",
    },
    NativeDef {
        type_name: LIST,
        name: "fill",
        kind: NativeKind::Function,
        signature: "list.fill(value: value, count: number)",
        summary: "New list containing value repeated count times.",
        example: "list().fill(\"x\", 2)",
    },
    // assertion / presence values
    NativeDef {
        type_name: ASSERTION,
        name: "as-text",
        kind: NativeKind::Property,
        signature: "assertion.as-text",
        summary: "Text form: yes or no.",
        example: "yes.as-text",
    },
    NativeDef {
        type_name: NONE,
        name: "as-text",
        kind: NativeKind::Property,
        signature: "none.as-text",
        summary: "Text form: none.",
        example: "none.as-text",
    },
    NativeDef {
        type_name: SOME,
        name: "as-text",
        kind: NativeKind::Property,
        signature: "some.as-text",
        summary: "Text form: some.",
        example: "some.as-text",
    },
    NativeDef {
        type_name: STRUCTURE,
        name: "values",
        kind: NativeKind::Property,
        signature: "structure.values",
        summary: "List of all property values in declaration order.",
        example: "person.values",
    },
];

/// Render the full native reference used by `meloc --help`.
pub fn render_native_help() -> String {
    let mut out = String::from("Native reference (generated from meloc-core):\n");
    for type_name in [NUMBER, TEXT, LIST, ASSERTION, NONE, SOME, STRUCTURE] {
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
