use std::time::Instant;

use eframe::egui::{self, RichText};

use super::{badge, card, section_title, ACCENT, ACCENT_DIM, MUTED, TEXT, WARN};
use crate::app::{AppState, Connection};
use crate::wa::Engine;

pub fn show(ui: &mut egui::Ui, state: &mut AppState, engine: &Engine) {
    ui.columns(2, |cols| {
        card(&mut cols[0], |ui| {
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    section_title(
                        ui,
                        "Vincular um número",
                        "O pareamento usa o WhatsApp Web (dispositivo conectado).",
                    );
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::TOP), |ui| {
                    badge(
                        ui,
                        match state.connection {
                            Connection::Connected => "CONECTADO",
                            Connection::Connecting => "CONECTANDO",
                            Connection::Disconnected => "DESCONECTADO",
                        },
                        match state.connection {
                            Connection::Connected => ACCENT,
                            Connection::Connecting => WARN,
                            Connection::Disconnected => MUTED,
                        },
                    );
                });
            });

            ui.add_space(14.0);

            if state.connection == Connection::Connected {
                ui.vertical_centered(|ui| {
                    ui.add_space(16.0);
                    ui.label(RichText::new("✓").size(40.0).color(ACCENT));
                    ui.label(
                        RichText::new("WhatsApp conectado")
                            .size(15.0)
                            .strong()
                            .color(TEXT),
                    );
                    ui.label(
                        RichText::new("A sessão fica salva. Você já pode montar a lista.")
                            .size(11.5)
                            .color(MUTED),
                    );
                    ui.add_space(16.0);
                });
            } else {
                let pair_code = state.pair_code.clone();
                let qr_code = state.qr_code.clone();

                if let Some(code) = pair_code {
                    let remaining = state
                        .pair_code_expires
                        .map(|expires| expires.saturating_duration_since(Instant::now()).as_secs())
                        .unwrap_or(0);

                    ui.label(
                        RichText::new("Digite este código no celular:")
                            .size(12.0)
                            .color(MUTED),
                    );
                    ui.add_space(4.0);
                    ui.label(RichText::new(code).monospace().size(30.0).strong().color(ACCENT));
                    ui.label(
                        RichText::new(if remaining > 0 {
                            format!("expira em {remaining}s")
                        } else {
                            "código expirado".to_owned()
                        })
                        .size(11.0)
                        .color(if remaining > 0 { MUTED } else { WARN }),
                    );
                    ui.add_space(8.0);
                    ui.label(
                        RichText::new("WhatsApp → Dispositivos conectados → Conectar com número de telefone")
                            .size(11.0)
                            .color(MUTED),
                    );
                    ui.add_space(10.0);
                    if ui.button("Gerar outro código").clicked() {
                        connect(state, engine);
                    }
                } else if let Some(qr) = qr_code {
                    ui.label(RichText::new("Escaneie o QR code:").size(12.0).color(MUTED));
                    ui.add_space(6.0);
                    qr_widget(ui, &qr);
                } else {
                    ui.vertical_centered(|ui| {
                        ui.label(
                            RichText::new("Conectando ao WhatsApp…")
                                .size(12.0)
                                .color(MUTED),
                        );
                    });
                }

                ui.add_space(12.0);
                ui.label(
                    RichText::new("Número do chip (opcional se a sessão já estiver salva)")
                        .size(11.0)
                        .color(MUTED),
                );
                ui.add(
                    egui::TextEdit::singleline(&mut state.phone_input)
                        .hint_text("5561999999999")
                        .desired_width(f32::INFINITY),
                );
                ui.add_space(8.0);

                let button = egui::Button::new(
                    RichText::new("Conectar").color(super::BG).strong(),
                )
                .fill(ACCENT)
                .corner_radius(10)
                .min_size(egui::vec2(ui.available_width(), 40.0));
                if ui.add(button).clicked() {
                    connect(state, engine);
                }
            }

            if let Some(error) = &state.error {
                ui.add_space(10.0);
                ui.label(RichText::new(error).size(11.0).color(WARN));
            }
        });

        card(&mut cols[1], |ui| {
            section_title(ui, "Como funciona", "Três passos, uma vez só.");
            ui.add_space(6.0);

            for (n, title, desc) in [
                (
                    "1",
                    "Abra o WhatsApp no celular",
                    "Dispositivos conectados → Conectar dispositivo.",
                ),
                (
                    "2",
                    "Escolha conectar por telefone",
                    "Digite o código de 8 caracteres que aparecer aqui.",
                ),
                (
                    "3",
                    "Confirme",
                    "A sessão fica salva e reconecta sozinha nas próximas vezes.",
                ),
            ] {
                ui.horizontal(|ui| {
                    let (rect, _) =
                        ui.allocate_exact_size(egui::vec2(22.0, 22.0), egui::Sense::hover());
                    ui.painter()
                        .circle_filled(rect.center(), 11.0, ACCENT_DIM);
                    ui.painter().text(
                        rect.center(),
                        egui::Align2::CENTER_CENTER,
                        n,
                        egui::FontId::proportional(11.0),
                        ACCENT,
                    );
                    ui.vertical(|ui| {
                        ui.label(RichText::new(title).size(12.5).strong().color(TEXT));
                        ui.label(RichText::new(desc).size(11.0).color(MUTED));
                    });
                });
                ui.add_space(6.0);
            }
        });

        cols[1].add_space(12.0);

        card(&mut cols[1], |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new("⚠").size(14.0).color(WARN));
                ui.label(
                    RichText::new("Use um chip secundário")
                        .size(12.5)
                        .strong()
                        .color(WARN),
                );
            });
            ui.label(
                RichText::new(
                    "O motor não é oficial. Enviar em volume alto ou para quem não pediu pode banir o número. Mantenha o volume baixo e intervalos longos.",
                )
                .size(11.5)
                .color(MUTED),
            );
        });
    });
}

fn connect(state: &mut AppState, engine: &Engine) {
    let phone = state.phone_input.trim().to_owned();
    engine.connect(if phone.is_empty() { None } else { Some(phone) });
    state.connection = Connection::Connecting;
    state.pair_code = None;
    state.pair_code_expires = None;
    state.qr_code = None;
    state.error = None;
}

fn qr_widget(ui: &mut egui::Ui, payload: &str) {
    let Ok(code) = qrcode::QrCode::new(payload.as_bytes()) else {
        ui.label(RichText::new("QR inválido").size(11.0).color(WARN));
        return;
    };

    let width = code.width();
    let colors = code.to_colors();
    let module = 3.0;
    let size = width as f32 * module;
    let padding = 12.0;

    let (outer, _) = ui.allocate_exact_size(
        egui::vec2(size + padding * 2.0, size + padding * 2.0),
        egui::Sense::hover(),
    );

    let painter = ui.painter();
    painter.rect_filled(outer, 10, egui::Color32::WHITE);

    let origin = outer.min + egui::vec2(padding, padding);
    for y in 0..width {
        for x in 0..width {
            if colors[y * width + x] == qrcode::Color::Dark {
                let min = origin + egui::vec2(x as f32 * module, y as f32 * module);
                painter.rect_filled(
                    egui::Rect::from_min_size(min, egui::vec2(module, module)),
                    0,
                    egui::Color32::BLACK,
                );
            }
        }
    }
}
