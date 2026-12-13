//! Minimal command-line host demonstrating Orion's public embedding API.

use std::process::ExitCode;

use config::EngineConfig;
use embed::OrionEngine;
use error::Result;
use layout::Viewport;

fn run() -> Result<()> {
    let config = EngineConfig::from_env()?;
    let mut engine = OrionEngine::new(config)?;

    let sample_url = engine.parse_url("https://example.org/welcome?mode=foundation")?;
    let html = "<!DOCTYPE html><html><head><title>Orion</title></head><body><h1>Hello from Orion</h1><p>Embedded through the public API.</p></body></html>";
    let rendered = engine.render_html(html, Viewport::new(800.0, 600.0))?;

    println!("{}", engine.diagnostics());
    println!(
        "Parsed URL: {} (origin={:?})",
        sample_url,
        sample_url.origin()
    );
    println!(
        "Rendered frame: {}x{}, {} display commands, {} recorded text runs",
        rendered.pixels.width,
        rendered.pixels.height,
        rendered.display_list.len(),
        rendered.recorded_text.len()
    );

    engine.shutdown()
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("Orion browser host failed: {err}");
            ExitCode::FAILURE
        }
    }
}
