use meloc_core::NATIVES;

const FORMULA_SOURCE: &str = concat!(
    include_str!("../src/formula/native.rs"),
    include_str!("../src/formula/evaluator.rs")
);

#[test]
fn every_registered_native_exists_in_runtime() {
    for def in NATIVES {
        let quoted = format!("\"{}\"", def.name);
        assert!(
            FORMULA_SOURCE.contains(&quoted),
            "registry entry {} is not dispatched in formula.rs",
            def.name
        );
    }
}

#[test]
fn registry_has_all_expected_types_and_examples() {
    for def in NATIVES {
        assert!(
            def.signature.contains(" → "),
            "{} has no complete signature",
            def.name
        );
        assert!(!def.summary.is_empty(), "{} has no summary", def.name);
        assert!(!def.example.is_empty(), "{} has no example", def.name);
    }
    for type_name in ["number", "text", "list", "assertion", "constructor"] {
        assert!(
            NATIVES.iter().any(|d| d.type_name == type_name),
            "no natives registered for {type_name}"
        );
    }
}
