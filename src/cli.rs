pub fn print_help() {
    println!(
        "\
ftk {} — Flutter Token Killer
CLI proxy that reduces LLM token consumption for Flutter/Dart commands.

USAGE:
    ftk <flutter|dart> [args...]   Run command with compressed output
    ftk init [--global]            Install PATH shims for Flutter/Dart
    ftk gain [--history]           Show token savings analytics
    ftk discover [--all] [--since N]  Find missed optimization opportunities
    ftk proxy <cmd> [args...]      Run command without filtering
    ftk config [--create]          Show or create configuration

FLAGS:
    -V, --version    Print version
    -h, --help       Print help

EXAMPLES:
    ftk flutter test
    ftk flutter build apk
    ftk dart analyze
    ftk flutter analyze
    ftk init --global",
        env!("CARGO_PKG_VERSION")
    );
}
