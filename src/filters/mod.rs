mod analyze_common;
mod build_runner;
pub mod common;
mod dart_analyze;
mod dart_pub;
mod dart_test;
mod flutter_analyze;
mod flutter_build;
mod flutter_doctor;
mod flutter_pub;
mod flutter_test;
mod pub_common;
mod test_common;

/// Result of filtering a command's output.
pub struct FilterResult {
    /// Compressed output to show to the LLM.
    pub output: String,
    /// Original byte count (stdout + stderr combined).
    pub input_tokens: usize,
    /// Compressed byte count.
    pub output_tokens: usize,
    /// Whether the command succeeded.
    pub success: bool,
}

impl FilterResult {
    /// Create a passthrough result (no compression).
    pub fn passthrough(stdout: &str, stderr: &str) -> Self {
        let combined = format!("{}{}", stdout, stderr);
        let len = combined.len();
        Self {
            output: combined,
            input_tokens: len,
            output_tokens: len,
            success: true,
        }
    }
}

/// Trait that all command filters implement.
pub trait CommandFilter: Send + Sync {
    /// Human-readable name for this filter.
    fn name(&self) -> &'static str;

    /// Check if this filter handles the given command.
    fn matches(&self, cmd_parts: &[&str]) -> bool;

    /// Compress the command's raw output into a token-efficient form.
    fn compress(&self, stdout: &str, stderr: &str, exit_code: i32) -> FilterResult;
}

/// Registry that holds all available filters.
pub struct FilterRegistry {
    filters: Vec<Box<dyn CommandFilter>>,
}

impl FilterRegistry {
    /// Create a new registry with all built-in filters.
    /// Order matters: first match wins. More specific patterns must come
    /// before general ones (e.g. BuildRunnerFilter before FlutterPubFilter,
    /// since "flutter pub run build_runner" matches both).
    pub fn new() -> Self {
        let mut registry = Self {
            filters: Vec::new(),
        };
        registry.register(Box::new(flutter_build::FlutterBuildFilter));
        registry.register(Box::new(flutter_test::FlutterTestFilter));
        registry.register(Box::new(flutter_analyze::FlutterAnalyzeFilter));
        registry.register(Box::new(dart_analyze::DartAnalyzeFilter));
        registry.register(Box::new(dart_test::DartTestFilter));
        registry.register(Box::new(build_runner::BuildRunnerFilter));
        registry.register(Box::new(flutter_doctor::FlutterDoctorFilter));
        registry.register(Box::new(flutter_pub::FlutterPubFilter));
        registry.register(Box::new(dart_pub::DartPubFilter));
        registry
    }

    fn register(&mut self, filter: Box<dyn CommandFilter>) {
        self.filters.push(filter);
    }

    /// Find the first filter that matches the given command.
    pub fn find_filter(&self, cmd_parts: &[&str]) -> Option<&dyn CommandFilter> {
        self.filters
            .iter()
            .find(|f| f.matches(cmd_parts))
            .map(|f| f.as_ref())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_registry_matches_flutter_test() {
        let registry = FilterRegistry::new();
        let filter = registry.find_filter(&["flutter", "test"]);
        assert!(filter.is_some());
        assert_eq!(filter.unwrap().name(), "flutter test");
    }

    #[test]
    fn test_registry_matches_dart_analyze() {
        let registry = FilterRegistry::new();
        let filter = registry.find_filter(&["dart", "analyze"]);
        assert!(filter.is_some());
        assert_eq!(filter.unwrap().name(), "dart analyze");
    }

    #[test]
    fn test_registry_no_match() {
        let registry = FilterRegistry::new();
        let filter = registry.find_filter(&["unknown", "command"]);
        assert!(filter.is_none());
    }

    #[test]
    fn test_passthrough() {
        let result = FilterResult::passthrough("hello", " world");
        assert_eq!(result.output, "hello world");
        assert_eq!(result.input_tokens, result.output_tokens);
    }

    #[test]
    fn test_registry_build_runner_dart_run() {
        let registry = FilterRegistry::new();
        let filter = registry.find_filter(&["dart", "run", "build_runner", "build"]);
        assert!(filter.is_some());
        assert_eq!(filter.unwrap().name(), "build_runner");
    }

    #[test]
    fn test_registry_build_runner_flutter_pub_run() {
        let registry = FilterRegistry::new();
        let filter = registry.find_filter(&["flutter", "pub", "run", "build_runner", "build"]);
        assert!(filter.is_some());
        assert_eq!(
            filter.unwrap().name(),
            "build_runner",
            "build_runner must match before flutter pub"
        );
    }

    #[test]
    fn test_registry_flutter_pub_get() {
        let registry = FilterRegistry::new();
        let filter = registry.find_filter(&["flutter", "pub", "get"]);
        assert!(filter.is_some());
        assert_eq!(filter.unwrap().name(), "flutter pub");
    }

    #[test]
    fn test_registry_dart_pub_get() {
        let registry = FilterRegistry::new();
        let filter = registry.find_filter(&["dart", "pub", "get"]);
        assert!(filter.is_some());
        assert_eq!(filter.unwrap().name(), "dart pub");
    }

    /// Verify the token accounting contract across all 9 filters:
    /// 1. input_tokens == stdout.len() + stderr.len()
    /// 2. output_tokens == output.len()
    /// 3. output_tokens <= input_tokens (compression never inflates)
    #[test]
    fn test_token_accounting_all_filters() {
        let registry = FilterRegistry::new();

        // (cmd_parts, fixture_stdout, exit_code)
        let cases: Vec<(&[&str], &str, i32)> = vec![
            (
                &["flutter", "analyze"],
                include_str!("../../fixtures/flutter_analyze_issues.txt"),
                2,
            ),
            (
                &["dart", "analyze"],
                include_str!("../../fixtures/dart_analyze_issues.txt"),
                2,
            ),
            (
                &["flutter", "test"],
                include_str!("../../fixtures/flutter_test_all_passed.txt"),
                0,
            ),
            (
                &["dart", "test"],
                include_str!("../../fixtures/dart_test_all_passed.txt"),
                0,
            ),
            (
                &["flutter", "build", "apk"],
                include_str!("../../fixtures/flutter_build_apk_success.txt"),
                0,
            ),
            (
                &["dart", "run", "build_runner", "build"],
                include_str!("../../fixtures/build_runner_success.txt"),
                0,
            ),
            (
                &["flutter", "doctor"],
                include_str!("../../fixtures/flutter_doctor_ok.txt"),
                0,
            ),
            (
                &["flutter", "pub", "get"],
                include_str!("../../fixtures/flutter_pub_changes.txt"),
                0,
            ),
            (
                &["dart", "pub", "get"],
                include_str!("../../fixtures/dart_pub_changes.txt"),
                0,
            ),
        ];

        for (cmd_parts, stdout, exit_code) in &cases {
            let filter = registry
                .find_filter(cmd_parts)
                .unwrap_or_else(|| panic!("no filter for {:?}", cmd_parts));

            let stderr = "";
            let result = filter.compress(stdout, stderr, *exit_code);

            assert_eq!(
                result.input_tokens,
                stdout.len() + stderr.len(),
                "{}: input_tokens mismatch",
                filter.name()
            );
            assert_eq!(
                result.output_tokens,
                result.output.len(),
                "{}: output_tokens mismatch",
                filter.name()
            );
            assert!(
                result.output_tokens <= result.input_tokens,
                "{}: output ({}) > input ({})",
                filter.name(),
                result.output_tokens,
                result.input_tokens
            );
        }

        // Also verify passthrough invariants
        let pt = FilterResult::passthrough("hello", "world");
        assert_eq!(pt.input_tokens, pt.output_tokens);
        assert_eq!(pt.input_tokens, "helloworld".len());
    }
}
