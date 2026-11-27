//! Spike M3: valida números no WhatsApp usando a sessão já pareada.
//!
//! Uso:
//!   cargo run --example check -- 5561982891277 5561900000000
//!
//! Sem argumentos, valida o número principal do teste e um número fictício.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use anyhow::{Context, Result};
use tokio::sync::oneshot;
use whatsapp_rust::prelude::*;
use zap_sender::phone;

#[tokio::main]
async fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let phones: Vec<String> = if args.is_empty() {
        vec!["5561982891277".to_owned(), "5561900000000".to_owned()]
    } else {
        args
    };

    let home = std::env::var("HOME").context("HOME nao definido")?;
    let data_dir = std::path::PathBuf::from(home).join(".local/share/zap-sender");
    let db_url = data_dir.join("whatsapp.db").to_string_lossy().to_string();
    println!("Sessao: {db_url}");
    println!("Validando: {phones:?}");

    let (done_tx, done_rx) = oneshot::channel::<()>();
    let done_tx = Arc::new(Mutex::new(Some(done_tx)));
    let phones = Arc::new(phones);

    let bot = Bot::builder()
        .with_backend(SqliteStore::new(&db_url).await?)
        .on_event(move |event, client| {
            let done_tx = done_tx.clone();
            let phones = phones.clone();
            async move {
                match &*event {
                    Event::Connected(_) => {
                        let jids: Vec<Jid> =
                            phones.iter().map(|phone| Jid::pn(phone.clone())).collect();

                        match client.contacts().is_on_whatsapp(&jids).await {
                            Ok(results) => {
                                for phone in phones.iter() {
                                    let found = results.iter().find(|result| {
                                        phone::equivalent(
                                            result.jid.user.as_str(),
                                            phone.as_str(),
                                        ) || result.pn_jid.as_ref().is_some_and(|pn| {
                                            phone::equivalent(pn.user.as_str(), phone.as_str())
                                        })
                                    });

                                    match found {
                                        Some(result) => println!(
                                            "{phone} -> jid={} lid={:?} pn_jid={:?} registrado={} business={}",
                                            result.jid,
                                            result.lid,
                                            result.pn_jid,
                                            result.is_registered,
                                            result.is_business
                                        ),
                                        None => println!("{phone} -> sem resultado"),
                                    }
                                }
                            }
                            Err(err) => eprintln!("Falha na validacao: {err}"),
                        }

                        if let Some(tx) = done_tx.lock().unwrap().take() {
                            let _ = tx.send(());
                        }
                    }
                    Event::Disconnected(d) => println!("Desconectado: {:?}", d.reason),
                    _ => {}
                }
            }
        })
        .build()
        .await?;

    let handle = bot.spawn();
    println!("Aguardando conexao (ate 90s)...");

    tokio::select! {
        _ = done_rx => println!("Validacao concluida."),
        _ = tokio::time::sleep(Duration::from_secs(90)) => println!("Tempo esgotado."),
    }

    handle.shutdown().await;
    Ok(())
}
