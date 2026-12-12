//! Startup of the module: checks the retention values set in the environment.

use noct_core::AppState;

pub async fn run(st: AppState) -> Result<(), String> {
    noct_platform::retention::validate_env(&st)
}
