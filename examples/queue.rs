//! Teste headless da fila M5 (usa a sessão salva).
//!
//! Uso:
//!   cargo run --example queue -- --to 5561982891277
//!   cargo run --example queue -- --to 5561982891277 --text "Teste da fila"

use std::time::Duration;

use anyhow::Result;
use eframe::egui;
use zap_sender::wa::{Engine, EngineEvent, QueueItem};

fn arg_value(args: &[String], key: &str) -> Option<String> {
    args.iter()
        .position(|arg| arg == key)
        .and_then(|index| args.get(index + 1))
        .cloned()
}

#[tokio::main]
async fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let to = arg_value(&args, "--to").unwrap_or_else(|| "5561982891277".to_owned());
    let text = arg_value(&args, "--text").unwrap_or_else(|| "Teste da fila: funcionando.".to_owned());
    let cancel_after_first = args.iter().any(|arg| arg == "--cancel");

    let engine = Engine::start(egui::Context::default());
    engine.connect(None);

    let mut connected = false;
    let deadline = tokio::time::Instant::now() + Duration::from_secs(60);
    while tokio::time::Instant::now() < deadline {
        while let Ok(event) = engine.events.try_recv() {
            println!("{event:?}");
            if matches!(event, EngineEvent::Connected) {
                connected = true;
            }
        }
        if connected {
            break;
        }
        tokio::time::sleep(Duration::from_millis(200)).await;
    }

    if !connected {
        engine.shutdown();
        anyhow::bail!("não conectou com a sessão salva");
    }

    let mut items = vec![QueueItem {
        to: to.clone(),
        name: Some("Bruno".to_owned()),
        text: text.clone(),
    }];
    if cancel_after_first {
        items.push(QueueItem {
            to,
            name: None,
            text,
        });
    }
    engine.start_queue(items, 5, 5);

    let deadline = tokio::time::Instant::now() + Duration::from_secs(90);
    while tokio::time::Instant::now() < deadline {
        while let Ok(event) = engine.events.try_recv() {
            println!("{event:?}");
            if matches!(event, EngineEvent::QueueWaiting { .. }) && cancel_after_first {
                engine.cancel_queue();
            }
            if matches!(
                event,
                EngineEvent::QueueFinished { .. } | EngineEvent::QueueCancelled { .. }
            ) {
                println!("Fila encerrada.");
                return Ok(());
            }
        }
        tokio::time::sleep(Duration::from_millis(200)).await;
    }

    engine.shutdown();
    anyhow::bail!("tempo esgotado esperando a fila")
}
