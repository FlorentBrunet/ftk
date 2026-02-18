# FTK — How to Add a New Command Filter

## Steps

### 1. Create the filter module

Create `src/filters/my_command.rs`:

```rust
use super::{CommandFilter, FilterResult};

pub struct MyCommandFilter;

impl CommandFilter for MyCommandFilter {
    fn name(&self) -> &'static str {
        "my command"
    }

    fn matches(&self, cmd_parts: &[&str]) -> bool {
        cmd_parts.len() >= 2
            && cmd_parts[0] == "flutter"
            && cmd_parts[1] == "mycommand"
    }

    fn compress(&self, stdout: &str, stderr: &str, exit_code: i32) -> FilterResult {
        let combined = format!("{}{}", stdout, stderr);
        let input_tokens = combined.len();

        // Apply compression logic here using common utilities:
        // let cleaned = common::strip_ansi(&combined);
        // let stripped = common::strip_progress_lines(&cleaned);
        // ... parse and summarize ...

        let output = format!("my command: summary here\n");
        FilterResult {
            output_tokens: output.len(),
            output,
            input_tokens,
            success: exit_code == 0,
        }
    }
}
```

### 2. Register in the module

In `src/filters/mod.rs`:
- Add `mod my_command;` at the top
- Add `registry.register(Box::new(my_command::MyCommandFilter));` in `FilterRegistry::new()`

### 3. Create fixture files

Capture real command output and save to `fixtures/`:
- `fixtures/my_command_success.txt` — typical successful output
- `fixtures/my_command_error.txt` — output with errors
- `fixtures/my_command_edge.txt` — edge cases (empty output, huge output, etc.)

To capture real output:
```bash
flutter mycommand 2>&1 | tee fixtures/my_command_success.txt
```

### 4. Add tests

In the filter module, add unit tests using fixtures:

```rust
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_success() {
        let input = include_str!("../../fixtures/my_command_success.txt");
        let result = MyCommandFilter.compress(input, "", 0);
        assert!(result.success);
        assert!(result.output_tokens < result.input_tokens);
    }
}
```

Add snapshot tests for exact output validation:

```rust
#[test]
fn snapshot_success() {
    let input = include_str!("../../fixtures/my_command_success.txt");
    let result = MyCommandFilter.compress(input, "", 0);
    insta::assert_snapshot!(result.output);
}
```

### 5. Update the hook script

In `hooks/ftk-rewrite.sh`, add a pattern match for the new command:

```bash
elif echo "$MATCH_CMD" | grep -qE '^flutter[[:space:]]+mycommand([[:space:]]|$)'; then
  REWRITTEN="${ENV_PREFIX}ftk ${MATCH_CMD}"
```

### 6. Run tests

```bash
cargo test
cargo insta review   # Review snapshot changes
```

## Compression Guidelines

- **Always strip ANSI codes** — use `common::strip_ansi()`
- **One-line summary first** — `"command: STATUS (key metrics)"`
- **Errors below** — file:line format, with minimal context
- **Use relative paths** — strip project root prefix
- **Group by severity** — errors first, then warnings, then info
- **Deduplicate** — "warning X (3 occurrences)" instead of repeating
