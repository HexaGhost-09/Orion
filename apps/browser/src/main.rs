//! Minimal command-line development host for the Orion engine foundation.

use std::process::ExitCode;

use config::EngineConfig;
use core::Engine;
use dom::NodeKind;
use error::Result;
use html::parse_document;

fn run() -> Result<()> {
    let config = EngineConfig::from_env()?;
    let mut engine = Engine::new(config)?;

    let sample_url = engine.parse_url("https://example.org/welcome?mode=foundation")?;
    let html = "<!DOCTYPE html><html><head><title>Orion</title></head><body><h1>Hello from Orion</h1><p>HTML &amp; DOM are running.</p></body></html>";
    let document = parse_document(html);

    println!("{}", engine.diagnostics());
    println!(
        "Parsed URL: {} (origin={:?})",
        sample_url,
        sample_url.origin()
    );
    println!("Parsed {} DOM nodes:", document.nodes().len());

    for node in document.nodes() {
        let description = match &node.kind {
            NodeKind::Document => "#document".to_owned(),
            NodeKind::DocumentType(dt) => format!("<!DOCTYPE {}>", dt.name),
            NodeKind::Element(el) => format!("<{}>", el.tag_name),
            NodeKind::Text(data) => format!("text({data:?})"),
            NodeKind::Comment(data) => format!("<!-- {data} -->"),
        };
        println!("  {}: {}", node.id.index(), description);
    }

    println!("Note: Orion does not have CSS layout, painting, or rendering yet.");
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
