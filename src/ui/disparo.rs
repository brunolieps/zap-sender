use eframe::egui::{self, RichText};

use super::{badge, card, section_title, ACCENT, BG, INPUT, MUTED, TEXT, WARN};
use crate::app::{AppState, Connection};
use crate::contacts;
use crate::phone;
use crate::store::Store;
use crate::wa::{Engine, QueueItem, QueueItemStatus};

fn render(template: &str, name: &str) -> String {
    let first_name = name.split_whitespace().next().unwrap_or(name);
    template
        .replace("{{nome}}", name)
        .replace("{{primeiro_nome}}", first_name)
}

pub fn show(ui: &mut egui::Ui, state: &mut AppState, engine: &Engine, store: Option<&Store>) {
    let parsed = contacts::parse(&state.contacts_input);
    let eligible = contacts::without_opt_outs(&parsed.contacts, &state.opt_outs);
    let connected = state.connection == Connection::Connected;
    let recipients = eligible.len();
    let blocked = parsed.contacts.len() - recipients;

    let sent_today = match store {
        Some(store) => match store.sent_today() {
            Ok(count) => count,
            Err(err) => {
                state.error = Some(format!("histórico: {err}"));
                0
            }
        },
        None => 0,
    };
    let remaining = (state.daily_limit as usize).saturating_sub(sent_today);
    let selected = recipients.min(remaining);
    let queue_active = state.queue.as_ref().is_some_and(|queue| queue.running);

    ui.columns(2, |cols| {
        card(&mut cols[0], |ui| {
            section_title(
                ui,
                "Mensagem",
                "Use {{nome}} ou {{primeiro_nome}} para personalizar.",
            );
            ui.add_space(8.0);

            ui.add(
                egui::TextEdit::multiline(&mut state.message)
                    .desired_rows(10)
                    .desired_width(f32::INFINITY),
            );

            ui.add_space(6.0);
            ui.label(
                RichText::new(format!("{} caracteres", state.message.chars().count()))
                    .size(11.0)
                    .color(MUTED),
            );
        });

        card(&mut cols[1], |ui| {
            section_title(ui, "Prévia", "Como a mensagem chega no celular.");
            ui.add_space(10.0);

            let preview_name = eligible
                .first()
                .and_then(|contact| contact.name.clone())
                .unwrap_or_else(|| "Maria".to_owned());

            egui::Frame::NONE
                .fill(INPUT)
                .corner_radius(12)
                .inner_margin(egui::Margin::same(14))
                .show(ui, |ui| {
                    ui.label(
                        RichText::new(render(&state.message, &preview_name))
                            .size(12.5)
                            .color(TEXT),
                    );
                });

            ui.add_space(12.0);

            let estimate = if selected == 0 {
                "—".to_owned()
            } else {
                let seconds = selected as u64 * state.delay_min as u64;
                format!("~{} min", seconds.div_ceil(60))
            };

            for (label, value) in [
                ("Lista", recipients.to_string()),
                ("Opt-out", blocked.to_string()),
                (
                    "Enviados hoje",
                    format!("{sent_today}/{}", state.daily_limit),
                ),
                ("Serão enviados", selected.to_string()),
                (
                    "Intervalo",
                    format!("{}–{} s", state.delay_min, state.delay_max),
                ),
                ("Estimativa", estimate),
            ] {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(label).size(12.0).color(MUTED));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(RichText::new(value).size(12.5).strong().color(TEXT));
                    });
                });
            }

            if recipients > selected {
                ui.add_space(6.0);
                ui.label(
                    RichText::new(format!(
                        "Limite diário: {} enviado(s) hoje; {} ficam de fora.",
                        sent_today,
                        recipients - selected
                    ))
                    .size(11.0)
                    .color(WARN),
                );
            }

            ui.add_space(12.0);

            if queue_active {
                ui.label(
                    RichText::new("Fila em andamento — use os controles abaixo.")
                        .size(11.5)
                        .color(WARN),
                );
            } else if state.confirming {
                egui::Frame::NONE
                    .fill(WARN.gamma_multiply(0.08))
                    .corner_radius(10)
                    .inner_margin(egui::Margin::same(12))
                    .show(ui, |ui| {
                        ui.label(
                            RichText::new(format!(
                                "Enviar para {selected} número(s)?",
                            ))
                            .size(12.5)
                            .strong()
                            .color(WARN),
                        );
                        ui.label(
                            RichText::new(
                                "Confira a lista e o texto. Cada envio usa o JID real do WhatsApp.",
                            )
                            .size(11.0)
                            .color(TEXT),
                        );
                        ui.add_space(8.0);
                        ui.horizontal(|ui| {
                            let confirm = egui::Button::new(
                                RichText::new("Confirmar envio").color(BG).strong(),
                            )
                            .fill(ACCENT)
                            .corner_radius(10);
                            if ui.add(confirm).clicked() {
                                let items: Vec<QueueItem> = eligible
                                    .iter()
                                    .take(remaining)
                                    .map(|contact| QueueItem {
                                        to: contact.phone.clone(),
                                        name: contact.name.clone(),
                                        text: render(
                                            &state.message,
                                            contact.name.as_deref().unwrap_or("você"),
                                        ),
                                    })
                                    .collect();
                                engine.start_queue(
                                    items,
                                    state.delay_min as u64,
                                    state.delay_max as u64,
                                );
                                state.confirming = false;
                                state.error = None;
                            }

                            if ui.button("Cancelar").clicked() {
                                state.confirming = false;
                            }
                        });
                    });
            } else {
                let button = egui::Button::new(
                    RichText::new("Revisar e disparar")
                        .color(BG)
                        .strong(),
                )
                .fill(ACCENT)
                .corner_radius(10)
                .min_size(egui::vec2(ui.available_width(), 40.0));

                if ui.add_enabled(connected && selected > 0, button).clicked() {
                    state.confirming = true;
                    state.error = None;
                }

                if !connected {
                    ui.label(
                        RichText::new("Conecte o WhatsApp na aba Conexão.")
                            .size(11.0)
                            .color(MUTED),
                    );
                } else if remaining == 0 {
                    ui.label(
                        RichText::new("Limite diário atingido. Volte amanhã ou aumente em Configurações.")
                            .size(11.0)
                            .color(WARN),
                    );
                } else if selected == 0 {
                    ui.label(
                        RichText::new("Cole os números na aba Contatos.")
                            .size(11.0)
                            .color(MUTED),
                    );
                }
            }
        });

        cols[1].add_space(12.0);

        if let Some(queue) = &state.queue {
            card(&mut cols[1], |ui| {
                ui.horizontal(|ui| {
                    section_title(ui, "Fila de envio", "");
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::TOP), |ui| {
                        badge(
                            ui,
                            if queue.paused {
                                "PAUSADA"
                            } else if queue.running {
                                "RODANDO"
                            } else {
                                "ENCERRADA"
                            },
                            if queue.paused {
                                WARN
                            } else if queue.running {
                                ACCENT
                            } else {
                                MUTED
                            },
                        );
                    });
                });

                let progress = if queue.total == 0 {
                    1.0
                } else {
                    queue.index as f32 / queue.total as f32
                };
                ui.add(
                    egui::ProgressBar::new(progress.clamp(0.0, 1.0))
                        .text(format!("{}/{}", queue.index, queue.total)),
                );

                ui.add_space(6.0);

                let (status, color) = match &queue.status {
                    Some(QueueItemStatus::Sending) => ("enviando…", MUTED),
                    Some(QueueItemStatus::Sent { .. }) => ("enviado", ACCENT),
                    Some(QueueItemStatus::Failed { .. }) => ("falhou", WARN),
                    Some(QueueItemStatus::Skipped { .. }) => ("sem WhatsApp", WARN),
                    None => ("—", MUTED),
                };

                ui.horizontal(|ui| {
                    ui.label(RichText::new(&queue.current).size(12.0).strong().color(TEXT));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(RichText::new(status).size(11.0).color(color));
                    });
                });

                if let Some(seconds) = queue.waiting {
                    ui.label(
                        RichText::new(format!("Próximo envio em ~{seconds}s"))
                            .size(11.0)
                            .color(MUTED),
                    );
                }

                ui.add_space(6.0);
                ui.label(
                    RichText::new(format!(
                        "Enviados: {} · falhas: {} · sem WhatsApp: {}",
                        queue.sent, queue.failed, queue.skipped
                    ))
                    .size(11.0)
                    .color(MUTED),
                );

                if queue.running {
                    ui.add_space(10.0);
                    ui.horizontal(|ui| {
                        if queue.paused {
                            if ui.button("Retomar").clicked() {
                                engine.resume_queue();
                            }
                        } else if ui.button("Pausar").clicked() {
                            engine.pause_queue();
                        }

                        if ui.button("Cancelar fila").clicked() {
                            engine.cancel_queue();
                        }
                    });
                } else if queue.finished {
                    ui.label(
                        RichText::new("Fila encerrada. O histórico completo vem na M6.")
                            .size(11.0)
                            .color(MUTED),
                    );
                }
            });

            cols[1].add_space(12.0);
        }

        card(&mut cols[1], |ui| {
            section_title(ui, "Teste rápido", "Envia só para este número, sem usar a lista.");
            ui.add_space(6.0);

            ui.add(
                egui::TextEdit::singleline(&mut state.test_phone)
                    .hint_text("5561999999999")
                    .desired_width(f32::INFINITY),
            );

            ui.add_space(8.0);

            let can_test = connected && !queue_active;
            let button = egui::Button::new(
                RichText::new("Enviar teste").color(BG).strong(),
            )
            .fill(ACCENT)
            .corner_radius(10)
            .min_size(egui::vec2(ui.available_width(), 38.0));

            if ui.add_enabled(can_test, button).clicked() {
                match phone::normalize(&state.test_phone) {
                    Ok(number) => {
                        let text = render(&state.message, "Teste");
                        engine.send_text(number, text);
                        state.error = None;
                    }
                    Err(err) => state.error = Some(err.to_string()),
                }
            }

            if queue_active {
                ui.label(
                    RichText::new("Teste indisponível enquanto a fila roda.")
                        .size(11.0)
                        .color(MUTED),
                );
            } else if !connected {
                ui.label(
                    RichText::new("Conecte o WhatsApp na aba Conexão.")
                        .size(11.0)
                        .color(MUTED),
                );
            }

            if let Some(last) = &state.last_sent {
                ui.add_space(6.0);
                ui.label(
                    RichText::new(format!("Último envio: {last}"))
                        .size(10.5)
                        .color(ACCENT),
                );
            }

            if let Some(error) = &state.error {
                ui.add_space(6.0);
                ui.label(RichText::new(error).size(10.5).color(WARN));
            }
        });
    });
}
