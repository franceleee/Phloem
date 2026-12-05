use phloem::game::{run, RunMode};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let mut mode = RunMode::Play;
    let mut seed: u64 = 0;
    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--smoke-test" => {
                if !matches!(mode, RunMode::Smoke { .. }) {
                    mode = RunMode::Smoke { shots: None };
                }
            }
            "--shots" => {
                mode = RunMode::Smoke { shots: args.get(i + 1).cloned() };
                i += 1;
            }
            "--sim-days" => {
                let days = args.get(i + 1).and_then(|s| s.parse().ok()).unwrap_or(365);
                mode = RunMode::Headless { days };
                i += 1;
            }
            "--seed" => {
                seed = args.get(i + 1).and_then(|s| s.parse().ok()).unwrap_or(0);
                i += 1;
            }
            "--help" | "-h" => {
                println!("phloem [--seed N] [--smoke-test [--shots DIR]] [--sim-days N]");
                println!("  --smoke-test   run hidden off-screen, simulate ~2 years, print a report, exit 0 if healthy");
                println!("  --sim-days N   run the simulation only (no window) for N days and print a summary");
                return;
            }
            other => eprintln!("Unknown argument: {other}"),
        }
        i += 1;
    }
    if seed == 0 {
        seed = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(1);
    }
    std::process::exit(run(mode, seed));
}
