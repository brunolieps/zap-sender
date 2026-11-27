use eframe::egui::{self, RichText};

use super::{card, section_title, MUTED, TEXT};
use crate::app::AppState;

pub fn show(ui: &mut egui::Ui, state: &mut AppState) {
    ui.columns(2, |cols| {
        card(&mut cols[0], |ui| {
            section_title(
                ui,
                "Ritmo de envio",
                "Intervalos maiores reduzem o risco de bloqueio.",
            );
            ui.add_space(8.0);

            ui.add(
                egui::Slider::new(&mut state.delay_min, 5..=120).text("Intervalo mínimo (s)"),
            );
            ui.add(
                egui::Slider::new(&mut state.delay_max, 10..=300).text("Intervalo máximo (s)"),
            );
            ui.add(egui::Slider::new(&mut state.daily_limit, 1..=50).text("Limite diário"));

            if state.delay_min > state.delay_max {
                state.delay_max = state.delay_min;
            }

            ui.add_space(8.0);
            let minutes = (state.daily_limit * state.delay_min) / 60;
            ui.label(
                RichText::new(format!(
                    "Com {} s de intervalo, {} mensagens levam cerca de {} min.",
                    state.delay_min, state.daily_limit, minutes
                ))
                .size(11.0)
                .color(MUTED),
            );
        });

        card(&mut cols[1], |ui| {
            section_title(ui, "Dados", "Tudo fica só neste computador.");
            ui.add_space(8.0);

            for (label, value) in [
                (
                    "Sessão do WhatsApp",
                    "~/.local/share/zap-sender/whatsapp.db",
                ),
                ("Banco do app", "~/.local/share/zap-sender/zap.db"),
                ("Permissão da pasta", "700"),
            ] {
                ui.label(RichText::new(label).size(11.0).color(MUTED));
                ui.label(RichText::new(value).monospace().size(10.5).color(TEXT));
                ui.add_space(6.0);
            }
        });
    });
}
