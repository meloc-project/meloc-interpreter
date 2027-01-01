//! The Meloc interpreter for web browsers, compiled to WebAssembly.
//!
//! The page writes a request in the memory of the module and reads a JSON
//! answer from it, so no binding generator is needed:
//!
//! ```text
//! cargo build --release --target wasm32-unknown-unknown -p meloc-web
//! ```

use meloc_core::{MelocDiagnostic, Module, RuntimeValue, execute_module, parse_module};
use std::collections::BTreeMap;

/// Reserves memory for a request of `length` bytes.
#[unsafe(no_mangle)]
pub extern "C" fn reserve(length: usize) -> *mut u8 {
    Box::into_raw(vec![0u8; length].into_boxed_slice()).cast()
}

/// Answers a request and frees it. The answer starts with its length, in four
/// little-endian bytes, and MUST be freed with `release`.
///
/// # Safety
/// `request` must come from `reserve`, called with the same `length`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn run(request: *mut u8, length: usize) -> *mut u8 {
    let request = unsafe { Box::from_raw(std::ptr::slice_from_raw_parts_mut(request, length)) };
    let answer = answer(&String::from_utf8_lossy(&request));
    let mut bytes = (answer.len() as u32).to_le_bytes().to_vec();
    bytes.extend(answer.into_bytes());
    Box::into_raw(bytes.into_boxed_slice()).cast()
}

/// Frees an answer of `length` bytes, including the four of its length.
///
/// # Safety
/// `answer` must come from `run`, and it must not be used again.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn release(answer: *mut u8, length: usize) {
    drop(unsafe { Box::from_raw(std::ptr::slice_from_raw_parts_mut(answer, length)) });
}

/// Executes a module. The request has its source, and the name and the value of
/// each input, separated by null characters.
pub fn answer(request: &str) -> String {
    let mut parts = request.split('\0');
    let source = parts.next().unwrap_or_default();
    let mut inputs = BTreeMap::new();
    while let (Some(name), Some(value)) = (parts.next(), parts.next()) {
        inputs.insert(name.to_string(), value.to_string());
    }
    let module = match parse_module(source) {
        Ok(module) => module,
        // its inputs are unknown, so the page keeps the ones it had
        Err(err) => return format!("{{{}}}", describe_error(&err)),
    };
    let result = match execute_module(&module, &inputs) {
        Ok(result) => match result.output {
            Some(RuntimeValue::Text(text)) => format!("\"output\":{}", json(&text)),
            Some(value) => format!("\"output\":{}", json(&value.to_meloc())),
            None => "\"output\":null".to_string(),
        },
        Err(err) => describe_error(&err),
    };
    format!(
        "{{{result},\"module\":{},\"inputs\":[{}],\"example\":{{{}}}}}",
        describe_module(&module),
        describe_inputs(&module),
        describe_example(&module)
    )
}

/// The whole error, and the parts of each one for the pages that show them in
/// another way.
fn describe_error(err: &MelocDiagnostic) -> String {
    let errors: Vec<String> = err
        .all()
        .map(|err| {
            format!(
                "{{\"code\":{},\"place\":{},\"message\":{}}}",
                json(err.code.as_str()),
                json_or_null(err.place.as_deref()),
                json(&err.message)
            )
        })
        .collect();
    format!(
        "\"error\":{},\"errors\":[{}]",
        json(&err.to_string()),
        errors.join(",")
    )
}

fn describe_module(module: &Module) -> String {
    format!(
        "{{\"name\":{},\"label\":{},\"intention\":{}}}",
        json(&module.name),
        json(module.display_name.as_ref().unwrap_or(&module.name)),
        json_or_null(module.intention.as_deref())
    )
}

fn describe_inputs(module: &Module) -> String {
    let inputs: Vec<String> = module
        .inputs
        .iter()
        .map(|input| {
            let select = input.type_expr.trim().trim_end_matches('?');
            let options: Vec<String> = module
                .selects
                .iter()
                .filter(|s| s.name == select)
                .flat_map(|s| {
                    s.options.iter().map(|option| {
                        let label = s
                            .display_names
                            .iter()
                            .flatten()
                            .find(|(name, _)| name == option)
                            .map_or(option, |(_, label)| label);
                        let value = format!("{}.{option}", s.name);
                        format!("{{\"value\":{},\"label\":{}}}", json(&value), json(label))
                    })
                })
                .collect();
            format!(
                "{{\"name\":{},\"label\":{},\"type\":{},\"intention\":{},\"options\":[{}]}}",
                json(&input.name),
                json(input.display_name.as_ref().unwrap_or(&input.name)),
                json(input.type_expr.trim()),
                json_or_null(input.intention.as_deref()),
                options.join(",")
            )
        })
        .collect();
    inputs.join(",")
}

/// The inputs of the first test, to fill in a form. Texts have no quotes, and
/// the rest are written as in Meloc. A module that is not valid has no example.
fn describe_example(module: &Module) -> String {
    let Some(test) = module.tests.first() else {
        return String::new();
    };
    let inputs = test.inputs.iter().cloned().collect();
    let Ok(result) = execute_module(module, &inputs) else {
        return String::new();
    };
    let values: Vec<String> = result
        .inputs
        .iter()
        .filter_map(|(name, value)| {
            let value = match value {
                RuntimeValue::None => return None,
                RuntimeValue::Text(text) => text.clone(),
                value => value.to_meloc(),
            };
            Some(format!("{}:{}", json(name), json(&value)))
        })
        .collect();
    values.join(",")
}

fn json_or_null(text: Option<&str>) -> String {
    text.map_or("null".to_string(), json)
}

fn json(text: &str) -> String {
    let mut out = String::from("\"");
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            c if c < ' ' => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const MODULE: &str = "doctype: meloc@0.1.0/module\nname: t\ninputs:\n  -\n    name: kind\n    display-name: Tipo\n    type: customer?\nselects:\n  -\n    name: customer\n    options:\n      - regular\n      - member\n    display-names:\n      regular: Normal\n      member: Socio\noutput:\n  type: text\n  formula: if kind = some then \"a\\n\\\"{kind}\\\"\" else \"none\"\n";

    #[test]
    fn answers_with_the_output_and_the_inputs() {
        assert_eq!(
            answer(&format!("{MODULE}\0kind\0customer.member")),
            "{\"output\":\"a\\u000a\\\"member\\\"\",\"module\":{\"name\":\"t\",\"label\":\"t\",\"intention\":null},\"inputs\":[{\"name\":\"kind\",\"label\":\"Tipo\",\"type\":\"customer?\",\"intention\":null,\"options\":[{\"value\":\"customer.regular\",\"label\":\"Normal\"},{\"value\":\"customer.member\",\"label\":\"Socio\"}]}],\"example\":{}}"
        );
        assert!(answer(MODULE).starts_with("{\"output\":\"none\""));
    }

    #[test]
    fn answers_with_the_inputs_of_the_first_test() {
        let module = "doctype: meloc@0.1.0/module\nname: t\ninputs:\n  -\n    name: who\n    type: text\n  -\n    name: age\n    type: number\n  -\n    name: note\n    type: text?\noutput:\n  type: text\n  formula: if age > 0 or note = some then who else \"-\"\ntests:\n  -\n    inputs:\n      who: \"A \\\"b\\\"\"\n      age: 3.50\n    expected-output: \"A \\\"b\\\"\"\n  -\n    inputs:\n      who: \"C\"\n      age: 4\n    expected-output: \"C\"\n";
        // also when the values of the request are missing
        let result = answer(module);
        assert!(result.contains("input/missing"), "{result}");
        let example = "\"example\":{\"age\":\"3.5\",\"who\":\"A \\\"b\\\"\"}}";
        assert!(result.ends_with(example), "{result}");
        // a module that fails its tests has no example
        let result = answer(&module.replace("expected-output: \"C\"", "expected-output: \"D\""));
        assert!(result.ends_with("\"example\":{}}"), "{result}");
    }

    #[test]
    fn answers_with_the_error() {
        // the inputs are known when the module can be read
        let error = answer(&format!("{MODULE}\0kind\0customer.other"));
        assert!(error.starts_with("{\"error\":\"error["), "{error}");
        assert!(error.contains("\"place\":\"input 'kind'\""), "{error}");
        assert!(error.contains("\"inputs\":[{"), "{error}");
        let error = answer("name: t");
        assert!(error.contains("field/doctype-not-first"), "{error}");
        assert!(!error.contains("inputs"), "{error}");
    }

    #[test]
    fn a_request_goes_through_the_memory() {
        let request = MODULE.as_bytes();
        unsafe {
            let memory = reserve(request.len());
            std::ptr::copy_nonoverlapping(request.as_ptr(), memory, request.len());
            let result = run(memory, request.len());
            let length = u32::from_le_bytes(*result.cast::<[u8; 4]>()) as usize;
            let text = std::slice::from_raw_parts(result.add(4), length);
            assert_eq!(std::str::from_utf8(text).unwrap(), answer(MODULE));
            release(result, length + 4);
        }
    }
}
