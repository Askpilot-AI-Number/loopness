use billing::total;

#[test]
fn a_total_with_no_discount() {
    assert_eq!(total(&[100, 250], 0), 350);
}

#[test]
fn a_total_with_a_discount() {
    assert_eq!(total(&[200], 25), 150);
}

#[test]
fn a_discount_above_100_is_100() {
    assert_eq!(total(&[200], 150), 0);
}
