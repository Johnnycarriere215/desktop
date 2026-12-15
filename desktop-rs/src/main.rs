mod app;
mod config;
mod git_ops;
mod github;
mod selftest;
mod theme;
mod views;
mod widgets;

use std::path::PathBuf;

fn main() -> eframe::Result<()> {
    let args: Vec<String> = std::env::args().collect();

    if args.iter().any(|arg| arg == "--self-test") {
        match selftest::run() {
            Ok(()) => {
                println!("All self-tests passed.");
                return Ok(());
            }
            Err(error) => {
                eprintln!("Self-test failed: {error}");
                std::process::exit(1);
            }
        }
    }

    if args.iter().any(|arg| arg == "--help" || arg == "-h") {
        println!("GitHub Desktop RS");
        println!();
        println!("Usage:");
        println!("  github-desktop-rs [--open <path>]");
        println!("  github-desktop-rs --self-test");
        println!();
        println!("Options:");
        println!("  --open <path>  Open a repository at startup");
        println!("  --self-test    Check core git operations and exit");
        println!("  -h, --help     Show this help");
        return Ok(());
    }

    let initial_repo = args
        .iter()
        .position(|arg| arg == "--open")
        .and_then(|index| args.get(index + 1))
        .map(PathBuf::from);

    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_inner_size([1180.0, 760.0])
            .with_min_inner_size([920.0, 600.0])
            .with_app_id("github-desktop-rs"),
        renderer: eframe::Renderer::Glow,
        ..Default::default()
    };

    eframe::run_native(
        "GitHub Desktop",
        options,
        Box::new(move |cc| Ok(Box::new(app::App::new(cc, initial_repo.clone())))),
    )
}
