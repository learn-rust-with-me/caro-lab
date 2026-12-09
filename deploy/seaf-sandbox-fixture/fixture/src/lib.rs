#[test]
fn known_arithmetic() {
    assert_eq!(41_u32.saturating_add(1), 42);
    assert_eq!(u32::MAX.saturating_add(1), u32::MAX);
}
