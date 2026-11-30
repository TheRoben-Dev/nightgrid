// Hide the console window on Windows release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    // The command-line verbs (hosts, status, tunnel) answer and exit before
    // anything of the app starts: no window, no single-instance lock (D-210).
    let invocation = nightgrid_lib::parse_args(std::env::args().skip(1));
    if let Some(code) = nightgrid_lib::run_cli(&invocation) {
        std::process::exit(code);
    }
    if invocation == nightgrid_lib::Invocation::Mcp {
        std::process::exit(nightgrid_lib::mcp_stdio());
    }
    nightgrid_lib::run(invocation)
}
