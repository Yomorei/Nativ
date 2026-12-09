use nativ::modules::snapshot;

#[test]
fn current_process_modules() {
    let modules = snapshot(std::process::id()).unwrap();

    assert!(!modules.is_empty());

    assert!(
        modules
            .iter()
            .any(|module| { module.name.eq_ignore_ascii_case("kernel32.dll") })
    );

    assert!(
        modules
            .iter()
            .all(|module| { !module.name.is_empty() && module.path.is_absolute() })
    );
}

#[test]
fn reject_zero_process_id() {
    assert!(snapshot(0).is_err());
}
