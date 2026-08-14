//! Private killable AT-SPI worker executable.

fn main() {
    let result = match std::env::args().nth(1).as_deref() {
        Some("--stdio-worker-v1") => deskbot_atspi::process_worker::worker_main().map_err(drop),
        Some("--stdio-snapshot-worker-v1") => {
            deskbot_atspi::snapshot_worker::snapshot_worker_main().map_err(drop)
        }
        _ => std::process::exit(2),
    };
    if result.is_err() {
        std::process::exit(1);
    }
}
