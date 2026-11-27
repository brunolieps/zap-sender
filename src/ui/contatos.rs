use eframe::egui::{self, RichText};

use super::{card, section_title, ACCENT, MUTED, TEXT, WARN};
use crate::app::{AppState, Connection};
use crate::contacts;
use crate::phone;
use crate::store::Store;
use crate::wa::Engine;

pub fn show(ui: &mut egui::Ui, state: &mut AppState, engine: &Engine, store: Option<&Store>) {
    let parsed = contacts::parse(&state.contacts_input);
    let connected = state.connection == Connection::Connected;

    ui.columns(2, |cols| {
        card(&mut cols[0], |ui| {
            section_title(
                ui,
                "Colar números",
                "Um por linha. Aceita só o número ou \"Nome, número\".",
            );
            ui.add_space(8.0);

            ui.add(
                egui::TextEdit::multiline(&mut state.contacts_input)
                    .hint_text("Maria, 61999999999\nJoão, 5561888888888")
                    .desired_rows(10)
                    .desired_width(f32::INFINITY),
            );

            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(format!("{} contato(s) válido(s)", parsed.contacts.len()))
                        .size(11.5)
                        .color(if parsed.contacts.is_empty() { MUTED } else { ACCENT }),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui
                        .add(egui::Button::new("Importar arquivo").corner_radius(10))
                        .clicked()
                    {
                        if let Some(path) = rfd::FileDialog::new()
                            .add_filter("Contatos", &["csv", "txt"])
                            .pick_file()
                        {
                            match std::fs::read_to_string(&path) {
                                Ok(text) => {
                                    if !state.contacts_input.is_empty()
                                        && !state.contacts_input.ends_with('\n')
                                    {
                                        state.contacts_input.push('\n');
                                    }
                                    state.contacts_input.push_str(&text);
                                    state.validation.clear();
                                    state.error = None;
                                }
                                Err(err) => {
                                    state.error = Some(format!("arquivo: {err}"));
                                }
                            }
                        }
                    }
                });
            });

            if !parsed.contacts.is_empty() {
                ui.add_space(10.0);
                egui::Grid::new("lista_contatos")
                    .num_columns(3)
                    .spacing([14.0, 6.0])
                    .striped(true)
                    .show(ui, |ui| {
                        ui.label(RichText::new("Nome").size(10.5).color(MUTED));
                        ui.label(RichText::new("Número").size(10.5).color(MUTED));
                        ui.label(RichText::new("Situação").size(10.5).color(MUTED));
                        ui.end_row();

                        for contact in parsed.contacts.iter().take(50) {
                            ui.label(
                                RichText::new(contact.name.as_deref().unwrap_or("—"))
                                    .size(11.5)
                                    .color(TEXT),
                            );
                            ui.label(
                                RichText::new(&contact.phone)
                                    .monospace()
                                    .size(10.5)
                                    .color(TEXT),
                            );

                            let (status, color) = if state.opt_outs.contains(&contact.phone) {
                                ("opt-out", WARN)
                            } else {
                                match state.validation.get(&contact.phone) {
                                    Some(true) => ("no WhatsApp", ACCENT),
                                    Some(false) => ("sem conta", WARN),
                                    None if state.checking => ("validando…", MUTED),
                                    None => ("—", MUTED),
                                }
                            };
                            ui.label(RichText::new(status).size(10.5).color(color));
                            ui.end_row();
                        }
                    });

                if parsed.contacts.len() > 50 {
                    ui.label(
                        RichText::new(format!("+ {} contatos", parsed.contacts.len() - 50))
                            .size(10.5)
                            .color(MUTED),
                    );
                }
            }
        });

        card(&mut cols[1], |ui| {
            section_title(
                ui,
                "Resumo da lista",
                "A validação consulta o WhatsApp antes do disparo.",
            );
            ui.add_space(8.0);

            let checked = parsed
                .contacts
                .iter()
                .filter(|contact| state.validation.contains_key(&contact.phone))
                .count();
            let without = parsed
                .contacts
                .iter()
                .filter(|contact| state.validation.get(&contact.phone) == Some(&false))
                .count();

            for (label, value, color) in [
                ("Válidos", parsed.contacts.len(), ACCENT),
                ("Duplicados", parsed.duplicates, MUTED),
                ("Inválidos", parsed.invalid.len(), WARN),
                ("Sem WhatsApp", without, WARN),
            ] {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(label).size(12.0).color(MUTED));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(
                            RichText::new(value.to_string())
                                .size(14.0)
                                .strong()
                                .color(if value == 0 { MUTED } else { color }),
                        );
                    });
                });
                ui.add_space(4.0);
            }

            ui.add_space(8.0);

            let button = egui::Button::new(
                RichText::new(if state.checking {
                    "Validando…"
                } else {
                    "Validar no WhatsApp"
                })
                .color(super::BG)
                .strong(),
            )
            .fill(ACCENT)
            .corner_radius(10)
            .min_size(egui::vec2(ui.available_width(), 38.0));

            let enabled = connected && !parsed.contacts.is_empty() && !state.checking;
            if ui.add_enabled(enabled, button).clicked() {
                let phones = parsed
                    .contacts
                    .iter()
                    .map(|contact| contact.phone.clone())
                    .collect();
                state.validation.clear();
                state.checking = true;
                state.error = None;
                engine.check_numbers(phones);
            }

            if !connected {
                ui.label(
                    RichText::new("Conecte o WhatsApp na aba Conexão para validar.")
                        .size(11.0)
                        .color(MUTED),
                );
            } else if checked > 0 && !state.checking {
                ui.label(
                    RichText::new(format!("{checked} número(s) verificado(s)."))
                        .size(11.0)
                        .color(MUTED),
                );
            }

            if !parsed.invalid.is_empty() {
                ui.add_space(8.0);
                ui.label(
                    RichText::new("Linhas com problema")
                        .size(11.0)
                        .strong()
                        .color(WARN),
                );
                for invalid in parsed.invalid.iter().take(5) {
                    ui.label(
                        RichText::new(format!("{} — {}", invalid.raw, invalid.reason))
                            .size(10.5)
                            .color(MUTED),
                    );
                }
            }

            ui.add_space(8.0);
            ui.label(
                RichText::new(format!(
                    "{} número(s) bloqueado(s) por opt-out.",
                    state.opt_outs.len()
                ))
                .size(11.0)
                .color(TEXT),
            );
        });

        cols[1].add_space(12.0);
        card(&mut cols[1], |ui| {
            section_title(
                ui,
                "Opt-out",
                "Quem pediu para sair fica fora de todos os disparos.",
            );
            ui.add_space(8.0);

            ui.horizontal(|ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut state.opt_out_input)
                        .hint_text("5561999999999")
                        .desired_width(f32::INFINITY),
                );
                if ui.button("Bloquear").clicked() {
                    match phone::normalize(&state.opt_out_input) {
                        Ok(number) => match store {
                            Some(store) => match store.add_opt_out(&number) {
                                Ok(true) => {
                                    state.opt_outs.insert(number);
                                    state.opt_out_input.clear();
                                    state.notice = Some("Número bloqueado.".to_owned());
                                    state.error = None;
                                }
                                Ok(false) => {
                                    state.notice = Some("Número já estava bloqueado.".to_owned());
                                }
                                Err(err) => {
                                    state.error = Some(format!("opt-out: {err}"));
                                }
                            },
                            None => {
                                state.error = Some("Banco de histórico indisponível.".to_owned());
                            }
                        },
                        Err(err) => state.error = Some(err.to_string()),
                    }
                }
            });

            if let Some(notice) = &state.notice {
                ui.add_space(6.0);
                ui.label(RichText::new(notice).size(10.5).color(ACCENT));
            }
            if let Some(error) = &state.error {
                ui.add_space(6.0);
                ui.label(RichText::new(error).size(10.5).color(WARN));
            }

            let numbers: Vec<String> = state.opt_outs.iter().cloned().collect();
            if !numbers.is_empty() {
                ui.add_space(10.0);
                for number in numbers {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(&number).monospace().size(10.5).color(TEXT));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.small_button("Remover").clicked() {
                                if let Some(store) = store {
                                    if let Err(err) = store.remove_opt_out(&number) {
                                        state.error = Some(format!("opt-out: {err}"));
                                    }
                                }
                                state.opt_outs.remove(&number);
                                state.notice = Some("Bloqueio removido.".to_owned());
                            }
                        });
                    });
                }
            }
        });
    });
}
