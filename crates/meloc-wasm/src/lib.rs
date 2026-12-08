//! WebAssembly bindings for the Meloc core interpreter.

use js_sys::{Object, Reflect};
use meloc_core::{EvalContext, Module, evaluate_formula, execute_module, parse_module, validate_module};
use std::collections::BTreeMap;
use wasm_bindgen::prelude::*;

fn js_error(err: impl std::fmt::Display) -> JsValue {
    JsValue::from_str(&err.to_string())
}

#[wasm_bindgen]
pub struct WasmModule {
    inner: Module,
}

#[wasm_bindgen]
impl WasmModule {
    #[wasm_bindgen(js_name = parseModule)]
    pub fn parse_module(source: &str) -> Result<WasmModule, JsValue> {
        let inner = parse_module(source).map_err(js_error)?;
        validate_module(&inner).map_err(js_error)?;
        Ok(WasmModule { inner })
    }

    #[wasm_bindgen(getter)]
    pub fn name(&self) -> String {
        self.inner.name.clone()
    }

    #[wasm_bindgen(getter)]
    pub fn doctype(&self) -> String {
        self.inner.doctype.clone()
    }

    #[wasm_bindgen(js_name = inputCount, getter)]
    pub fn input_count(&self) -> usize {
        self.inner.inputs.len()
    }

    #[wasm_bindgen(js_name = inputName)]
    pub fn input_name(&self, index: usize) -> Option<String> {
        self.inner.inputs.get(index).map(|i| i.name.clone())
    }

    #[wasm_bindgen(js_name = outputType, getter)]
    pub fn output_type(&self) -> Option<String> {
        self.inner.output.as_ref().map(|o| o.type_expr.clone())
    }

    /// `inputs` maps input names to Meloc expression strings.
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

#[wasm_bindgen]
pub fn evaluate(formula: &str) -> Result<String, JsValue> {
    let ctx = EvalContext::new(BTreeMap::new());
    let value = evaluate_formula(formula, &ctx).map_err(js_error)?;
    Ok(value.to_meloc())
}
