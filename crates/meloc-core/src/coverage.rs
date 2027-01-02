//! The cases of a module that none of its tests covers (spec §4.12).
//!
//! The formulas are recorded while the tests run: what each condition resolves
//! to, and whether each comparison is calculated exactly at its limit. This is
//! a help for authors: a module with untested cases is valid.

use crate::error::{MelocDiagnostic, Result};
use crate::execution::check_tests;
use crate::formula::order::property_names;
use crate::formula::parser::{BinOp, Expr, parse_formula, parts};
use crate::formula::types::Type;
use crate::model::{Calculation, Module, Test};
use crate::validation::validate_module_with_statics;
use crate::value::RuntimeValue;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::sync::{Arc, Mutex, MutexGuard};

/// A case that no test covers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UntestedCase {
    /// The formula that has the case, such as `derived 'total'`.
    pub place: String,
    pub message: String,
}

impl fmt::Display for UntestedCase {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.place, self.message)
    }
}

/// What happened in a condition or a comparison.
#[derive(Debug, Default, Clone, Copy)]
struct Seen {
    yes: bool,
    no: bool,
    /// Both sides of the comparison were equal.
    limit: bool,
}

#[derive(Debug, Default)]
struct Records {
    /// Each formula by its place. It is parsed only once, so its expressions
    /// can be identified by their address.
    formulas: BTreeMap<String, Arc<Expr>>,
    seen: BTreeMap<usize, Seen>,
    /// The results of each property that can be an assertion, by its place.
    answers: BTreeMap<String, BTreeSet<&'static str>>,
    /// The options used in each `result-by-option`, by its place.
    options: BTreeMap<String, BTreeSet<String>>,
    /// The places whose result is checked by the current test.
    checked: BTreeSet<String>,
}

/// Records the cases of the formulas while they are evaluated.
#[derive(Debug, Default)]
pub struct Recorder(Mutex<Records>);

impl Recorder {
    fn records(&self) -> MutexGuard<'_, Records> {
        self.0.lock().expect("no evaluation panics while recording")
    }

    /// The parsed formula of a place, if the current test checks its result.
    pub(crate) fn formula(
        &self,
        property: &str,
        place: &str,
        source: &str,
    ) -> Result<Option<Arc<Expr>>> {
        let mut records = self.records();
        if !records.checked.contains(property) {
            return Ok(None);
        }
        if let Some(expr) = records.formulas.get(place) {
            return Ok(Some(expr.clone()));
        }
        let expr = Arc::new(parse_formula(source)?);
        records.formulas.insert(place.to_string(), expr.clone());
        Ok(Some(expr))
    }

    pub(crate) fn option(&self, property: &str, option: &str) {
        let mut records = self.records();
        if records.checked.contains(property) {
            let options = records.options.entry(property.to_string()).or_default();
            options.insert(option.to_string());
        }
    }

    /// Records the result of a property, if the current test checks it.
    pub(crate) fn answer(&self, property: &str, result: &RuntimeValue) {
        let answer = match result {
            RuntimeValue::Assertion(true) => "yes",
            RuntimeValue::Assertion(false) => "no",
            RuntimeValue::None => "none",
            _ => return,
        };
        let mut records = self.records();
        if records.checked.contains(property) {
            let answers = records.answers.entry(property.to_string()).or_default();
            answers.insert(answer);
        }
    }

    pub(crate) fn condition(&self, condition: &Expr, result: bool) {
        let mut records = self.records();
        let seen = records.seen.entry(address(condition)).or_default();
        if result {
            seen.yes = true;
        } else {
            seen.no = true;
        }
    }

    pub(crate) fn comparison(&self, comparison: &Expr, is_limit: bool) {
        let mut records = self.records();
        records.seen.entry(address(comparison)).or_default().limit |= is_limit;
    }

    /// Prepares the record of a test. A formula only counts as tested when its
    /// result is checked, directly or through the properties that use it.
    pub(crate) fn start_test(&self, module: &Module, test: &Test) {
        let mut pending: Vec<&str> = Vec::new();
        let mut checked = BTreeSet::new();
        let mut names: Vec<String> = (test.expected_derived.iter())
            .map(|(name, _)| name.clone())
            .collect();
        if let (Some(_), Some(output)) = (&test.expected_output, &module.output) {
            checked.insert("output".to_string());
            pending.push(&output.formula);
        }
        loop {
            names.extend(pending.drain(..).flat_map(property_names));
            let Some(name) = names.pop() else { break };
            if let Some(derived) = module.derived.iter().find(|d| d.name == name)
                && checked.insert(format!("derived '{name}'"))
            {
                pending = derived.calculation.formulas();
            }
        }
        self.records().checked = checked;
    }
}

fn address(expr: &Expr) -> usize {
    std::ptr::from_ref(expr).addr()
}

/// Returns the cases that no test covers, or the error of an invalid module.
/// The values of the static properties never change, so they have no cases.
pub fn untested_cases(module: &Module) -> Result<Vec<UntestedCase>> {
    let statics = validate_module_with_statics(module)?;
    let recorder = Arc::new(Recorder::default());
    check_tests(module, &statics, Some(&recorder)).map_err(MelocDiagnostic::in_module)?;
    let records = recorder.records();

    let mut cases = Vec::new();
    for derived in &module.derived {
        let place = format!("derived '{}'", derived.name);
        match &derived.calculation {
            Calculation::Formula(_) => records.report(&place, &mut cases),
            Calculation::ResultByOption(table) => {
                let Some(used) = records.options.get(&place) else {
                    cases.push(unchecked(&place));
                    continue;
                };
                for (option, _) in &table.results {
                    if used.contains(option) {
                        records.report(&format!("{place}, result '{option}'"), &mut cases);
                    } else {
                        cases.push(UntestedCase {
                            place: place.clone(),
                            message: format!("'{}' is never '{option}'", table.property),
                        });
                    }
                }
            }
        }
        records.report_answers(&place, &derived.type_expr, &mut cases);
    }
    if let Some(output) = &module.output {
        records.report("output", &mut cases);
        records.report_answers("output", &output.type_expr, &mut cases);
    }
    Ok(cases)
}

fn unchecked(place: &str) -> UntestedCase {
    UntestedCase {
        place: place.to_string(),
        message: "no test checks its result".to_string(),
    }
}

impl Records {
    fn report(&self, place: &str, cases: &mut Vec<UntestedCase>) {
        match self.formulas.get(place) {
            Some(expr) => self.visit(place, expr, cases),
            None => cases.push(unchecked(place)),
        }
    }

    /// Adds the answers that an assertion never gives.
    fn report_answers(&self, place: &str, type_expr: &str, cases: &mut Vec<UntestedCase>) {
        let possible: &[&str] = match Type::parse(type_expr) {
            Type::Assertion => &["yes", "no"],
            Type::Optional(inner) if *inner == Type::Assertion => &["yes", "no", "none"],
            _ => return,
        };
        // without answers, it is already reported as unchecked
        let Some(seen) = self.answers.get(place) else {
            return;
        };
        for answer in possible.iter().filter(|answer| !seen.contains(*answer)) {
            cases.push(UntestedCase {
                place: place.to_string(),
                message: format!("its result is never {answer}"),
            });
        }
    }

    /// Adds the untested cases of an expression. What is inside a branch that
    /// is never used is only a consequence, so it is not reported.
    fn visit(&self, place: &str, expr: &Expr, cases: &mut Vec<UntestedCase>) {
        let mut add = |message: String| {
            cases.push(UntestedCase {
                place: place.to_string(),
                message,
            });
        };
        match expr {
            Expr::If {
                cond,
                then_branch,
                else_branch,
            } => {
                let Some(seen) = self.seen.get(&address(cond)).filter(|s| s.yes || s.no) else {
                    add(format!("'{cond}' is never calculated"));
                    return;
                };
                for (is_used, answer) in [(seen.yes, "yes"), (seen.no, "no")] {
                    if !is_used {
                        add(format!("'{cond}' is never {answer}"));
                    }
                }
                self.visit(place, cond, cases);
                for (is_used, branch) in [(seen.yes, then_branch), (seen.no, else_branch)] {
                    if is_used {
                        self.visit(place, branch, cases);
                    }
                }
                return;
            }
            Expr::Binary {
                op: BinOp::Gt | BinOp::Gte | BinOp::Lt | BinOp::Lte,
                left,
                right,
            } => match self.seen.get(&address(expr)) {
                None => {
                    add(format!("'{expr}' is never calculated"));
                    return;
                }
                Some(seen) if !seen.limit => add(format!(
                    "'{expr}' is never tested at its limit, when '{left}' is equal to '{right}'"
                )),
                Some(_) => {}
            },
            _ => {}
        }
        for part in parts(expr) {
            self.visit(place, part, cases);
        }
    }
}
