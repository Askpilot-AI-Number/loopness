//! The billing service of the sample project of loopness.

/// The total of `prices` in cents, after a discount in percent. A discount above 100 is 100.
pub fn total(prices: &[u64], discount: u64) -> u64 {
    let sum: u64 = prices.iter().sum();
    sum - sum * discount.min(100) / 100
}
