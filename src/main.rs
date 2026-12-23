use std::process::ExitCode;

fn main() -> ExitCode {
    if let Some(arg) = std::env::args_os().nth(1) {
        eprintln!("specbar: unexpected argument: {}", arg.to_string_lossy());
        return ExitCode::from(2);
    }
    match specbar::run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("specbar: {error}");
            ExitCode::FAILURE
        }
    }
}
