use std::collections::{HashMap, VecDeque};
use std::path::PathBuf;
use std::sync::mpsc::Sender;
use std::time::Duration;

use eframe::egui;
use rand::RngExt;
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel};
use whatsapp_rust::pair_code::PairCodeOptions;
use whatsapp_rust::prelude::*;

#[derive(Debug, Clone)]
pub struct QueueItem {
    pub to: String,
    pub name: Option<String>,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum QueueItemStatus {
    Sending,
    Sent { id: String },
    Failed { reason: String },
    Skipped { reason: String },
}

#[derive(Debug)]
enum EngineCommand {
    Connect { phone: Option<String> },
    SendText { to: String, text: String },
    CheckNumbers { phones: Vec<String> },
    StartQueue {
        items: Vec<QueueItem>,
        delay_min: u64,
        delay_max: u64,
    },
    PauseQueue,
    ResumeQueue,
    CancelQueue,
    Shutdown,
}

#[derive(Debug, Clone)]
pub enum EngineEvent {
    Connecting,
    PairingCode { code: String, seconds: u64 },
    QrCode { code: String },
    PairSuccess,
    Connected,
    Disconnected(String),
    MessageSent { to: String, id: String },
    NumberCheck { phone: String, registered: bool },
    CheckDone,
    QueueStarted { total: usize },
    QueueItem {
        index: usize,
        total: usize,
        to: String,
        name: Option<String>,
        status: QueueItemStatus,
    },
    QueueWaiting {
        seconds: u64,
        next: usize,
        total: usize,
    },
    QueuePaused,
    QueueResumed,
    QueueCancelled { sent: usize },
    QueueFinished {
        sent: usize,
        failed: usize,
        skipped: usize,
    },
    Error(String),
}

struct QueueJob {
    items: VecDeque<QueueItem>,
    total: usize,
    index: usize,
    sent: usize,
    failed: usize,
    skipped: usize,
    delay_min: u64,
    delay_max: u64,
    remaining: Option<Duration>,
    paused: bool,
    cancel: bool,
    done: bool,
}

impl QueueJob {
    fn new(items: Vec<QueueItem>, delay_min: u64, delay_max: u64) -> Self {
        let total = items.len();
        Self {
            items: VecDeque::from(items),
            total,
            index: 0,
            sent: 0,
            failed: 0,
            skipped: 0,
            delay_min,
            delay_max,
            remaining: None,
            paused: false,
            cancel: false,
            done: total == 0,
        }
    }

    fn item_event(&self, item: &QueueItem, status: QueueItemStatus) -> EngineEvent {
        EngineEvent::QueueItem {
            index: self.index,
            total: self.total,
            to: item.to.clone(),
            name: item.name.clone(),
            status,
        }
    }

    fn finish_event(&self) -> EngineEvent {
        EngineEvent::QueueFinished {
            sent: self.sent,
            failed: self.failed,
            skipped: self.skipped,
        }
    }
}

pub struct Engine {
    command: UnboundedSender<EngineCommand>,
    pub events: std::sync::mpsc::Receiver<EngineEvent>,
}

impl Engine {
    pub fn start(ctx: egui::Context) -> Self {
        let (command, commands) = unbounded_channel();
        let (events, event_rx) = std::sync::mpsc::channel();

        std::thread::spawn(move || {
            let runtime = match tokio::runtime::Builder::new_multi_thread()
                .enable_all()
                .build()
            {
                Ok(runtime) => runtime,
                Err(err) => {
                    let _ = events.send(EngineEvent::Error(format!("runtime: {err}")));
                    ctx.request_repaint();
                    return;
                }
            };

            runtime.block_on(run(commands, events, ctx));
        });

        Self {
            command,
            events: event_rx,
        }
    }

    pub fn connect(&self, phone: Option<String>) {
        let _ = self.command.send(EngineCommand::Connect { phone });
    }

    pub fn send_text(&self, to: String, text: String) {
        let _ = self.command.send(EngineCommand::SendText { to, text });
    }

    pub fn check_numbers(&self, phones: Vec<String>) {
        let _ = self.command.send(EngineCommand::CheckNumbers { phones });
    }

    pub fn start_queue(&self, items: Vec<QueueItem>, delay_min: u64, delay_max: u64) {
        let _ = self.command.send(EngineCommand::StartQueue {
            items,
            delay_min,
            delay_max,
        });
    }

    pub fn pause_queue(&self) {
        let _ = self.command.send(EngineCommand::PauseQueue);
    }

    pub fn resume_queue(&self) {
        let _ = self.command.send(EngineCommand::ResumeQueue);
    }

    pub fn cancel_queue(&self) {
        let _ = self.command.send(EngineCommand::CancelQueue);
    }

    pub fn shutdown(&self) {
        let _ = self.command.send(EngineCommand::Shutdown);
    }
}

impl Drop for Engine {
    fn drop(&mut self) {
        let _ = self.command.send(EngineCommand::Shutdown);
    }
}

async fn run(
    mut commands: UnboundedReceiver<EngineCommand>,
    events: Sender<EngineEvent>,
    ctx: egui::Context,
) {
    let mut session: Option<(BotHandle, std::sync::Arc<Client>)> = None;
    let mut resolved: HashMap<String, Jid> = HashMap::new();
    let mut queue: Option<QueueJob> = None;
    let mut pending: VecDeque<EngineCommand> = VecDeque::new();

    loop {
        let command = if let Some(command) = pending.pop_front() {
            command
        } else {
            match commands.recv().await {
                Some(command) => command,
                None => break,
            }
        };

        match command {
            EngineCommand::Connect { phone } => {
                if let Some(job) = queue.as_mut() {
                    if !job.done && !job.cancel {
                        job.cancel = true;
                        emit(
                            &events,
                            &ctx,
                            EngineEvent::QueueCancelled { sent: job.sent },
                        );
                    }
                }
                if let Some((handle, _)) = session.take() {
                    handle.shutdown().await;
                }
                resolved.clear();

                emit(&events, &ctx, EngineEvent::Connecting);

                match build_bot(phone, events.clone(), ctx.clone()).await {
                    Ok((handle, client)) => {
                        session = Some((handle, client));
                    }
                    Err(err) => emit(&events, &ctx, EngineEvent::Error(err)),
                }
            }
            EngineCommand::SendText { to, text } => {
                let Some((_, client)) = &session else {
                    emit(
                        &events,
                        &ctx,
                        EngineEvent::Error("WhatsApp não conectado.".to_owned()),
                    );
                    continue;
                };

                let target = if let Some(jid) = resolved.get(&to) {
                    jid.clone()
                } else {
                    match resolve_jid(client, &to).await {
                        Ok(Some(jid)) => {
                            resolved.insert(to.clone(), jid.clone());
                            jid
                        }
                        Ok(None) => {
                            emit(
                                &events,
                                &ctx,
                                EngineEvent::Error(format!("{to} não tem WhatsApp.")),
                            );
                            continue;
                        }
                        Err(err) => {
                            emit(&events, &ctx, EngineEvent::Error(err));
                            continue;
                        }
                    }
                };

                match client.send_text(target, text).await {
                    Ok(result) => emit(
                        &events,
                        &ctx,
                        EngineEvent::MessageSent {
                            to,
                            id: result.message_id,
                        },
                    ),
                    Err(err) => emit(
                        &events,
                        &ctx,
                        EngineEvent::Error(format!("envio: {err:?}")),
                    ),
                }
            }
            EngineCommand::CheckNumbers { phones } => {
                let Some((_, client)) = &session else {
                    emit(
                        &events,
                        &ctx,
                        EngineEvent::Error("WhatsApp não conectado.".to_owned()),
                    );
                    emit(&events, &ctx, EngineEvent::CheckDone);
                    continue;
                };

                for chunk in phones.chunks(50) {
                    let jids: Vec<Jid> = chunk.iter().map(|phone| Jid::pn(phone.clone())).collect();

                    match client.contacts().is_on_whatsapp(&jids).await {
                        Ok(results) => {
                            for phone in chunk {
                                let found = results.iter().find(|result| {
                                    crate::phone::equivalent(result.jid.user.as_str(), phone)
                                        || result.pn_jid.as_ref().is_some_and(|pn| {
                                            crate::phone::equivalent(pn.user.as_str(), phone)
                                        })
                                });
                                let registered = found.is_some_and(|result| result.is_registered);

                                if let Some(result) = found.filter(|result| result.is_registered) {
                                    let jid = if result.jid.is_pn() {
                                        result.jid.clone()
                                    } else {
                                        result
                                            .pn_jid
                                            .clone()
                                            .unwrap_or_else(|| result.jid.clone())
                                    };
                                    resolved.insert(phone.clone(), jid);
                                }

                                emit(
                                    &events,
                                    &ctx,
                                    EngineEvent::NumberCheck {
                                        phone: phone.clone(),
                                        registered,
                                    },
                                );
                            }
                        }
                        Err(err) => emit(
                            &events,
                            &ctx,
                            EngineEvent::Error(format!("validação: {err}")),
                        ),
                    }
                }

                emit(&events, &ctx, EngineEvent::CheckDone);
            }
            EngineCommand::StartQueue {
                items,
                delay_min,
                delay_max,
            } => {
                if session.is_none() {
                    emit(
                        &events,
                        &ctx,
                        EngineEvent::Error("WhatsApp não conectado.".to_owned()),
                    );
                    continue;
                }
                if queue.as_ref().is_some_and(|job| !job.done && !job.cancel) {
                    emit(
                        &events,
                        &ctx,
                        EngineEvent::Error("já existe uma fila em andamento.".to_owned()),
                    );
                    continue;
                }

                let job = QueueJob::new(items, delay_min, delay_max);
                emit(&events, &ctx, EngineEvent::QueueStarted { total: job.total });
                queue = Some(job);
            }
            EngineCommand::PauseQueue => {
                if let Some(job) = queue.as_mut() {
                    if !job.done && !job.cancel && !job.paused {
                        job.paused = true;
                        emit(&events, &ctx, EngineEvent::QueuePaused);
                    }
                }
            }
            EngineCommand::ResumeQueue => {
                if let Some(job) = queue.as_mut() {
                    if job.paused {
                        job.paused = false;
                        emit(&events, &ctx, EngineEvent::QueueResumed);
                    }
                }
            }
            EngineCommand::CancelQueue => {
                if let Some(job) = queue.as_mut() {
                    if !job.done && !job.cancel {
                        job.cancel = true;
                        emit(
                            &events,
                            &ctx,
                            EngineEvent::QueueCancelled { sent: job.sent },
                        );
                    }
                }
            }
            EngineCommand::Shutdown => {
                if let Some(job) = queue.as_mut() {
                    if !job.done && !job.cancel {
                        job.cancel = true;
                        emit(
                            &events,
                            &ctx,
                            EngineEvent::QueueCancelled { sent: job.sent },
                        );
                    }
                }
                break;
            }
        }

        if queue.as_ref().is_some_and(|job| !job.done && !job.cancel && !job.paused) {
            if let Some((_, client)) = &session {
                run_queue(
                    queue.as_mut().expect("fila ativa"),
                    client,
                    &mut resolved,
                    &mut commands,
                    &events,
                    &ctx,
                    &mut pending,
                )
                .await;
            }
        }

        if queue.as_ref().is_some_and(|job| job.done || job.cancel) {
            queue = None;
        }
    }

    if let Some((handle, _)) = session.take() {
        handle.shutdown().await;
    }
}

async fn run_queue(
    job: &mut QueueJob,
    client: &Client,
    resolved: &mut HashMap<String, Jid>,
    commands: &mut UnboundedReceiver<EngineCommand>,
    events: &Sender<EngineEvent>,
    ctx: &egui::Context,
    pending: &mut VecDeque<EngineCommand>,
) {
    while !job.done && !job.cancel && !job.paused {
        if job.remaining.is_some() {
            wait_delay(job, commands, events, ctx, pending).await;
            continue;
        }

        let Some(item) = job.items.pop_front() else {
            job.done = true;
            emit(events, ctx, job.finish_event());
            break;
        };

        job.index += 1;
        emit(
            events,
            ctx,
            job.item_event(&item, QueueItemStatus::Sending),
        );

        let target = if let Some(jid) = resolved.get(&item.to) {
            Some(jid.clone())
        } else {
            match resolve_jid(client, &item.to).await {
                Ok(Some(jid)) => {
                    resolved.insert(item.to.clone(), jid.clone());
                    Some(jid)
                }
                Ok(None) => None,
                Err(err) => {
                    emit(events, ctx, EngineEvent::Error(err));
                    None
                }
            }
        };

        let status = match target {
            None => {
                job.skipped += 1;
                QueueItemStatus::Skipped {
                    reason: "sem WhatsApp".to_owned(),
                }
            }
            Some(jid) => match client.send_text(jid, item.text.clone()).await {
                Ok(result) => {
                    job.sent += 1;
                    QueueItemStatus::Sent { id: result.message_id }
                }
                Err(err) => {
                    job.failed += 1;
                    QueueItemStatus::Failed {
                        reason: format!("{err:?}"),
                    }
                }
            },
        };

        emit(events, ctx, job.item_event(&item, status));

        if job.items.is_empty() {
            job.done = true;
            emit(events, ctx, job.finish_event());
            break;
        }

        let seconds = random_delay(job.delay_min, job.delay_max);
        emit(
            events,
            ctx,
            EngineEvent::QueueWaiting {
                seconds,
                next: job.index + 1,
                total: job.total,
            },
        );
        job.remaining = Some(Duration::from_secs(seconds));
    }
}

async fn wait_delay(
    job: &mut QueueJob,
    commands: &mut UnboundedReceiver<EngineCommand>,
    events: &Sender<EngineEvent>,
    ctx: &egui::Context,
    pending: &mut VecDeque<EngineCommand>,
) {
    let Some(remaining) = job.remaining else {
        return;
    };
    let deadline = tokio::time::Instant::now() + remaining;

    loop {
        if job.cancel || job.paused {
            return;
        }

        tokio::select! {
            _ = tokio::time::sleep_until(deadline) => {
                job.remaining = None;
                return;
            }
            maybe = commands.recv() => {
                match maybe {
                    Some(EngineCommand::PauseQueue) => {
                        job.paused = true;
                        job.remaining = Some(
                            deadline
                                .checked_duration_since(tokio::time::Instant::now())
                                .unwrap_or_default(),
                        );
                        emit(events, ctx, EngineEvent::QueuePaused);
                        return;
                    }
                    Some(EngineCommand::ResumeQueue) => {
                        job.paused = false;
                        emit(events, ctx, EngineEvent::QueueResumed);
                    }
                    Some(EngineCommand::CancelQueue) => {
                        job.cancel = true;
                        emit(events, ctx, EngineEvent::QueueCancelled { sent: job.sent });
                        return;
                    }
                    Some(EngineCommand::Shutdown) => {
                        job.cancel = true;
                        pending.push_front(EngineCommand::Shutdown);
                        return;
                    }
                    Some(other) => pending.push_back(other),
                    None => {
                        job.cancel = true;
                        return;
                    }
                }
            }
        }
    }
}

fn random_delay(min: u64, max: u64) -> u64 {
    if max <= min {
        return min;
    }
    rand::rng().random_range(min..=max)
}

/// Resolve o número para o JID real usado pelo WhatsApp.
///
/// No Brasil o servidor converte números com o 9º dígito para o JID legado
/// (`5561982891277` → `556182891277@s.whatsapp.net`). Enviar para o número
/// digitado é aceito pelo servidor, mas a mensagem não chega ao chat.
async fn resolve_jid(client: &Client, phone: &str) -> Result<Option<Jid>, String> {
    let results = client
        .contacts()
        .is_on_whatsapp(&[Jid::pn(phone.to_owned())])
        .await
        .map_err(|err| format!("consulta de número: {err}"))?;

    let found = results.iter().find(|result| {
        crate::phone::equivalent(result.jid.user.as_str(), phone)
            || result
                .pn_jid
                .as_ref()
                .is_some_and(|pn| crate::phone::equivalent(pn.user.as_str(), phone))
    });

    Ok(found.filter(|result| result.is_registered).map(|result| {
        if result.jid.is_pn() {
            result.jid.clone()
        } else {
            result.pn_jid.clone().unwrap_or_else(|| result.jid.clone())
        }
    }))
}

async fn build_bot(
    phone: Option<String>,
    events: Sender<EngineEvent>,
    ctx: egui::Context,
) -> Result<(BotHandle, std::sync::Arc<Client>), String> {
    let db_path = data_dir().join("whatsapp.db");
    let store = SqliteStore::new(&db_path.to_string_lossy())
        .await
        .map_err(|err| format!("banco da sessão: {err}"))?;

    let mut builder = Bot::builder().with_backend(store);

    if let Some(phone) = phone {
        builder = builder.with_pair_code(PairCodeOptions {
            phone_number: phone,
            ..Default::default()
        });
    }

    let pair_events = events.clone();
    let pair_ctx = ctx.clone();
    let error_events = events.clone();
    let error_ctx = ctx.clone();
    let qr_events = events.clone();
    let qr_ctx = ctx.clone();
    let event_events = events.clone();
    let event_ctx = ctx.clone();

    let bot = builder
        .on_pair_code(move |code, timeout| {
            let events = pair_events.clone();
            let ctx = pair_ctx.clone();
            async move {
                emit(
                    &events,
                    &ctx,
                    EngineEvent::PairingCode {
                        code,
                        seconds: timeout.as_secs(),
                    },
                );
            }
        })
        .on_pair_code_error(move |err, _client| {
            let events = error_events.clone();
            let ctx = error_ctx.clone();
            async move {
                emit(&events, &ctx, EngineEvent::Error(format!("código: {err:?}")));
            }
        })
        .on_qr_code(move |code, _timeout| {
            let events = qr_events.clone();
            let ctx = qr_ctx.clone();
            async move {
                emit(&events, &ctx, EngineEvent::QrCode { code });
            }
        })
        .on_event(move |event, _client| {
            let events = event_events.clone();
            let ctx = event_ctx.clone();
            async move {
                match &*event {
                    Event::PairSuccess(_) => emit(&events, &ctx, EngineEvent::PairSuccess),
                    Event::Connected(_) => emit(&events, &ctx, EngineEvent::Connected),
                    Event::Disconnected(info) => emit(
                        &events,
                        &ctx,
                        EngineEvent::Disconnected(format!("{:?}", info.reason)),
                    ),
                    Event::PairError(err) => emit(
                        &events,
                        &ctx,
                        EngineEvent::Error(format!("pareamento: {}", err.error)),
                    ),
                    _ => {}
                }
            }
        })
        .build()
        .await
        .map_err(|err| format!("motor: {err}"))?;

    let client = bot.client();
    let handle = bot.spawn();

    Ok((handle, client))
}

fn emit(events: &Sender<EngineEvent>, ctx: &egui::Context, event: EngineEvent) {
    if cfg!(debug_assertions) {
        eprintln!("[engine] {event:?}");
    }
    let _ = events.send(event);
    ctx.request_repaint();
}

pub fn data_dir() -> PathBuf {
    let home = std::env::var("HOME").unwrap_or_else(|_| ".".to_owned());
    let dir = PathBuf::from(home).join(".local/share/zap-sender");
    let _ = std::fs::create_dir_all(&dir);

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o700));
    }

    dir
}
