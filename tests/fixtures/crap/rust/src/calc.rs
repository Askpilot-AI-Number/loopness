//! A fixture of loopness: the CC and the coverage of each function (SC255, SC256).

pub fn grade(score: u32) -> &'static str {
    if score >= 90 {
        "A"
    } else if score >= 80 {
        "B"
    } else {
        "C"
    }
}

pub fn total(items: &[Option<u32>]) -> u32 {
    let price = |item: &Option<u32>| item.unwrap_or(0);
    let mut sum = 0;
    for item in items {
        if item.is_some() {
            sum += price(item);
        }
    }
    sum
}

pub struct Cart;

impl Cart {
    pub fn add(&self, ready: bool, mut count: u32) -> u32 {
        while count > 0 && ready {
            count -= 1;
        }
        count
    }

    pub fn kind(&self, value: u32) -> &'static str {
        match value {
            1 => "one",
            2 => "two",
            _ => "many",
        }
    }
}

pub fn unused(flag: bool) -> u32 {
    if flag || false { 1 } else { 0 }
}
