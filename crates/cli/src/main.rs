//! `quiet` on its own (development, Linux packages). The macOS and Windows apps
//! run the same code from their own binary (src/main.rs `cli_args`).

fn main() {
    if std::env::var_os("QUIET_NO_NETWORK").is_some() { fdl_core::remote::set_allowed(false) }
    quiet_cli::main(std::env::args().skip(1).collect())
}
