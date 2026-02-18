/// Estimate token count from text using character-count heuristic.
/// Consistent with RTK's approach — roughly 1 token ≈ 4 characters for English.
pub fn count_tokens(text: &str) -> usize {
    text.len()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_empty() {
        assert_eq!(count_tokens(""), 0);
    }

    #[test]
    fn test_counts_bytes() {
        assert_eq!(count_tokens("hello"), 5);
    }
}
