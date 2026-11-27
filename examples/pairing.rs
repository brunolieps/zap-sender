//! Spike M1: pareia um chip secundário e envia uma mensagem de teste.
//!
//! Uso:
//!   cargo run --example pairing -- --phone 5561999999999
//!   cargo run --example pairing -- --phone 5561999999999 --to 5561888888888
//!
//! O `--phone` é o número do chip que será conectado (com DDI e DDD, só dígitos).
//! O `--to` é o destino do teste; se omitido, envia para o próprio chip.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use anyhow::{Context, Result};
use tokio::sync::oneshot;
use whatsapp_rust::pair_code::PairCodeOptions;
use whatsapp_rust::prelude::*;

fn arg_value(args: &[String], key: &str) -> Option<String> {
    args.iter()
        .position(|a| a == key)
        .and_then(|i| args.get(i + 1))
        .cloned()
}

#[tokio::main]
async fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let phone = arg_value(&args, "--phone")
        .context("informe o chip secundario: --phone 5561999999999")?;
    let to = arg_value(&args, "--to").unwrap_or_else(|| phone.clone());

    let home = std::env::var("HOME").context("HOME nao definido")?;
    let data_dir = std::path::PathBuf::from(home).join(".local/share/zap-sender");
    std::fs::create_dir_all(&data_dir)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&data_dir, std::fs::Permissions::from_mode(0o700))?;
    }
    let db_url = data_dir.join("whatsapp.db").to_string_lossy().to_string();
    println!("Sessao: {db_url}");

    let (done_tx, done_rx) = oneshot::channel::<()>();
    let done_tx = Arc::new(Mutex::new(Some(done_tx)));
    let to_for_event = to.clone();

    let bot = Bot::builder()
        .with_backend(SqliteStore::new(&db_url).await?)
        .with_pair_code(PairCodeOptions {
            phone_number: phone.clone(),
            ..Default::default()
        })
        .on_pair_code(|code, timeout| async move {
            println!("\n==============================================");
            println!(" CODIGO DE PAREAMENTO: {code}");
            println!(" validade: {}s", timeout.as_secs());
            println!(" WhatsApp > Dispositivos conectados >");
            println!(" Conectar com numero de telefone");
            println!("==============================================\n");
        })
        .on_pair_code_error(|err, _client| async move {
            eprintln!("Falha ao gerar o codigo: {err:?}");
        })
        .on_event(move |event, client| {
            let to = to_for_event.clone();
            let done_tx = done_tx.clone();
            async move {
                match &*event {
                    Event::PairSuccess(info) => {
                        println!("Pareado com sucesso: {}", info.id);
                    }
                    Event::Connected(_) => {
                        println!("Conectado. Enviando teste para {to} ...");
                        let jid = Jid::pn(to.clone());
                        match client
                            .send_text(jid, "Teste do Zap Sender: conexao funcionando.")
                            .await
                        {
                            Ok(res) => println!("Enviado. id={} to={}", res.message_id, res.to),
                            Err(e) => eprintln!("Falha no envio: {e:?}"),
                        }
                        if let Some(tx) = done_tx.lock().unwrap().take() {
                            let _ = tx.send(());
                        }
                    }
                    Event::Disconnected(d) => {
                        println!("Desconectado: {:?}", d.reason);
                    }
                    _ => {}
                }
            }
        })
        .build()
        .await?;

    let handle = bot.spawn();
    println!("Aguardando pareamento/conexao (ate 5 min)...");

    tokio::select! {
        _ = done_rx => println!("Teste concluido."),
        _ = tokio::time::sleep(Duration::from_secs(300)) => println!("Tempo esgotado."),
    }

    handle.shutdown().await;
    Ok(())
}
