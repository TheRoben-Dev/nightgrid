//! Small wording helpers shared by messages the user reads.

/// `1` → "1 day", `3` → "3 days" (also for 0 and negatives: "0 days").
pub fn days(n: i64) -> String {
    format!("{n} day{}", if n == 1 { "" } else { "s" })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn days_is_singular_only_for_one() {
        assert_eq!(days(1), "1 day");
        assert_eq!(days(0), "0 days");
        assert_eq!(days(12), "12 days");
    }
}
