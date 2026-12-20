use std::process::ExitCode;

use desk_monitor::config;
use desk_monitor::monitor::Monitor;
use desk_monitor::platform;

fn main() -> ExitCode {
    match platform::Source::new() {
        Ok(source) => platform::run_menu_bar(Monitor::new(source)),
        Err(error) => {
            eprintln!(
                "{}: cannot read system information: {error}",
                config::APP_NAME
            );
            ExitCode::FAILURE
        }
    }
}
