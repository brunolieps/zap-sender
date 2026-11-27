use eframe::egui::{self, RichText};

use super::{badge, card, section_title, ACCENT, BG, MUTED, TEXT, WARN};
use crate::app::AppState;
use crate::store::Store;

fn status_label(status: &str) -> (&'static str, eframe::egui::Color32) {
    match status {
        "concluida" => ("concluída", ACCENT),
        "cancelada" => ("cancelada", MUTED),
        _ => ("rodando", WARN),
    }
}

pub fn show(ui: &mut egui::Ui, state: &mut AppState, store: Option<&Store>) {
    let Some(store) = store else {
        card(ui, |ui| {
            ui.label(
                RichText::new("Banco de histórico indisponível.")
                    .size(12.0)
                    .color(WARN),
            );
        });
        return;
    };

    let campaigns = match store.list_campaigns() {
        Ok(campaigns) => campaigns,
        Err(err) => {
            state.error = Some(format!("histórico: {err}"));
            Vec::new()
        }
    };

    if campaigns.is_empty() {
        card(ui, |ui| {
            ui.vertical_centered(|ui| {
                ui.add_space(30.0);
                ui.label(RichText::new("🕘").size(34.0).color(MUTED));
                ui.add_space(6.0);
                ui.label(
                    RichText::new("Nenhum disparo ainda")
                        .size(15.0)
                        .strong()
                        .color(TEXT),
                );
                ui.label(
                    RichText::new(
                        "Quando você enviar a primeira lista, o resultado de cada contato aparece aqui.",
                    )
                    .size(11.5)
                    .color(MUTED),
                );
                ui.add_space(30.0);
            });
        });
        return;
    }

    if state.selected_campaign.is_none() {
        state.selected_campaign = Some(campaigns[0].id);
    }
    let selected = state.selected_campaign.unwrap_or(campaigns[0].id);

    ui.columns(2, |cols| {
        card(&mut cols[0], |ui| {
            section_title(
                ui,
                "Campanhas",
                "Cada fila disparada vira um registro permanente.",
            );
            ui.add_space(8.0);

            for campaign in &campaigns {
                let active = campaign.id == selected;
                let (status, color) = status_label(&campaign.status);
                let button = egui::Button::new(
                    RichText::new(format!(
                        "{} · {} destinatário(s)",
                        campaign.started_at, campaign.total
                    ))
                    .size(12.0)
                    .color(if active { BG } else { TEXT })
                    .strong(),
                )
                .fill(if active { ACCENT } else { super::CARD_HOVER })
                .corner_radius(10)
                .min_size(egui::vec2(ui.available_width(), 36.0));

                if ui.add(button).clicked() {
                    state.selected_campaign = Some(campaign.id);
                }
                ui.label(
                    RichText::new(format!(
                        "  {} enviado(s) · {} falha(s) · {} sem WhatsApp · {}",
                        campaign.sent, campaign.failed, campaign.skipped, status
                    ))
                    .size(10.5)
                    .color(color),
                );
                ui.add_space(6.0);
            }

            ui.add_space(12.0);
            let export = egui::Button::new(
                RichText::new("Exportar CSV").color(BG).strong(),
            )
            .fill(ACCENT)
            .corner_radius(10)
            .min_size(egui::vec2(ui.available_width(), 38.0));

            if ui.add(export).clicked() {
                if let Some(path) = rfd::FileDialog::new()
                    .set_file_name("zap-sender-historico.csv")
                    .add_filter("CSV", &["csv"])
                    .save_file()
                {
                    match store.export_csv(&path) {
                        Ok(count) => {
                            state.notice = Some(format!("{count} registro(s) exportado(s)."));
                            state.error = None;
                        }
                        Err(err) => state.error = Some(format!("exportação: {err}")),
                    }
                }
            }

            if let Some(notice) = &state.notice {
                ui.add_space(6.0);
                ui.label(RichText::new(notice).size(10.5).color(ACCENT));
            }
            if let Some(error) = &state.error {
                ui.add_space(6.0);
                ui.label(RichText::new(error).size(10.5).color(WARN));
            }
        });

        card(&mut cols[1], |ui| {
            let campaign = campaigns.iter().find(|item| item.id == selected);
            let (status, color) = campaign
                .map(|item| status_label(&item.status))
                .unwrap_or(("—", MUTED));

            ui.horizontal(|ui| {
                section_title(ui, "Resultado", "Situação de cada número desta campanha.");
                ui.with_layout(egui::Layout::right_to_left(egui::Align::TOP), |ui| {
                    badge(ui, status, color);
                });
            });
            ui.add_space(8.0);

            let messages = match store.list_messages(selected) {
                Ok(messages) => messages,
                Err(err) => {
                    state.error = Some(format!("histórico: {err}"));
                    Vec::new()
                }
            };

            if messages.is_empty() {
                ui.label(
                    RichText::new("Nenhum envio registrado nesta campanha.")
                        .size(11.5)
                        .color(MUTED),
                );
                return;
            }

            egui::Grid::new("historico_mensagens")
                .num_columns(3)
                .spacing([14.0, 6.0])
                .striped(true)
                .show(ui, |ui| {
                    ui.label(RichText::new("Nome").size(10.5).color(MUTED));
                    ui.label(RichText::new("Número").size(10.5).color(MUTED));
                    ui.label(RichText::new("Situação").size(10.5).color(MUTED));
                    ui.end_row();

                    for message in messages.iter().take(100) {
                        ui.label(
                            RichText::new(message.name.as_deref().unwrap_or("—"))
                                .size(11.5)
                                .color(TEXT),
                        );
                        ui.label(
                            RichText::new(&message.phone)
                                .monospace()
                                .size(10.5)
                                .color(TEXT),
                        );
                        let (label, color) = match message.status.as_str() {
                            "enviado" => ("enviado", ACCENT),
                            "falhou" => ("falhou", WARN),
                            _ => ("sem WhatsApp", WARN),
                        };
                        let response = ui.label(RichText::new(label).size(10.5).color(color));
                        if let Some(detail) = &message.detail {
                            response.on_hover_text(detail);
                        }
                        ui.end_row();
                    }
                });

            if messages.len() > 100 {
                ui.add_space(6.0);
                ui.label(
                    RichText::new(format!("+ {} registro(s)", messages.len() - 100))
                        .size(10.5)
                        .color(MUTED),
                );
            }
        });
    });
}
