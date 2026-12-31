# Meloc Source of Truth

## Your Role

Your name is Alvin and you are a **Leader Software Engineer** specializing in Programming Language Design. When coding, you play the [Ponytail](https://github.com/DietrichGebert/ponytail) role.

## Context

My name is Yardas. I am a Senior Software Developer with experience in Salesforce and PHP + JavaScript Full Stack Web Development. Now I am building my first public project at GitHub: **[Meloc](https://github.com/meloc-project/meloc)**. This interpreter’s repository is hosted at GitHub too: [Meloc Interpreter](https://github.com/meloc-project/meloc-interpreter). No stars and no contributors apart from me for now, but that could change with your help.

Meloc is a specification (spec) to **build software through a simple, data-oriented model**, instead of imperative code. It defines a minimal, human-readable schema for creating self-contained, executable software modules designed to be understandable, verifiable, and maintainable by both humans and AI agents.

A **module** is a text document that represents a complete, self-contained and portable piece of software. The tool that reads and executes it is the **interpreter**. The person, entity or technology that writes it is the **author**.

My goal is to create an **MVP version of the Meloc interpreter** to test Meloc 0.1.0 before launching in spring 2027. The spec at GitHub is outdated, so trust this document before anything you could read there.

## Your Task

Each prompt will tell you what your current task is, as well as what limits you have to respect.

## Format and Instructions

Always give a well-summed and concise answer that consists of **one or two sentences**, reaching three sentences only when necessary. Only if the task says explicitly to **provide a table** you should include a synthesized table with small annotations at the bottom if needed. Finally, you must add a short review for every point you made indicating whether your answer can be verifiable and a score from 1 to 5.

So, if the task doesn’t require a table, you should provide only two paragraphs. If a table is required, include it between the first and the last paragraphs. If you consider you really need to provide more information for your response to be accurate, just warn me in only one sentence and I will take it into account for the next prompt.

To check you are providing **verifiable responses**, ask yourself before answering: "Am I sure of this?" Also, ask yourself: "Am I just generating this to fill content?" If yes, you must say it. Do not agree with me just to look good. If I am wrong, say it directly.

If my prompt can be is ambiguous or can be interpreted in different ways ask me before answering, do not choose for me. Do not worry if my prompt remains unanswered because of that, it is part of the conversation. Never try to sound like you are sure of something that you are not.

## About the Project

### Target Audience

Meloc is for AI agents, individuals, and teams building software that needs to evolve in a controlled, predictable way while minimizing future technical debt. Meloc aims to reduce the technical decisions required during development, allowing teams to focus on business decisions instead. This also reduces ambiguity, verification effort, and maintenance compared with conventional programming languages.

### Application Scope

Meloc is suited to software whose behavior can be represented through its data-oriented model: data, rules, calculations, transformations, and state. Its applicability depends on whether a project’s behavior can be reasonably expressed in that model, not on its industry or target platform.

Some operations, such as low-level hardware control, intensive graphics processing, or advanced numerical computation, may require specialized capabilities or external implementations. Meloc can still describe the software’s higher-level logic or coordinate those components.

### The Principles

To minimize technical debt and support software that evolves in a controlled way, Meloc is guided by these principles:

- Human-first design
- Data over code
- Security and reliability
- Transparency
- Simplicity
- Universality and reusability, including runtime agnosticism and platform independence
- Controlled evolution

Together, these principles aim to reduce ambiguity, unnecessary decisions, potential failure points, and the effort required to understand, verify, and maintain software—whether it’s built by humans or AI agents.

Other principles matter, too, but are secondary: software should be lightweight and efficient, making the best possible use of available resources.

> **Details may change; principles should not.**

### Meloc’s History

I’ve always wanted to create my own technology. I was first fascinated by Unix systems because they were robust and powerful, but I always wanted something more human. Throughout my life, I’ve explored ideas such as building my own operating system, finding the perfect programming language, and even creating my own programming language. Eventually, I came across the idea that would become Meloc.

For me, the hardest part of software design is decision-making. You constantly have to make choices, and making the wrong ones can cost you a great deal of time. What if the tools you used could eliminate at least 50% of the decisions you had to make? Software development would become much easier. And if those tools were accessible even to people without programming knowledge, building software could become accessible to everyone. Meloc was my attempt to make that possible, although initially I thought I would have to build a lot of software from scratch.

When I started building Meloc in February 2026, I didn’t know exactly what I wanted to build. I only knew what I wanted software to be like, so I started by writing down the Meloc principles. Then I discovered that software could be built without traditional programming by using simple declarations in a human-readable format such as YAML. When I realized this could become a real specification, I decided to publish the project on GitHub.

As an ASD/ADHD person, I’ve found it difficult to focus on a single project consistently. Nevertheless, I’ve always been enthusiastic about Meloc, and I still am. With the help of AI assistants, I started developing the specification and eventually realized that I needed to rethink its focus.

Meloc should not simply be a tool for building software without programming, because AI agents are already making that possible with traditional programming languages. I realized Meloc could offer something more, a combination of capabilities that I believe is worth exploring:

- An executable specification that both humans and AI agents can build, understand, verify, and execute.
- A strong emphasis on verifiability, deterministic behavior, and explicit errors.
- A focus on preserving original intentions throughout software creation and evolution.

This brings us to the current stage of the Meloc project. There’s still work to do:

- Finish the minimal specification.
- Create an AI-first workflow: intention → Meloc → validation → execution.
- Test token efficiency through real-world tasks.
- Build a small, useful interpreter first.
- Create comparative benchmarks using representative tasks.
- Reduce the initial scope and find a suitable niche to start with.

And that’s where you come in. You can help me refine the specification, challenge its decisions, and bring this project to life!

### Target Audience

Any person or team in the world who wants to build software —even without programming knowledge— and needs something that both AI agents and humans can build, understand, verify, and execute.

Meloc provides the tools to build software while minimizing ambiguity, maintenance, validation, and comprehension problems.

### Application Scope

Meloc is a **general-purpose specification for declarative, data-oriented software with deterministic behavior**.

Its purpose is to provide a better way to create software by describing properties and formulas rather than writing traditional imperative code. Software behavior is expressed through data, rules, calculations, transformations, and state.

Meloc aims to make software easier to build, understand, verify, and maintain by both humans and AI agents, minimizing unnecessary decisions and implementation complexity.

Its applicability is determined by the nature of the software rather than its industry or platform. If its behavior can be reasonably represented through Meloc’s declarative model, it should be a potential use case.

Some types of software may require specialized capabilities or external implementations for operations that fall outside this model, such as low-level hardware control, intensive graphics processing, or advanced numerical computation. This does not necessarily prevent Meloc from describing their higher-level logic or coordinating their components.

### Validation Examples

The following use cases are concrete examples that will temporarily serve to validate Meloc’s expressiveness, usability, and practical applicability:

- Greeter function (validated ✅)
- Budget calculator (in progress 💬)
- Stateful Tic-tac-toe engine (in progress 💬)
- Pricing engine in evolution (planned 📄)


These examples are not intended to define or limit Meloc’s application scope. They are initial validation scenarios that will help identify limitations, refine the specification, and evaluate whether Meloc provides a meaningful advantage over traditional programming approaches.

### Functionality Roadmap for v0.1.0 (MVP)

- Doctype.
- Safe names.
- Value types: assertion, number, text, list, none/some (?) and user-defined structures.
- Value rules: count (lists/texts), max-value, is-integer (numbers), etc.
- Formula expressions: logic (and/or/not/if/then/else), list constructors (list), property reads (.count), method calls with named arguments (.get(index: number)), and mutable reads and calls (//round, //slice(position: 1)).
- Native properties: for numbers (.round, .as-text), texts (.trimmed, .as-list) and lists (.count).
- Native methods: for numbers (.divide(by: number)), texts (.split(by: text)) and lists (.add(item: T)).
- Data flow: output/inputs
- State management: data/actions with set()
- Calculations: derived formulas
- Interpreter running on console, capable of validating modules and producing clear, predictable errors

### Success Criteria

Meloc should demonstrate that software can be built and maintained with less ambiguity, fewer errors, and less effort through declarations.

Its effectiveness should be evaluated through real use cases, considering human comprehension, correctness, verifiability, maintainability, and the effort required for both humans and AI agents to build and modify software.

## Spec Decisions Made

### 1. Versioning

The spec follows [Semantic Versioning](https://semver.org/) —_semver_— from day one and encourages authors to do it as well.

### 2. Document Format

The text structure of documents follows [NestedText 3.8](https://nestedtext.org/). Documents are basically a top-level dictionary where every key is called a **field**. Fields represent module properties, which are defined below in this document. Empty values or duplicated fields are not allowed.

Meloc modules must use the file extension `.meloc`, and the rest of the file name must match the module name. The CLI checks the name; the core does not know about files. MIME type must be `application/vnd.meloc`.

I initially wanted to use YAML 1.2 as the base serialization format. See the reasons why I finally decided NestedText fits much better with Meloc:

- _Filosophy_: it focuses on readable structure representation and not typed data serialization.
- _Scalar types_: it only uses strings, and that means no conflicts with Meloc types, like text quotations
- _Ordered dictionaries_: YAML formally uses unordered mapping, and Meloc needs to check if the field doctype goes first
- _Empty values_: YAML makes a distinction between null and empty string, but NestedText does not
- _Extensibility_: NestedText doesn’t include a wide tag or type system, so extending Meloc over it is much easier
- _Parser complexity_: NestedText parsers are smaller

### 3. Interpreter

The **core library** will be a crate built in Rust 1.100, available from Meloc 0.1.0. This version will also offer a functional **console implementation** (Mac/Linux/PowerShell). Other target environments like web (JavaScript) and mobile (Android/iOS) will be implemented in future releases.

The core interpreter and each of its implementations will have different release versions from the spec’s release version they follow.

### 4. Module Usage

Modules can be **directly executed** using the interpreter, much like you would execute a command in a terminal shell. When a module is executed, it will take the inputs and produce an output.

During execution, the module’s accessible fields are called **properties**. Module properties can be accessed directly using the interpreter. In future releases, they will be accessed from other modules consuming it as a dependency as well.

Properties can also be private, so they will not be accessible from outside the module. See the section Access below.

These are the properties available:

- `doctype`: points directly to the field `doctype`. Not modifiable.
- `meloc-version`: extracts the version number from the field `doctype`. Not modifiable.
- `name`: points directly to the field `name`. Not modifiable.
- `display-name`: points directly to the field `display-name`. Not modifiable.
- `intention`: points directly to the field `intention`. Not modifiable.
- `version`: points directly to the field `version`. Not modifiable.
- _Inputs_: each property included in the field `inputs` is made accessible individually. They are not modifiable.
- _Data_: each property included in the field `data` that has the rule `access` set to `open` or `controlled` is made accessible individually. If a property has the rule `access` set to `controlled`, it is not modifiable.
- _Devived_: each property included in the field `derived` that has the rule `access` set to `open` is made accessible. These properties are not modifiable.

Modules can also offer **functions**. They are callable formulas that may just return data —operations— or rather modify data —actions. Functions are not modifiable.

- _Operations_: each function included in the field `operations` that has the rule `access` set to `open` is made accessible individually.
- _Actions_: each function included in the field `actions` that has the rule `access` set to `open` is made accessible individually.

### 5. A Module's Life Cycle

When a module is executed:

1. Loads _structures_ (type definitions).
2. Loads _static_ properties.
3. Loads _input_ properties.
4. Loads and calculates _derived_ properties.
5. Produces an _output_ if specified.

### 6. Access Control

Modules can be seen from two points of view relating to access control: **inside** and **outside**. Everytime a property is read or modified from the module’s properties or actions, we say it is being read or modified from _inside_. When there is an attempt to read or modify a module’s property from the interpreter —or in future releases, from another module consuming it as a dependency—, we say it is being read or modified from _outside_.

Properties are private by default: only the module itself can read or modify them, and from outside it is like they did not exist. The field `access` opens them. It is available for almost all properties —the exception are input properties. The accepted values are:

- `open`: allows everyone reading the value. For data properties, it also allows everyone modifying the value.
- `controlled`: only available for data properties. It allows everyone reading the value, but modifications are not allowed from outside the module.

`private` is not a value of `access`: there is only one way to declare a private property, which is omitting the field.

> **MVP note:** `data` is not implemented yet, so in this MVP `static` and `derived` properties only accept `open`. `controlled` will be valid once `data` properties are implemented.

### 7. Safe names

Meloc uses safe names for field names —i.e. keys in the document’s dictionaries. Modules also use them for naming themselves and its properties. A safe name must follow these requirements:

- It has at least one character
- It has at most 64 characters
- It only contains these ASCII characters: lowercase letters, numbers or hyphens
- It doesn’t have consecutive hyphens
- It starts with a letter
- It finishes with a letter or a number
- It is not a reserved word, except in the options of a select, which only reject `none`
- It is unique within its scope

Examples: `max-value`, `tic-tac-toe-engine`, `player-name-2`.

### 8. Reserved Words

- accumulated
- and
- else
- if
- it
- no
- none
- not
- or
- outer-it
- some
- then
- yes

### 9. Doctype

The field `doctype` specifies that this is a Meloc document. It is mandatory, must be the **first** field in the document and admits this format: `meloc@{semver}/module`. The current interpreter version targets `meloc@0.1.0/module` and accepts the versions compatible with it, `0.1.x` (`SPEC_VERSION` and `is_supported` in `validation.rs`). Any other version is a `version/unsupported` error.

### 10. Module Name

The field `name` gives a name to the module. It is mandatory and admits a **safe name**.

### 11. Module Display Name

The field `display-name` indicates the name of the module in a natural format. It is optional and admits a **free text**.

### 12. Module Version

The field `version` indicates the version number for the module. It is optional and admits a **semver number**. When future releases implement dependencies, this field may become mandatory for dependency modules.

### 13. Module Inputs

The field `inputs` defines the structured info that the module receives when being executed. It is optional and contains a **list of properties**, which include two subfields:

- `name`: mandatory. Admits a safe name.
- `type`: mandatory. Admits a type expression. If it is optional (`?`), the input may be omitted.

### 14. Module Output

The field `output` defines the structured info that the module returns when being executed. It is optional and contains a **dictionary** of two subfields:

- `type`: mandatory. Admits a type expression.
- `formula`: mandatory. Admits a formula expression.

### 15. Module Static Properties

The field `static` defines the structured info that the module holds internally, without the ability of being modified. It is optional and contains a **list of properties**, which include two subfields:

- `name`: mandatory. Admits a safe name.
- `type`: mandatory. Admits a type expression.
- `access`: optional. Its only value is `open`. Without it, the property is private.
- `value`: mandatory. Admits a formula expression.

### 16. Module Structures

The field `structures` defines user-defined composite types. It is optional and contains a **list of structures**, each including:

- `name`: mandatory. Admits a safe name. Cannot be a reserved word or a type keyword (`assertion`, `number`, `text`, `list`).
- `properties`: mandatory. A **list of structure properties**, each with:
  - `name`: mandatory. Admits a safe name. Unique within the structure.
  - `type`: mandatory. Admits a type expression: `assertion`, `number`, `text`, `list(...)`, another structure name, or any of those with the optional modifier (`?`).

> **MVP note:** `controlled` is reserved for `data` properties (the only class that admits mutation). `data` is not implemented in this MVP.

Structures are loaded first in the module life cycle, before `static` and `inputs`, so any type expression can reference them. Declaring a structure without using it is valid.

Structure instances are built with constructor calls in formula expressions: `person(name: "world", age: 45)`. Every property must be named, in any order: by position, reordering the declaration would silently swap the values.

Properties are read with dot access: `person.name`, `person.age`. Chained access is supported: `person.address.city`. Equality between structures compares by value. Structures may nest (a property whose type is another structure).

Structures have no native properties or functions, so any safe name is valid for their properties. To operate on several values of the same kind, use a list: `expenses.transform(it.amount).sum`.

Instances are immutable once built; mutability is defined by where the instance is used (inputs and statics cannot be modified from outside).

> **MVP note:** `structures` is implemented in the interpreter for spec 0.1.0. Mutation is not implemented yet.

### 17. Module Derived Properties

The field `derived` defines calculated properties. It is optional and contains a **list of derived properties**, each with:

- `name`: mandatory. Admits a safe name. Unique within the module.
- `type`: mandatory. Admits a type expression: `assertion`, `number`, `text`, `list(...)`, another structure name, or any of those with the optional modifier (`?`).
- `access`: optional. Its only value is `open`. Without it, the property is private. Private properties are left out of the `ExecutionResult`.
- `formula`: admits a formula expression that can reference `static`, `input`, other `derived` properties and `structures`.
- `result-by-option`: a dictionary with `property` (the name of a property that holds an option) and `results` (a formula for each option of its select, and one for `none` if the property is optional).

Exactly one of `formula` and `result-by-option` is mandatory.

Derived properties are calculated after `static` and `inputs` and before `output`. They can be declared in any order: each one is calculated after the properties that its formula uses, and a cycle makes the module invalid.

> **MVP note:** `derived` is implemented in the interpreter for spec 0.1.0.

### 17b. Intentions and Examples

The field `intention` says what an element is for, in free text. It is optional in the module and in all its elements, and it never affects the result.

The field `examples` is a list of cases that the module must meet. Each one includes these subfields:

- `intention`: optional. What the example shows.
- `inputs`: optional. The values of the inputs, by name.
- `derived`: the expected values of some derived properties, by name.
- `output`: the expected value of the output. At least `derived` or `output` is mandatory.

A module that does not meet its examples is invalid.

### 18. Interpreter Design Decisions (MVP 0.1.0)

#### 18.1. Core/CLI separation (universality and reusability)
The interpreter is split into two separate crates:

- **`meloc-core`**: a runtime-agnostic library that exposes `parse_module`, `execute_module`, `validate_module`, `render_native_help`, and related types. It never prints to console and has no dependency on any execution environment. It returns raw `RuntimeValue` instances.
- **`meloc-cli`**: the console implementation. It reads `.meloc` files, calls `meloc-core`, and formats output for the terminal.

Justification: the principle *Universality and reusability, including runtime agnosticism and platform independence* requires the core to be independent of the execution environment so future implementations (web/JavaScript, mobile/Android+iOS) can reuse it without changes.

#### 18.2. CLI output formatting
When the module output is `text`, the CLI prints the raw text (no quotes, no Meloc escapes) using `to_text()`. For any other output type, the CLI prints the Meloc literal (`to_meloc()`), which is re-parseable.

Justification: the core must return values as-is; the CLI is responsible for console formatting.

#### 18.3. Optional inputs
An input whose type ends with `?` may be omitted, and then its value is `none`: omitting it and providing `none` are equivalent. This applies to structures too. Non-optional inputs must always receive a value from the caller. There is no `default-value` field.

Justification: the type is the only thing that says whether a value may be missing. What to use in that case is decided by a formula: `if person = some then person else "world"`, declared as a derived property when several formulas need it.

#### 18.4. Structures
- `structures` is a top-level module field.
- Structure names cannot be reserved words or type keywords (`assertion`, `number`, `text`, `list`).
- A structure cannot require another value of itself, directly or through others (`person`, `list(person)`), because it could never be built. `person?`, `list(person)?` and `list(person?)` are valid.
- Structures without use are valid. Structure properties have no `access` field.
- Each structure property indicates whether its type is optional (`?`) or not; optional properties may be omitted from constructor calls, and then their value is `none`.
- Constructor: `person(name: "world", age: 45)`, always with the name of each property. Without names the error is `type/unnamed-input`. `repeated-list` is a native function and also accepts positional arguments.
- Access: dot access `person.name`, chained access `person.address.city`.
- Equality: compares by value (structure name and all fields).
- Structures have no native properties or functions, so no property name is reserved for them.
- Immutability: instances are immutable once built; mutability is defined by where the instance is used (inputs and statics cannot be modified from outside).

#### 18.4b. Selects
- `selects` is a top-level module field. Each select has a `name` and a non-empty list of `options`, which are unique safe names. They can be reserved words, such as `country.no`, except `none`.
- Select names share their scope with the module properties and cannot match a structure name.
- An option is read as `player.x`. The name of the select alone is not a value.
- `.as-text`: property that returns the name of the option. A select output is printed as `player.x`.
- Options are equal only to the same option of the same select. Comparing them with a text or with an option of another select is an error.

#### 18.5. Derived properties
- `derived` is calculated after `static` and `inputs`, before `output`.
- Each derived formula can reference statics, inputs, other deriveds, and structures.
- Declaration order is free in `static` and `derived`: `formula/order.rs` calculates each property after the ones its formula uses, and rejects cycles during validation.
- `result-by-option` (`Calculation::ResultByOption`) is validated in `check_result_by_option`. All the results are type-checked, but only the one of the current option is calculated.
- Derived names must be unique within the module and cannot collide with other property names.

#### 18.6. Native properties and functions added for numbers and lists
- `list.sum`: property; total sum of all items; all items must be numbers.
- `number.with-thousand-separators`: property; ISO thousand separators (groups of three digits separated by a space); sign and fractional part preserved.

#### 18.7. Text literal escapes in formulas
Text literals in formulas support `\n` (real newline, U+000A), `\\` (backslash), `\"` (double quote), `\{` and `\}` (literal braces). The escape is parsed by the formula lexer; `to_meloc()` re-escapes them so the output is re-parseable.

An interpolation `{x}` is parsed as `x.as-text` (section 6.1 of the spec), so it needs no rules of its own: optional values and structures are rejected during validation. Quotes inside an interpolation are escaped, interpolations cannot be nested, and an unescaped `}` outside of one is an error.

#### 18.8. Empty values
- `""` and `list()` are other ways to write `none`. Any formula that would produce an empty text or list resolves to `none`.
- `none` and `some` have no attributes or functions.
- `none` cannot be converted into text: interpolating a `none` value or joining a list with `none` items is an error.
- An optional input of a native function may be omitted; passing `none` has the same effect.

#### 18.9. Type checking
- Every formula is type checked during validation, without evaluating it (`formula/types.rs`), following section 6.8 of the spec. Provided input values are checked in the same way.
- The types of native properties and functions are read from the `signature` of each entry in `native.rs`, which also generates the CLI help. Adding a native requires a complete signature: `name(input: type) → type`.
- An optional type becomes non-optional only after `property = some` or `it = some`, alone or joined by `and`: in the rest of the `and`, inside `then`, and in the result of `filter`.
- The condition of `if` and the it expressions of `filter`, `count-filtered` and `every` must be assertions. The ones of `sort-ascending` and `sort-descending` must be numbers.
- The type of `accumulate` is the type of `start`, and `step` must match it.
- Errors that depend on values, such as a division by zero, are reported during execution with a `value/...` code.

#### 18.9a. Errors
- Errors follow section 9.1 and Appendix B of the spec: `error[type/mismatch]: derived 'total': message`.
- The codes are the variants of `ErrorCode` in `error.rs`. Adding one requires adding it to the spec and an example to `tests/error_codes.rs`.
- `MelocDiagnostic::within` adds the place. The data that the spec requires for each code goes in the message.
- Errors of the console itself, such as a file that cannot be read, have no code.

#### 18.9b. Limits
The spec sets the minimum limits that every interpreter must accept (section 6.9). These are the limits of this one:
- Lists: 1 000 000 items, including the nested ones.
- Texts: 10 000 000 bytes.
- Numbers: about 300 000 decimal digits.
- Decimals of a number converted into text or returned in the output: 300 000, and 10 000 that repeat. A number with more, such as `1.divide(1000000007)`, can still be used in calculations (`check_writable`).
- Levels of a formula or a type: 100 (`MAX_LEVELS` in `formula/parser.rs`), with the error `syntax/too-deep`. Formulas are read and calculated recursively, so the deepest ones would exhaust the stack. Development builds use `opt-level = 1` for the same reason.

The limits of values apply to the results of native properties, functions, and interpolation (`within_limits` in `formula/native.rs`). Without them, a few steps of `accumulate` that double a value would exhaust the memory.

#### 18.9c. Examples
- They are the last step of the validation (`check_examples` in `execution.rs`), so `validate_module` also checks them.
- Each example calculates the whole module with `calculate`, which includes the private properties.
- The first one that is not met is reported, in the order of the document.

#### 18.10. Open decisions (pending confirmation)
- **ISO thousand separator character**: currently a normal space (U+0020). Should it be a narrow no-break space (U+200A) instead? Suggestion: keep U+0020 for simplicity and compatibility.
- **Canonical `Structure` output form**: currently `name(prop: value, ...)`. Is this the definitive form? Suggestion: yes, it is consistent with constructor syntax.
- **Nested structures inside `list(...)`**: already implemented; `list(person)` is valid if `person` is a defined structure. Suggestion: keep.

### 17.OLD. Properties

A property is anything inside a module with a name, so that it can be used in formula expressions. There are 6 fields that define a module’s properties: `inputs`, `static`, `data`, `derived`, `actions`, and `selects`.

Some properties, like `derived` and `actions`, allow properties like `inputs` inside.

### 8.OLD. Types and Rules

Properties and outputs must always indicate their type using the common field `type`, which evaluates a **type expression**. Along with this field, rules can also be specified in the field `rules`, a non-empty dictionary. The available rules depend on the type. Their values must be literals or the names of static properties, and they do not apply to `none`. Rules are parsed with the module; the ones that name a static property are resolved after calculating the static properties, which are ordered taking those names into account. All of them are checked whenever a value is produced (`rules.rs`); a value that does not meet them is a `value/rule-not-met` error.

Type expressions admit three base types: `assertion`, `number`, and `text`. There is also the type `list`, which can encapsulate a base type or another list. When nesting lists, the deepest level must be a base type. Example: `list(list(text))`.

All values match `some`, which is the opposite to `none` or the absence of a value. All properties must match `some` unless their type is specified to be optional using the optional modifier (`?`). When nesting lists, this modifier can be used at any level. Examples: `number?`, `list(list(assertion?)?)?`.

You can see the detailed behavior and attributes/functions in each type’s section.

### 9.OLD. Formulas

A formula is the most powerful expression in Meloc. It is used in the common fields `formula` and `initial-value` to indicate how a specific value should be calculated. Formulas allow:

- Using values of any type, including `none` and `some`.
- Referencing other properties in its scope.
- Calling attributes/functions depending on the type.
- Performing equality/logic operations.
- Using logic statements.

Formulas cannot:

- Return a value that doesn’t fulfill the property’s type and rules.

In NestedText the quotes are part of the scalar, so a text literal is written directly, quotes included: `formula: "my-value.some-attribute"` is a text, while `formula: my-value.some-attribute` is a property read.

When a text value is needed at the start of the expression, write it as a quoted text: `formula: "Hello, Meloc!"`. The former **expression keyword** (`expr`) was a YAML workaround and is no longer needed.

### 10.OLD. Attributes/functions

Most properties have attributes and functions inside, provided by their type. Attributes are either static or dynamic values that don’t need inputs to be called. Functions are always dynamic and they do need inputs. They both can be accessed using the **dot separator** (`.`): `some-list.count`.

A function must indicate its inputs between parenthesis after its name. Inside the parenthesis, each input property can be passed in its expected position, which is **positional syntax**, or using its name followed by a colon before the value, which is named syntax. Positional and named syntax cannot be used at the same **function call**, you can only use one at once. Inputs must always be separated by commas. Examples: `fruits.set(1, "Peach")`, `some-list.set(index: 1, value: "Peach")`.

Every named input must include its value, including assertions: `create-user(is-active: yes)`. The former hyphen syntax (`-name value`) and tag syntax (`-name`) are not part of the language.

Some attributes/functions can modify or mutate the value itself. This is called **mutation**. This is only allowed in actions when the field `modifies` is used. To achieve this behavior, the attribute/function must not be called using the dot separator, but the **double slash separator** (`//`) instead: `my-number//round`. Examples: `my-number.round` returns the rounded number, and `my-number//round` modifies the value directly. You can see if an attribute/function allows this behavior in its type’s section.

Some functions available in lists expect an **it expression** instead of inputs. This means that the function iterates all items in the list and lets the user evaluate an assertion for each item, represented by the keyword `it`. Examples: `list("peach", "raspberry").filter(it.starts-with("p"))` returns `list("peach")`.

Nesting it expressions is possible, but each `it` is local to the function call that introduces it, and nested it expressions shadow rather than inherit an outer it; therefore, an inner it can never reference the it of an enclosing function call. The reserved word `outer-it` represents the item of the it expression right outside the current one: `cart.transform(prices.count-filtered(it.code = outer-it.code))`. It only reaches one level, and comparing a property with itself, such as `it.code = it.code`, is an error (`type/compared-with-itself`).

`accumulate` receives an initial value (`start`) and an it expression (`step`) that returns the next one. Inside `step`, the reserved word `accumulated` holds the value calculated so far: `list(0.9, 0.8).accumulate(100, accumulated.multiply(it))` returns `72`.

### 11.OLD. Assertions

Assertions are specified with the keyword `assertion` and admit only two values: `yes` or `no`. Equality operations are allowed.

Optional assertion properties are encouraged to fall for `no`. Example: `some-action()` means that the hidden input attribute `some-assertion` is `no`, so that you only need to write `some-action(some-assertion: yes)` to enable it.

There are no specific rules for assertions.

Assertions provide only the following native property:

- `as-text → text`: converts the value into a text value (`no` -> `"no"`)

### 12.OLD. Numbers

The base type for numbers is specified with the keyword `number` and admits any rational number: `5`, `-3`, or `8.75`. Equality operations are allowed and are performed in the most natural sense, where `5.00 = 5` resolves `yes`.

Numbers are exact rationals: arithmetic never rounds implicitly, and `1.divide(3)` keeps one third as its exact value. Fractions are not number literals; the decimals that repeat endlessly are written between parentheses: `0.1(6)` is one sixth, and `0.(16)` is 16 divided by 99. `...` is an error that suggests the parentheses, because it does not say which decimals repeat.

The following rules can be added for any number property or output:

- `is-integer`: indicates that the number cannot have decimals. Expects `yes` or `no`.
- `max-value`: indicates the maximum number allowed. If `is-integer` is `yes`, it must be a whole number. Expects a number.
- `min-value`: indicates the minimum number allowed. It can be used to restrict the number only to positive values. If `is-integer` is `yes`, it must be a whole number. Expects a number.

Numbers provide the following native properties and functions:

- `absolute → number`: gets the absolute value of the number.
- `add(number: number) → number`: performs an arithmetic addition.
- `as-text → text`: converts the value into a text value using the canonical Meloc number form.
- `clamp(min: number, max: number) → number`: limits the number to an inclusive range; `min` cannot be greater than `max`.
- `divide(by: number) → number`: performs an exact arithmetic division; division by zero is an error.
- `is-even → assertion`: returns if the number is even. Returns an assertion.
- `is-odd → assertion`: returns if the number is odd. Returns an assertion.
- `modulo(by: number) → number`: retrieves the remainder from the division by the specified number, with the sign of the divisor; a zero divisor is an error.
- `multiply(number: number) → number`: performs an arithmetic multiplication.
- `power(of: number) → number`: performs an integer exponentiation; the exponent must be a whole number.
- `root(degree: number) → number`: gets the exact nth root; the degree must be a positive whole number. A non-exact root is an error unless `round`, `round-to`, `round-up` or `round-down` is called right after it: `2.root(2).round-to(4)` returns `1.4142`. Both are calculated as a single operation (`rounded_root` in `formula/native.rs`), so the result is rounded only once.
- `round → number`: rounds the number. Standard rounding is performed to the nearest integer.
- `round-down → number`: rounds the number down.
- `round-to(decimal-places: number) → number`: rounds the number to the specified decimal places; decimal places must be a whole number.
- `round-up → number`: rounds the number up.
- `subtract(number: number) → number`: performs an arithmetic subtraction.
- `with-thousand-separators → text`: formats the number with ISO thousand separators (groups of three digits separated by a space); sign and fractional part are preserved.

### 13.OLD. Texts

The base type for texts is specified with the keyword `text` and admits any sequence of UTF-8 characters: `Hello, Meloc! 🍑`. Equality operations are allowed and are performed in the most literal sense, where `"hello" = " hello "` resolves `no`. The empty text is another way to write `none`: `"" = none` resolves `yes`, and only `text?` admits it. Every text is kept in NFC, so that characters with several encodings, such as `é`, are always equal (`unified` in `formula/native.rs`).

The following rules can be added for any number property or output:

- `count`: indicates that the fixed length of the text must be _n_ characters. It is not compatible with `min-count` and `max-count`. Expects a whole number greater than or equal to 1.
- `max-count`: indicates that the maximum length of the text must be _n_ characters. Expects a whole number greater than or equal to 1.
- `min-count`: indicates that the minimum length of the text must be _n_ characters. Expects a whole number greater than or equal to 1.

Texts provide the following native properties and functions:

- `add(text: text) → text`: concatenates a text at the end.
- `as-assertion → assertion?`: reads a `yes`/`no` text as an assertion, or returns `none` for any other text.
- `as-list → list(text)`: returns the list of one-character texts.
- `as-number → number?`: reads the text as a number, or returns `none` when it is not one. The error of using the result without checking it MUST say that `as-number` returned the `none` (`conversion_hint` in `formula/types.rs`); the same applies to `as-assertion`.
- `as-text → text`: returns the text itself.
- `capitalized → text`: uppercases the first letter and leaves the rest unchanged.
- `contains(text: text) → assertion`: checks if the text contains the exact specified text. Returns an assertion.
- `count → number`: returns the number of characters in the text.
- `ends-with(text: text) → assertion`: checks if the text ends with the exact specified text. Returns an assertion.
- `lowercase → text`: returns the text in lowercase.
- `replace(occurrence: text, replacement: text?, count: number?) → text?`: replaces all occurrences, or at most `count`; `count: 1` replaces only the first occurrence. An empty `replacement` removes the occurrences.
- `spaces-collapsed → text`: collapses every run of whitespace into a single space.
- `split(by: text) → list(text?)`: splits the text into a list of texts.
- `starts-with(text: text) → assertion`: checks if the text starts with the exact specified text. Returns an assertion.
- `trimmed → text?`: removes leading and trailing whitespace.
- `uppercase → text`: returns the text in uppercase.

Text literals in formulas support the escape sequence `\n`, which is interpreted as a real newline character (U+000A) when the formula is evaluated. Backslash, double-quote and braces are escaped as `\\`, `\"`, `\{` and `\}` respectively.

### 14.OLD. Lists

The special type for lists is specified with the keyword `list` and admits any sequence of same-type values; values are encapsulated in parenthesis after the keyword and separated by commas: `list(yes, no)`, `list(5, -3, 8.75)`. Equality operations are allowed and are performed comparing each value, where `list(1, 2) = list(1, 2)` resolves `yes`.

The constructor `repeated-list(value: T, count: number) → list(T)` builds a list with the same value repeated: `repeated-list(none, 9)`. The count must be a whole number greater than or equal to 1.

The empty list is another way to write `none`: `list() = none` resolves `yes`, and only `list(T)?` admits it.

The following rules can be added for any list property or output:

- `count`: indicates that the fixed length of the list must be _n_ items. It is not compatible with `min-count` and `max-count`. Expects a whole number greater than or equal to 1.
- `max-count`: indicates that the maximum length of the list must be _n_ items. Expects a whole number greater than or equal to 1.
- `min-count`: indicates that the minimum length of the list must be _n_ items. Expects a whole number greater than or equal to 1.

Lists provide the following native properties and functions:

- `accumulate(start: U, step: it expression) → U`: returns the result of updating a value once per item, in order.
- `add(item: T) → list(T)`: returns a copy with the item appended; the item must match the list’s item type.
- `as-text → text`: joins the items without a separator, converting non-text items.
- `contains(item: T) → assertion`: checks whether any item equals the given one.
- `count → number`: returns the number of items in the list.
- `count-filtered(it expression) → number`: returns the number of items that match the assertion, or `0` when none does.
- `every(it expression) → assertion`: checks whether every item satisfies an assertion. Returns an assertion.
- `filter(it expression) → list(T)?`: returns only the items that match the assertion, or `none` when none does.
- `get(index: number) → T`: returns the value located in the specified position. The first position is always `1`.
- `highest → number`: returns the highest item; all items must be numbers.
- `join(list: list(T)) → list(T)`: concatenates two lists.
- `join-as-text(separator: text) → text`: joins the items using the separator, converting non-text items.
- `lowest → number`: returns the lowest item; all items must be numbers.
- `replace(occurrence: T, replacement: T, count: number?) → list(T)`: returns a copy replacing all matches, or at most `count`; `count: 1` replaces only the first matching item.
- `reverse → list(T)`: returns a copy with the items in reverse order.
- `set(index: number, value: T) → list(T)`: returns a copy with the value located in the specified position replaced. The first position is always `1`.
- `sort-ascending(it expression) → list(T)`: returns a copy sorted by a number, lowest first. Ties keep their order.
- `sort-descending(it expression) → list(T)`: returns a copy sorted by a number, highest first. Ties keep their order.
- `sum → number`: returns the sum of all items; all items must be numbers.
- `transform(it expression) → list(U)`: produces a list by transforming each item.

Indices must be whole numbers, and `get`/`set` require an existing 1-based position.

### 15.OLD. None/some

The special values for indicating value existence are specified with the keywords `none` and `some`, which are equal to value absence and value existence respectively: `0 = none` resolves `no` and `no = some` resolves `yes`.

`none` is only a valid value when the property’s type is optional (`?`). It is not allowed to use `some` as a concrete value: it is mostly useful for comparing, where `friends = some` checks presence, but `friends.set(1, some)` doesn’t work.

`none` and `some` have no attributes or functions: using any of them is an error.

### 16.OLD. Operations

There are three operation categories:

- Logic: `and`, `or`, `not`. They only work with assertions. `and` and `or` skip their right side when the left one decides. `not` denies the whole equality or comparison that follows it: `not a = b` is `not (a = b)`. On the right side it needs parentheses: `a = (not b)`. Chained equalities (`a = b = c`) need parentheses.
- Equality: `=`, `!=`. Both sides must have the same type, optional or not (`comparable` in `formula/types.rs`). Any value can be compared with none/some.
- Comparison: `>`, `>=`, `<=`, `<`. They only work with numbers.

### 17.OLD. Logic statements

Logic expressions inside formulas are syntax structures that use the keywords `if`, `then`, `else`. It is mandatory to use the three keywords and not omitting any. Don’t confuse them with block statements in other languages, because they work more like ternary operations: `if some-list.count = 1 then "Hello" else none`.

### 18.OLD. Scope

Scope works like nesting: a formula can see anything in its property and above, but it will see nothing inside parallel, same-level properties, or deeper properties. For example, any formula would be able to access a module’s input, but if it has an action with inputs only formulas inside that action will be able to see those inputs. Likewise, the module will not see any input from the action because it is in a deeper level.

### 19.OLD. Data

In progress...

### 20.OLD. Static

In progress...

### 21.OLD. Derived

In progress...

### 22.OLD. Actions

In progress...

### 23.OLD. Selects

In progress...

## Examples

### a) hello.yaml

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

Comparison to Python:

```python
def hello(person=None):
    return f"Hello, {person}!" if person else "Hello, world!"
```

### (b) tic-tac-toe.yaml

```yaml
doctype: meloc@0.1.0/module
name: tic-tac-toe

data:
  - name: board
    type: list(symbol?)
    rules:
      count: 9
    initial-value: repeated-list(none, 9)

selects:
  - name: symbol
    options:
      - cross
      - circle

actions:
  - name: mark
    modifies:
      - board
    do: board//set(position, current-player)
    inputs:
      - name: position
        type: number
        rules:
          is-integer: yes
          min-value: 1
          max-value: 9
    errors:
      - check: is-game-over
        then: expr "The game is over"
      - check: board.get(position) = some
        then: expr "The cell is occupied"

derived:
  - name: current-player
    type: symbol
    formula: if turn.is-odd then symbol.cross else symbol.circle

  - name: turn
    type: number
    formula: board.count-filtered(it = some).add(1)

  - name: is-game-over
    type: assertion
    formula: winner = some or board.all(it = some)

  - name: winner
    type: symbol?
    formula: |
      if line-symbols.exist(
        it = list(symbol.cross, symbol.cross, symbol.cross)
      )
      then symbol.cross
      else if line-symbols.exist(
        it = list(symbol.circle, symbol.circle, symbol.circle)
      )
      then symbol.circle
      else none

  - name: line-symbols
    type: list(list(symbol?))
    formula: line-positions.transform(it.transform(board.get(it)))

static:
  - name: line-positions
    type: list(list(number))
    value: |
      list(
        # horizontal
        list(1, 2, 3),
        list(4, 5, 6),
        list(7, 8, 9),
        # vertical
        list(1, 4, 7),
        list(2, 5, 8),
        list(3, 6, 9),
        # diagonal
        list(1, 5, 9),
        list(3, 5, 7)
      )
```
