mod applier;
mod args;

use std::path::Path;
use std::process::ExitCode;

use applier::{
    apply_zip_package, cleanup_best_effort, launch_updated_executable, DEFAULT_RETRY_ATTEMPTS,
    DEFAULT_RETRY_DELAY,
};
use args::UpdateArguments;

fn main() -> ExitCode {
    let raw_args: Vec<String> = std::env::args().skip(1).collect();
    let args = match UpdateArguments::parse(&raw_args) {
        Ok(parsed) => parsed,
        Err(err) => {
            eprintln!("autoclicker-updater: {err}");
            return ExitCode::FAILURE;
        }
    };

    let package_path = Path::new(&args.package_path);
    let target_dir = Path::new(&args.target_directory);

    if let Err(err) = apply_zip_package(
        package_path,
        target_dir,
        DEFAULT_RETRY_ATTEMPTS,
        DEFAULT_RETRY_DELAY,
    ) {
        eprintln!("autoclicker-updater: failed to apply package: {err}");
        return ExitCode::FAILURE;
    }

    if let Some(cleanup) = &args.cleanup_directory {
        cleanup_best_effort(Path::new(cleanup));
    }

    if let Err(err) = launch_updated_executable(target_dir, &args.executable_name) {
        eprintln!("autoclicker-updater: failed to relaunch app: {err}");
        return ExitCode::FAILURE;
    }

    ExitCode::SUCCESS
}
