//! Order in which properties are calculated (spec §6.7).
//!
//! Properties may be declared in any order: each one is calculated after the
//! properties of the same field that its formula uses.

use super::parser::{Expr, parse_formula};
use crate::error::{ErrorCode, MelocDiagnostic, Result};
use std::collections::BTreeMap;

/// Returns the positions of `properties`, given as name and formulas, in the
/// order in which they must be calculated. `field` is only used in errors.
pub(crate) fn calculation_order(
    field: &str,
    properties: &[(&str, Vec<&str>)],
) -> Result<Vec<usize>> {
    let positions: BTreeMap<&str, usize> = properties
        .iter()
        .enumerate()
        .map(|(position, (name, _))| (*name, position))
        .collect();
    let uses: Vec<Vec<usize>> = properties
        .iter()
        .map(|(_, formulas)| {
            let mut used = Vec::new();
            // an incorrect formula is reported by the type checker
            for expr in formulas.iter().flat_map(|f| parse_formula(f)) {
                collect_properties(&expr, &mut |name| {
                    used.extend(positions.get(name));
                });
            }
            used
        })
        .collect();

    let names: Vec<&str> = properties.iter().map(|(name, _)| *name).collect();
    dependency_order(&names, &uses).map_err(|cycle| {
        MelocDiagnostic::new(
            ErrorCode::DeclarationCircularDependency,
            format!("a property cannot depend on itself: {}", cycle.join(" → ")),
        )
        .within(&format!("{field} '{}'", cycle[0]))
    })
}

/// Sorts elements so that each one goes after those it uses, given by position.
/// When that is impossible, returns the names that form the cycle.
pub(crate) fn dependency_order<'a>(
    names: &[&'a str],
    uses: &[Vec<usize>],
) -> std::result::Result<Vec<usize>, Vec<&'a str>> {
    let mut order = Vec::new();
    let mut done = vec![false; names.len()];
    for start in 0..names.len() {
        // depth-first search: the path holds each position and its next use
        let mut path = vec![(start, 0)];
        while let Some((position, next)) = path.last_mut() {
            let position = *position;
            if done[position] {
                path.pop();
                continue;
            }
            let Some(&used) = uses[position].get(*next) else {
                done[position] = true;
                order.push(position);
                path.pop();
                continue;
            };
            *next += 1;
            if let Some(first) = path.iter().position(|(p, _)| *p == used) {
                return Err(path[first..]
                    .iter()
                    .map(|(p, _)| *p)
                    .chain([used])
                    .map(|p| names[p])
                    .collect());
            }
            path.push((used, 0));
        }
    }
    Ok(order)
}

/// The names of the structures that a formula builds.
pub(crate) fn constructor_names(formula: &str) -> Vec<String> {
    let mut names = Vec::new();
    if let Ok(expr) = parse_formula(formula) {
        walk(&expr, &mut |expr| {
            if let Expr::StructureConstructor { name, .. } = expr {
                names.push(name.clone());
            }
        });
    }
    names
}

/// The names of the properties that a formula uses.
pub(crate) fn property_names(formula: &str) -> Vec<String> {
    let mut names = Vec::new();
    if let Ok(expr) = parse_formula(formula) {
        collect_properties(&expr, &mut |name| names.push(name.to_string()));
    }
    names
}

fn collect_properties(expr: &Expr, found: &mut impl FnMut(&str)) {
    walk(expr, &mut |expr| {
        if let Expr::Property(name) = expr {
            found(name);
        }
    });
}

/// Visits an expression and all the ones inside it.
fn walk(expr: &Expr, visit: &mut impl FnMut(&Expr)) {
    visit(expr);
    match expr {
        Expr::Literal(_) | Expr::Property(_) => {}
        Expr::InterpolatedText(items) | Expr::ListConstructor(items) => {
            for item in items {
                walk(item, visit);
            }
        }
        Expr::PropertyAccess { base, .. } | Expr::Not(base) => walk(base, visit),
        Expr::MethodCall { base, args, .. } => {
            walk(base, visit);
            for (_, arg) in args {
                walk(arg, visit);
            }
        }
        Expr::StructureConstructor { args, .. } => {
            for (_, arg) in args {
                walk(arg, visit);
            }
        }
        Expr::If {
            cond,
            then_branch,
            else_branch,
        } => {
            for part in [cond, then_branch, else_branch] {
                walk(part, visit);
            }
        }
        Expr::Binary { left, right, .. } => {
            walk(left, visit);
            walk(right, visit);
        }
    }
}
