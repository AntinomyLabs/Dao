//! Reads the public model lists and prints what Settings would suggest:
//! `cargo run -p cloud --example models`. Sends no key.

use cloud::catalog::{self, Catalog};

fn main() {
    for name in ["openrouter", "vercel"] {
        let provider = cloud::llm::provider(name).expect("a known service");
        show(name, catalog::language_models(provider, provider.base_url, ""));
    }
    show("openrouter speech", catalog::openrouter_speech_models());
}

fn show(name: &str, catalog: Result<Catalog, String>) {
    match catalog {
        Ok(catalog) => {
            println!("{name}: {} models, newest {}", catalog.models.len(), catalog.models[0].id);
            for id in &catalog.suggested {
                let model = catalog.models.iter().find(|m| &m.id == id).expect("suggested from the list");
                let price = match (model.price_in, model.price_per_minute) {
                    (Some(input), _) => format!("${input:.2}/M in"),
                    (_, Some(minute)) => format!("${minute:.4}/min"),
                    _ => "no price".into(),
                };
                let training = if model.no_training { ", no training" } else { "" };
                let hints = match model.word_hints {
                    Some(true) => ", takes on-screen words",
                    Some(false) => ", no word hints",
                    None => "",
                };
                println!("  {id} ({price}{training}{hints})");
            }
        }
        Err(error) => println!("{name}: {error}"),
    }
}
