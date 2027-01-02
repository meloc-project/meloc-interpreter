#!/usr/bin/env python3
"""Runs the examples of the Meloc specification and checks their results.

    python3 scripts/check_spec_examples.py PATH/TO/spec/index.md

Many examples are only a part of a module. TEMPLATES completes them, usually
with tests written in Meloc, so that the interpreter itself checks the result.
To add an example that cannot run alone, add a template for it.
"""

import argparse
import re
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent

# A text that only appears in one example, and the module that contains it.
# `<example>` is replaced with the example, with the same indentation.
TEMPLATES = {
    "circle: Circle ⭕": """
<example>
output:
  type: assertion
  formula: symbol.cross = symbol.circle
tests:
  -
    expected-output: no
""",
    "name: birth-year": """
<example>
output:
  type: number
  formula: birth-year
tests:
  -
    inputs:
      birth-year: 1990
    expected-output: 1990
""",
    "name: person\n    type: text?": """
<example>
output:
  type: assertion
  formula: person = some
tests:
  -
    expected-output: no
""",
    "name: greeted": """
inputs:
  -
    name: person
    type: text?
<example>
tests:
  -
    expected-derived:
      greeted: "world"
  -
    inputs:
      person: "Ada"
    expected-derived:
      greeted: "Ada"
""",
    "Your order is ready": """
inputs:
  -
    name: name
    type: text
output:
  type: text
  <example>
tests:
  -
    inputs:
      name: "Ada"
    expected-output: "Dear Ada,\\n\\nYour order is ready:\\n  - 1 lamp"
""",
    "name: fruit-count": """
static:
  -
    name: fruits
    type: list(text)
    value: list("a", "b")
<example>
tests:
  -
    expected-derived:
      fruit-count: 2
""",
    "result-by-option:": """
selects:
  -
    name: customer
    options:
      - regular
      - member
inputs:
  -
    name: kind
    type: customer?
<example>
tests:
  -
    expected-derived:
      discount: 0
  -
    inputs:
      kind: customer.member
    expected-derived:
      discount: 0.05
""",
    "intention: Orders over 100 €": """
inputs:
  -
    name: total
    type: number
<example>
tests:
  -
    inputs:
      total: 200
    expected-derived:
      discount: 20
""",
    "intention: An order of exactly 100 €": """
inputs:
  -
    name: total
    type: number
derived:
  -
    name: discount
    type: number
    formula: if total > 100 then total.multiply(0.1) else 0
output:
  type: number
  formula: total.subtract(discount)
<example>
""",
    "name: position": """
<example>
output:
  type: number
  formula: position
tests:
  -
    inputs:
      position: 9
    expected-output: 9
""",
    "name: quantity": """
inputs:
  -
    name: code
    type: text
<example>
tests:
  -
    inputs:
      code: "12"
    expected-derived:
      message: "Twice is 24"
  -
    inputs:
      code: "a"
    expected-derived:
      message: "Write a number"
""",
    "name: rejection": """
<example>
tests:
  -
    inputs:
      weight: 31
    expected-output: quote(price: none, problem: rejection.too-heavy)
  -
    inputs:
      weight: 0
    expected-output: quote(problem: rejection.no-weight)
  -
    inputs:
      weight: 30
    expected-output: quote(price: 12)
  -
    inputs:
      weight: 10
    expected-output: quote(price: 5)
""",
    "outer-it.code": """
structures:
  -
    name: product
    properties:
      -
        name: code
        type: text
static:
  -
    name: cart
    type: list(product)
    value: list(product(code: "a"), product(code: "b"))
  -
    name: prices
    type: list(product)
    value: list(product(code: "a"), product(code: "a"))
output:
  type: list(number)
  <example>
tests:
  -
    expected-output: list(2, 0)
""",
    "payments.accumulate(": """
static:
  -
    name: debt
    type: number
    value: 100
inputs:
  -
    name: payments
    type: list(number)
output:
  type: number
  <example>
tests:
  -
    inputs:
      payments: list(60, 70)
    expected-output: 0
  -
    inputs:
      payments: list(60, 10)
    expected-output: 30
""",
    "then name.count else 0": """
inputs:
  -
    name: name
    type: text?
output:
  type: number
  <example>
tests:
  -
    inputs:
      name: "Ada"
    expected-output: 3
  -
    expected-output: 0
""",
    "if it.note = some": """
structures:
  -
    name: item
    properties:
      -
        name: name
        type: text
      -
        name: note
        type: text?
static:
  -
    name: items
    type: list(item)
    value: list(item(name: "a", note: "x"), item(name: "b"))
output:
  type: list(text)
  <example>
tests:
  -
    expected-output: list("a (x)", "b")
""",
    "requested > limit": """
inputs:
  -
    name: limit
    type: number?
  -
    name: requested
    type: number
output:
  type: text
  <example>
tests:
  -
    inputs:
      limit: 3
      requested: 5
    expected-output: "Too many"
  -
    inputs:
      requested: 5
    expected-output: "Allowed"
""",
    "name: known-names": """
inputs:
  -
    name: names
    type: list(text?)
<example>
tests:
  -
    inputs:
      names: list("Ada", none)
    expected-derived:
      known-names: list("Ada")
      lengths: list(3)
  -
    inputs:
      names: list(none)
    expected-derived:
      lengths: none
""",
    "name: clean-name": """
inputs:
  -
    name: name
    type: text?
<example>
tests:
  -
    inputs:
      name: " Ada "
    expected-output: "Hello, Ada!"
  -
    inputs:
      name: "  "
    expected-output: "Hello!"
""",
    "income.subtract(total-expenses)": """
inputs:
  -
    name: income
    type: number
  -
    name: total-expenses
    type: number
<example>
tests:
  -
    inputs:
      income: 5
      total-expenses: 2
    expected-derived:
      balance: 3
""",
}

# Formulas that the text of the specification mentions, and their result.
RESULTS = {
    "symbol.cross.as-text": '"cross"',
    "0.(33)": "0.(3)",
    "0.(9)": "1",
    "0.0(9)": "0.1",
    "(-7).modulo(3)": "2",
    "0.power(0)": "1",
    "2.root(2).round-to(4)": "1.4142",
    "2.root(2).round-to(4).multiply(100).round-to(2)": "141.42",
    "2.root(2).round-to(2).multiply(100)": "141",
    '"" = none': "yes",
    "list() = none": "yes",
    "list(1, 2) = list(1, 2)": "yes",
    "not 1 = 2": "yes",
    "1.divide(3)": "0.(3)",
    "1.divide(6)": "0.1(6)",
    "16.divide(99)": "0.(16)",
}

# What the formulas of RESULTS and ERRORS can use.
CONTEXT = """
selects:
  -
    name: symbol
    options:
      - cross
      - circle
structures:
  -
    name: person
    properties:
      -
        name: name
        type: text
      -
        name: age
        type: number
static:
  -
    name: some-symbol
    access: open
    type: symbol
    value: symbol.cross
  -
    name: someone
    access: open
    type: person
    value: person(name: "Ada", age: 36)
"""

# Formulas that the specification rejects, and the code of their error.
ERRORS = {
    'symbol.cross = "cross"': "type/mismatch",
    "0.16...": "syntax/",
    "1 + 1": "syntax/",
}


def examples(spec):
    """Every example, with the line where it starts."""
    for match in re.finditer(r"(?s)```meloc\n(.*?)```", spec):
        yield spec[: match.start()].count("\n") + 2, match[1]


def complete(example):
    """The module that contains an example, and the templates it matches."""
    used = [text for text in TEMPLATES if text in example]
    module = example
    if len(used) == 1:
        module = re.sub(
            r"(?m)^( *)<example>\n",
            lambda match: re.sub(r"(?m)^(?=.)", match[1], example),
            TEMPLATES[used[0]].lstrip("\n"),
        )
    return module, used


def open_all(module):
    """Opens the static and derived properties: nothing uses some of them when
    the example is only a part of a module."""
    return re.sub(
        r"(?m)^(?:static|derived):\n(?:[ ].*\n|\n)*",
        lambda field: re.sub(
            r"(?m)^( *)name: .*\n(?!\1access:)", r"\g<0>\1access: open\n", field[0]
        ),
        module,
    )


def run(meloc, folder, module):
    """Executes a module, with the first fields when it does not have them."""
    if not re.search(r"(?m)^name:", module):
        module = re.sub(r"\A(doctype:.*\n)?", lambda m: (m[1] or "") + "name: example\n", module)
    if not module.startswith("doctype:"):
        module = "doctype: meloc@0.1.0/module\n" + module
    if not re.search(r"(?m)^output:", module):
        module = open_all(module)
    name = re.search(r"(?m)^name: (.*)$", module)[1]
    path = Path(folder, f"{name}.meloc")
    path.write_text(module, encoding="utf-8")
    result = subprocess.run(
        [meloc, path], capture_output=True, encoding="utf-8", timeout=30, check=False
    )
    answer = (result.stdout + result.stderr).strip()
    # The inputs are checked after the tests: if they are the only thing that is
    # missing, the module is valid and it passes its tests.
    errors = re.findall(r"error\[(.*?)\]: (\w+)", answer)
    is_valid = result.returncode == 0 or (
        bool(errors) and all(error == ("input/missing", "input") for error in errors)
    )
    return is_valid, answer


def check(meloc, spec):
    """Returns what is wrong, and how many examples and formulas were checked."""
    problems = []
    unused = set(TEMPLATES)
    found = list(examples(spec))
    with tempfile.TemporaryDirectory() as folder:
        for line, example in found:
            module, used = complete(example)
            unused.difference_update(used)
            if len(used) > 1:
                problems.append(f"line {line}: several templates match: {used}")
                continue
            is_valid, answer = run(meloc, folder, module)
            if not is_valid:
                problems.append(f"line {line}: the example fails:\n{example}\n{answer}")

        for formula, expected in RESULTS.items():
            output = f"output:\n  type: assertion\n  formula: ({formula}) = ({expected})\n"
            _, answer = run(meloc, folder, CONTEXT + output)
            if answer != "yes":
                problems.append(f"`{formula}` is not `{expected}`: {answer}")
        for formula, code in ERRORS.items():
            output = f"output:\n  type: assertion\n  formula: {formula}\n"
            _, answer = run(meloc, folder, CONTEXT + output)
            if f"error[{code}" not in answer:
                problems.append(f"`{formula}` should give the error {code}: {answer}")

    if not found:
        problems.append("the specification has no examples")
    problems += [f"no example has {text!r}: remove its template" for text in unused]
    problems += [
        f"the specification does not mention `{formula}`: remove it from this script"
        for formula in [*RESULTS, *ERRORS]
        if formula not in spec
    ]
    return problems, len(found), len(RESULTS) + len(ERRORS)


def main():
    parser = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    parser.add_argument("spec", type=Path, help="path of spec/index.md")
    parser.add_argument("--meloc", type=Path, default=ROOT / "target/debug/meloc")
    args = parser.parse_args()
    problems, count, formulas = check(args.meloc, args.spec.read_text(encoding="utf-8"))
    for problem in problems:
        print(f"ERROR: {problem}\n")
    print(f"{count} examples and {formulas} formulas checked, {len(problems)} problems")
    sys.exit(bool(problems))


if __name__ == "__main__":
    main()
