use orion_core::{Engine, EngineConfig};
use orion_dom::NodeKind;
use orion_html::parse_fragment;

fn main() {
    let engine = Engine::new(EngineConfig::default());
    let html = "<html><body><h1>Hello from Orion</h1><p>Engine foundation is running.</p></body></html>";
    let document = parse_fragment(html);

    println!(
        "{} engine {}",
        engine.config().product_name,
        engine.id().get()
    );
    println!("Parsed {} prototype DOM nodes:", document.nodes().len());

    for node in document.nodes() {
        let description = match &node.kind {
            NodeKind::Document => "#document".to_owned(),
            NodeKind::Element { name } => format!("<{name}>"),
            NodeKind::Text { data } => format!("text({data:?})"),
        };
        println!("  {}: {}", node.id.index(), description);
    }

    println!("This is parser scaffolding, not a web-compatible browser.");
}
