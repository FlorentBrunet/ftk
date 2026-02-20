/// Extract a display category from a command string.
///
/// Groups build_runner variants under a single "build_runner" label.
/// Other commands use their first two words (e.g., "flutter test").
pub fn command_category(cmd: &str) -> String {
    let parts: Vec<&str> = cmd.split_whitespace().collect();
    match parts.as_slice() {
        // build_runner variants → unified label
        ["dart", "run", "build_runner", ..] => "build_runner".into(),
        ["dart", "pub", "run", "build_runner", ..] => "build_runner".into(),
        ["flutter", "pub", "run", "build_runner", ..] => "build_runner".into(),
        // Standard: first 2 words
        [tool, sub, ..] => format!("{} {}", tool, sub),
        [single] => (*single).to_string(),
        [] => "unknown".into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_flutter_test() {
        assert_eq!(
            command_category("flutter test lib/foo_test.dart"),
            "flutter test"
        );
    }

    #[test]
    fn test_build_runner_dart_run() {
        assert_eq!(
            command_category("dart run build_runner build --delete-conflicting-outputs"),
            "build_runner"
        );
    }

    #[test]
    fn test_build_runner_dart_pub_run() {
        assert_eq!(
            command_category("dart pub run build_runner build"),
            "build_runner"
        );
    }

    #[test]
    fn test_build_runner_flutter_pub_run() {
        assert_eq!(
            command_category("flutter pub run build_runner build"),
            "build_runner"
        );
    }

    #[test]
    fn test_single_word() {
        assert_eq!(command_category("flutter"), "flutter");
    }

    #[test]
    fn test_empty() {
        assert_eq!(command_category(""), "unknown");
    }
}
