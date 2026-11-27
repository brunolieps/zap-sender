use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};

use eframe::egui;

use crate::store::Store;
use crate::ui;
use crate::wa::{Engine, EngineEvent, QueueItemStatus};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Screen {
    Conexao,
    Contatos,
    Disparo,
    Historico,
    Config,
}

impl Screen {
    pub const ALL: [Screen; 5] = [
        Screen::Conexao,
        Screen::Contatos,
        Screen::Disparo,
        Screen::Historico,
        Screen::Config,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Screen::Conexao => "Conexão",
            Screen::Contatos => "Contatos",
            Screen::Disparo => "Disparo",
            Screen::Historico => "Histórico",
            Screen::Config => "Configurações",
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            Screen::Conexao => "Conexão",
            Screen::Contatos => "Contatos",
            Screen::Disparo => "Disparo",
            Screen::Historico => "Histórico",
            Screen::Config => "Configurações",
        }
    }

    pub fn subtitle(self) -> &'static str {
        match self {
            Screen::Conexao => "Vincule o WhatsApp que vai enviar as mensagens.",
            Screen::Contatos => "Cole ou importe os números que vão receber o disparo.",
            Screen::Disparo => "Escreva a mensagem, confira a prévia e dispare.",
            Screen::Historico => "Campanhas anteriores e o resultado de cada envio.",
            Screen::Config => "Intervalos, limite diário e comportamento do app.",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Connection {
    Disconnected,
    Connecting,
    Connected,
}

#[derive(Clone, Debug, Default)]
pub struct QueueView {
    pub running: bool,
    pub paused: bool,
    pub finished: bool,
    pub index: usize,
    pub total: usize,
    pub current: String,
    pub status: Option<QueueItemStatus>,
    pub waiting: Option<u64>,
    pub sent: usize,
    pub failed: usize,
    pub skipped: usize,
}

pub struct AppState {
    pub screen: Screen,
    pub connection: Connection,
    pub phone_input: String,
    pub pair_code: Option<String>,
    pub pair_code_expires: Option<Instant>,
    pub qr_code: Option<String>,
    pub error: Option<String>,
    pub last_sent: Option<String>,
    pub contacts_input: String,
    pub message: String,
    pub test_phone: String,
    pub validation: HashMap<String, bool>,
    pub checking: bool,
    pub confirming: bool,
    pub queue: Option<QueueView>,
    pub delay_min: u32,
    pub delay_max: u32,
    pub daily_limit: u32,
    pub opt_outs: HashSet<String>,
    pub opt_out_input: String,
    pub campaign_id: Option<i64>,
    pub selected_campaign: Option<i64>,
    pub notice: Option<String>,
}

impl Default for AppState {
    fn default() -> Self {
        Self {
            screen: Screen::Conexao,
            connection: Connection::Disconnected,
            phone_input: String::new(),
            pair_code: None,
            pair_code_expires: None,
            qr_code: None,
            error: None,
            last_sent: None,
            contacts_input: String::new(),
            message: "Olá, {{nome}}! Tudo bem?".to_owned(),
            test_phone: String::new(),
            validation: HashMap::new(),
            checking: false,
            confirming: false,
            queue: None,
            delay_min: 30,
            delay_max: 90,
            daily_limit: 30,
            opt_outs: HashSet::new(),
            opt_out_input: String::new(),
            campaign_id: None,
            selected_campaign: None,
            notice: None,
        }
    }
}

pub struct ZapSenderApp {
    pub state: AppState,
    pub engine: Engine,
    pub store: Option<Store>,
}

fn finish_campaign(
    state: &mut AppState,
    store: Option<&Store>,
    status: &str,
    sent: usize,
    failed: usize,
    skipped: usize,
) {
    let Some(id) = state.campaign_id.take() else {
        return;
    };
    if let Some(store) = store {
        if let Err(err) =
            store.finish_campaign(id, status, sent as i64, failed as i64, skipped as i64)
        {
            state.error = Some(format!("histórico: {err}"));
        }
    }
}

/// Eventos do motor que viram registros permanentes no `zap.db`.
fn persist_event(state: &mut AppState, store: Option<&Store>, event: &EngineEvent) {
    match event {
        EngineEvent::QueueStarted { total } => {
            if let Some(store) = store {
                match store.start_campaign(*total) {
                    Ok(id) => state.campaign_id = Some(id),
                    Err(err) => state.error = Some(format!("histórico: {err}")),
                }
            }
        }
        EngineEvent::QueueItem {
            to,
            name,
            status,
            ..
        } => {
            let record: Option<(&str, Option<&str>)> = match status {
                QueueItemStatus::Sending => None,
                QueueItemStatus::Sent { id } => Some(("enviado", Some(id))),
                QueueItemStatus::Failed { reason } => Some(("falhou", Some(reason))),
                QueueItemStatus::Skipped { reason } => Some(("sem WhatsApp", Some(reason))),
            };
            if let (Some(store), Some(campaign_id), Some((status, detail))) =
                (store, state.campaign_id, record)
            {
                if let Err(err) =
                    store.record_message(campaign_id, to, name.as_deref(), status, detail)
                {
                    state.error = Some(format!("histórico: {err}"));
                }
            }
        }
        EngineEvent::QueueCancelled { sent } => {
            let (failed, skipped) = state
                .queue
                .as_ref()
                .map(|queue| (queue.failed, queue.skipped))
                .unwrap_or_default();
            finish_campaign(state, store, "cancelada", *sent, failed, skipped);
        }
        EngineEvent::QueueFinished {
            sent,
            failed,
            skipped,
        } => finish_campaign(state, store, "concluida", *sent, *failed, *skipped),
        _ => {}
    }
}

// TODO: mover a aplicação de eventos para fora do eframe quando a UI crescer.
fn apply_event(state: &mut AppState, store: Option<&Store>, event: EngineEvent) {
    persist_event(state, store, &event);

    match event {
        EngineEvent::Connecting => {
            state.connection = Connection::Connecting;
            state.error = None;
            state.confirming = false;
            state.queue = None;
        }
        EngineEvent::PairingCode { code, seconds } => {
            state.connection = Connection::Connecting;
            state.pair_code = Some(code);
            state.pair_code_expires = Some(Instant::now() + Duration::from_secs(seconds));
        }
        EngineEvent::QrCode { code } => {
            state.qr_code = Some(code);
        }
        EngineEvent::PairSuccess => {
            state.connection = Connection::Connecting;
        }
        EngineEvent::Connected => {
            state.connection = Connection::Connected;
            state.pair_code = None;
            state.pair_code_expires = None;
            state.qr_code = None;
            state.error = None;
        }
        EngineEvent::Disconnected(reason) => {
            state.connection = Connection::Disconnected;
            state.error = Some(format!("desconectado: {reason}"));
        }
        EngineEvent::MessageSent { to, id } => {
            state.last_sent = Some(format!("{to} · {id}"));
        }
        EngineEvent::NumberCheck { phone, registered } => {
            state.validation.insert(phone, registered);
        }
        EngineEvent::CheckDone => {
            state.checking = false;
        }
        EngineEvent::QueueStarted { total } => {
            state.confirming = false;
            state.error = None;
            state.notice = None;
            state.queue = Some(QueueView {
                running: true,
                total,
                ..Default::default()
            });
        }
        EngineEvent::QueueItem {
            index,
            total,
            to,
            name,
            status,
        } => {
            if let Some(queue) = state.queue.as_mut() {
                queue.index = index;
                queue.total = total;
                queue.current = name.unwrap_or(to);
                queue.waiting = None;
                match &status {
                    QueueItemStatus::Sent { .. } => queue.sent += 1,
                    QueueItemStatus::Failed { .. } => queue.failed += 1,
                    QueueItemStatus::Skipped { .. } => queue.skipped += 1,
                    QueueItemStatus::Sending => {}
                }
                queue.status = Some(status);
            }
        }
        EngineEvent::QueueWaiting {
            seconds,
            next,
            total,
        } => {
            if let Some(queue) = state.queue.as_mut() {
                queue.index = next.saturating_sub(1);
                queue.total = total;
                queue.waiting = Some(seconds);
            }
        }
        EngineEvent::QueuePaused => {
            if let Some(queue) = state.queue.as_mut() {
                queue.paused = true;
            }
        }
        EngineEvent::QueueResumed => {
            if let Some(queue) = state.queue.as_mut() {
                queue.paused = false;
            }
        }
        EngineEvent::QueueCancelled { sent } => {
            if let Some(queue) = state.queue.as_mut() {
                queue.running = false;
                queue.paused = false;
                queue.finished = true;
                queue.waiting = None;
                queue.sent = sent;
                queue.status = None;
            }
        }
        EngineEvent::QueueFinished {
            sent,
            failed,
            skipped,
        } => {
            if let Some(queue) = state.queue.as_mut() {
                queue.running = false;
                queue.paused = false;
                queue.finished = true;
                queue.waiting = None;
                queue.index = queue.total;
                queue.sent = sent;
                queue.failed = failed;
                queue.skipped = skipped;
                queue.status = None;
            }
        }
        EngineEvent::Error(err) => {
            state.error = Some(err);
        }
    }
}

impl ZapSenderApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        ui::install_theme(&cc.egui_ctx);
        let engine = Engine::start(cc.egui_ctx.clone());

        // Tenta reconectar com a sessão salva; se não houver, o motor emite QR.
        engine.connect(None);

        let (store, opt_outs, error) = match Store::open() {
            Ok(store) => {
                let opt_outs = store.opt_outs().unwrap_or_default();
                (Some(store), opt_outs, None)
            }
            Err(err) => (
                None,
                HashSet::new(),
                Some(format!("histórico indisponível: {err}")),
            ),
        };

        let mut state = AppState {
            opt_outs,
            ..Default::default()
        };
        state.error = error;

        Self {
            state,
            engine,
            store,
        }
    }

    fn drain_events(&mut self) {
        while let Ok(event) = self.engine.events.try_recv() {
            apply_event(&mut self.state, self.store.as_ref(), event);
        }
    }
}

impl eframe::App for ZapSenderApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.drain_events();
        ui::shell(ui, &mut self.state, &self.engine, self.store.as_ref());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn eventos_da_fila_viram_historico() {
        let store = Store::in_memory().unwrap();
        let mut state = AppState::default();

        apply_event(
            &mut state,
            Some(&store),
            EngineEvent::QueueStarted { total: 2 },
        );
        assert!(state.campaign_id.is_some());

        apply_event(
            &mut state,
            Some(&store),
            EngineEvent::QueueItem {
                index: 1,
                total: 2,
                to: "5561982891277".to_owned(),
                name: Some("Bruno".to_owned()),
                status: QueueItemStatus::Sent {
                    id: "id-1".to_owned(),
                },
            },
        );
        apply_event(
            &mut state,
            Some(&store),
            EngineEvent::QueueItem {
                index: 2,
                total: 2,
                to: "5561900000000".to_owned(),
                name: None,
                status: QueueItemStatus::Skipped {
                    reason: "sem WhatsApp".to_owned(),
                },
            },
        );
        apply_event(
            &mut state,
            Some(&store),
            EngineEvent::QueueFinished {
                sent: 1,
                failed: 0,
                skipped: 1,
            },
        );

        assert!(state.campaign_id.is_none());
        let campaigns = store.list_campaigns().unwrap();
        assert_eq!(campaigns.len(), 1);
        assert_eq!(campaigns[0].status, "concluida");
        assert_eq!(campaigns[0].sent, 1);

        let messages = store.list_messages(campaigns[0].id).unwrap();
        assert_eq!(messages.len(), 2);
        assert_eq!(messages[0].status, "enviado");
        assert_eq!(messages[0].detail.as_deref(), Some("id-1"));
        assert_eq!(messages[1].status, "sem WhatsApp");
    }

    #[test]
    fn cancelamento_fecha_campanha() {
        let store = Store::in_memory().unwrap();
        let mut state = AppState::default();

        apply_event(
            &mut state,
            Some(&store),
            EngineEvent::QueueStarted { total: 1 },
        );
        apply_event(
            &mut state,
            Some(&store),
            EngineEvent::QueueCancelled { sent: 0 },
        );

        let campaigns = store.list_campaigns().unwrap();
        assert_eq!(campaigns.len(), 1);
        assert_eq!(campaigns[0].status, "cancelada");
    }
}
