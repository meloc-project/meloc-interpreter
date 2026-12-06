//! WebAssembly bindings for the Meloc core interpreter.
//!
//! JS API:
//!   - `parseModule(source: string): WasmModule`
//!   - `evaluate(formula: string): string`
//!   - `module.execute(inputs?: Record<string, string>): string`

use js_sys::{Object, Reflect};
use meloc_core::{
    evaluate_formula, execute_module, parse_module, validate_module, EvalContext, Module,
};
use std::collections::BTreeMap;
use wasm_bindgen::prelude::*;

fn js_error(err: impl std::fmt::Display) -> JsValue {
    JsValue::from_str(&err.to_string())
}

/// A parsed and validated Meloc module.
#[wasm_bindgen]
pub struct WasmModule {
    inner: Module,
}

#[wasm_bindgen]
impl WasmModule {
    /// Parse and validate a `.meloc` document from a string.
    #[wasm_bindgen(js_name = parseModule)]
    pub fn parse_module(source: &str) -> Result<WasmModule, JsValue> {
        let inner = parse_module(source).map_err(js_error)?;
        validate_module(&inner).map_err(js_error)?;
        Ok(WasmModule { inner })
    }

    /// Module name as declared in the document.
    #[wasm_bindgen(getter)]
    pub fn name(&self) -> String {
        self.inner.name.clone()
    }

    /// Doctype as declared in the document.
    #[wasm_bindgen(getter)]
    pub fn doctype(&self) -> String {
        self.inner.doctype.clone()
    }

    /// Number of declared inputs.
    #[wasm_bindgen(js_name = inputCount, getter)]
    pub fn input_count(&self) -> usize {
        self.inner.inputs.len()
    }

    /// Name of the input at `index`, or `undefined` if out of range.
    #[wasm_bindgen(js_name = inputName)]
    pub fn input_name(&self, index: usize) -> Option<String> {
        self.inner.inputs.get(index).map(|i| i.name.clone())
    }

    /// Declared output type expression, if the module has an output.
    #[wasm_bindgen(js_name = outputType, getter)]
    pub fn output_type(&self) -> Option<String> {
        self.inner.output.as_ref().map(|o| o.type_expr.clone())
    }

    /// Execute the module with optional input values.
    ///
    /// `inputs` is a JS object mapping input names to Meloc expression strings,
    /// for example `{ person: '"Ada"', flag: 'yes' }`.
    pub fn execute(&self, inputs: JsValue) -> Result<String, JsValue> {
        let mut provided = BTreeMap::new();

        if !inputs.is_undefined() && !inputs.is_null() {
            if !inputs.is_object() {
                return Err(JsValue::from_str("inputs must be an object"));
            }
            let object = Object::from(inputs);
            let keys = Object::keys(&object);
            for index in 0..keys.length() {
                let key = keys
                    .get(index)
                    .as_string()
                    .ok_or_else(|| JsValue::from_str("input names must be strings"))?;
                let value = Reflect::get(&object, &JsValue::from_str(&key))?;
                let raw = value
                    .as_string()
                    .ok_or_else(|| JsValue::from_str("input values must be Meloc expression strings"))?;
                provided.insert(key, raw);
            }
        }

        let result = execute_module(&self.inner, &provided).map_err(js_error)?;
        Ok(result
            .output
            .map(|value| value.to_meloc())
            .unwrap_or_default())
    }
}

/// Evaluate one Meloc formula and return its value in Meloc syntax.
#[wasm_bindgen]
pub fn evaluate(formula: &str) -> Result<String, JsValue> {
    let ctx = EvalContext::new(BTreeMap::new());
    let value = evaluate_formula(formula, &ctx).map_err(js_error)?;
    Ok(value.to_meloc())
}
