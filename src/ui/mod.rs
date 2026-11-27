mod config;
mod conexao;
mod contatos;
mod disparo;
mod historico;

use eframe::egui::{self, Color32, FontId, Margin, RichText, Stroke, TextStyle};

use crate::app::{AppState, Connection, Screen};
use crate::store::Store;
use crate::wa::Engine;

pub const BG: Color32 = Color32::from_rgb(10, 15, 13);
pub const SIDEBAR: Color32 = Color32::from_rgb(14, 21, 18);
pub const CARD: Color32 = Color32::from_rgb(18, 27, 23);
pub const CARD_HOVER: Color32 = Color32::from_rgb(24, 36, 31);
pub const INPUT: Color32 = Color32::from_rgb(13, 20, 17);
pub const BORDER: Color32 = Color32::from_rgb(32, 46, 40);
pub const TEXT: Color32 = Color32::from_rgb(232, 240, 236);
pub const MUTED: Color32 = Color32::from_rgb(143, 163, 154);
pub const ACCENT: Color32 = Color32::from_rgb(37, 211, 102);
pub const ACCENT_DIM: Color32 = Color32::from_rgb(22, 61, 42);
pub const WARN: Color32 = Color32::from_rgb(240, 180, 80);

pub fn install_theme(ctx: &egui::Context) {
    ctx.set_theme(egui::Theme::Dark);
    let mut style = (*ctx.style_of(egui::Theme::Dark)).clone();
    let mut visuals = egui::Visuals::dark();

    visuals.panel_fill = BG;
    visuals.window_fill = CARD;
    visuals.extreme_bg_color = INPUT;
    visuals.faint_bg_color = CARD;
    visuals.override_text_color = Some(TEXT);
    visuals.selection.bg_fill = ACCENT_DIM;
    visuals.selection.stroke = Stroke::new(1.0, ACCENT);

    visuals.widgets.noninteractive.bg_fill = CARD;
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0, MUTED);
    visuals.widgets.inactive.bg_fill = CARD;
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0, TEXT);
    visuals.widgets.hovered.bg_fill = CARD_HOVER;
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0, TEXT);
    visuals.widgets.active.bg_fill = ACCENT_DIM;
    visuals.widgets.active.fg_stroke = Stroke::new(1.0, TEXT);

    style.visuals = visuals;
    style.spacing.item_spacing = egui::vec2(10.0, 10.0);
    style.spacing.button_padding = egui::vec2(14.0, 9.0);
    style.spacing.interact_size.y = 34.0;
    style
        .text_styles
        .insert(TextStyle::Heading, FontId::proportional(24.0));
    style
        .text_styles
        .insert(TextStyle::Body, FontId::proportional(14.0));
    style
        .text_styles
        .insert(TextStyle::Button, FontId::proportional(14.0));
    style
        .text_styles
        .insert(TextStyle::Small, FontId::proportional(11.0));

    ctx.set_style_of(egui::Theme::Dark, style);
}

pub fn shell(ui: &mut egui::Ui, state: &mut AppState, engine: &Engine, store: Option<&Store>) {
    egui::Panel::left("sidebar")
        .resizable(false)
        .exact_size(228.0)
        .frame(
            egui::Frame::NONE
                .fill(SIDEBAR)
                .inner_margin(Margin::symmetric(16, 18)),
        )
        .show(ui, |ui| sidebar(ui, state));

    egui::CentralPanel::default()
        .frame(
            egui::Frame::NONE
                .fill(BG)
                .inner_margin(Margin::symmetric(30, 24)),
        )
        .show(ui, |ui| {
            header(ui, state);
            ui.add_space(20.0);
            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .show(ui, |ui| match state.screen {
                    Screen::Conexao => conexao::show(ui, state, engine),
                    Screen::Contatos => contatos::show(ui, state, engine, store),
                    Screen::Disparo => disparo::show(ui, state, engine, store),
                    Screen::Historico => historico::show(ui, state, store),
                    Screen::Config => config::show(ui, state),
                });
        });
}

fn sidebar(ui: &mut egui::Ui, state: &mut AppState) {
    ui.horizontal(|ui| {
        egui::Frame::NONE
            .fill(ACCENT)
            .corner_radius(10)
            .inner_margin(Margin::symmetric(9, 7))
            .show(ui, |ui| {
                ui.label(RichText::new("✈").size(16.0).color(BG));
            });
        ui.add_space(2.0);
        ui.vertical(|ui| {
            ui.label(RichText::new("Zap Sender").size(16.0).strong().color(TEXT));
            ui.label(RichText::new("envio em lote").size(11.0).color(MUTED));
        });
    });

    ui.add_space(26.0);

    for screen in Screen::ALL {
        let selected = state.screen == screen;
        let text = RichText::new(screen.label())
            .size(14.0)
            .color(if selected { TEXT } else { MUTED });
        let button = egui::Button::new(text)
            .fill(if selected {
                ACCENT_DIM
            } else {
                Color32::TRANSPARENT
            })
            .corner_radius(10)
            .min_size(egui::vec2(ui.available_width(), 38.0));
        if ui.add(button).clicked() {
            state.screen = screen;
        }
    }

    ui.with_layout(egui::Layout::bottom_up(egui::Align::LEFT), |ui| {
        ui.label(RichText::new("v0.1.0 · M7").size(10.0).color(MUTED));
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            ui.label(
                RichText::new("●")
                    .size(12.0)
                    .color(match state.connection {
                        Connection::Connected => ACCENT,
                        Connection::Connecting => WARN,
                        Connection::Disconnected => MUTED,
                    }),
            );
            ui.label(
                RichText::new(match state.connection {
                    Connection::Connected => "Conectado",
                    Connection::Connecting => "Conectando",
                    Connection::Disconnected => "Desconectado",
                })
                .size(12.0)
                .color(MUTED),
            );
        });
    });
}

fn header(ui: &mut egui::Ui, state: &AppState) {
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            ui.label(
                RichText::new(state.screen.title())
                    .size(26.0)
                    .strong()
                    .color(TEXT),
            );
            ui.label(
                RichText::new(state.screen.subtitle())
                    .size(12.5)
                    .color(MUTED),
            );
        });
        ui.with_layout(
            egui::Layout::right_to_left(egui::Align::Center),
            |ui| {
                let (label, color) = match state.connection {
                    Connection::Connected => ("● Conectado", ACCENT),
                    Connection::Connecting => ("● Conectando", WARN),
                    Connection::Disconnected => ("● Desconectado", MUTED),
                };
                egui::Frame::NONE
                    .fill(CARD)
                    .stroke(Stroke::new(1.0, BORDER))
                    .corner_radius(20)
                    .inner_margin(Margin::symmetric(12, 6))
                    .show(ui, |ui| {
                        ui.label(RichText::new(label).size(11.0).strong().color(color));
                    });
            },
        );
    });
}

pub fn card(ui: &mut egui::Ui, add_contents: impl FnOnce(&mut egui::Ui)) {
    egui::Frame::NONE
        .fill(CARD)
        .stroke(Stroke::new(1.0, BORDER))
        .corner_radius(14)
        .inner_margin(Margin::same(20))
        .show(ui, add_contents);
}

pub fn section_title(ui: &mut egui::Ui, title: &str, hint: &str) {
    ui.label(RichText::new(title).size(15.0).strong().color(TEXT));
    if !hint.is_empty() {
        ui.label(RichText::new(hint).size(11.5).color(MUTED));
    }
    ui.add_space(4.0);
}

pub fn badge(ui: &mut egui::Ui, text: &str, color: Color32) {
    egui::Frame::NONE
        .fill(color.gamma_multiply(0.15))
        .corner_radius(20)
        .inner_margin(Margin::symmetric(8, 3))
        .show(ui, |ui| {
            ui.label(RichText::new(text).size(10.5).strong().color(color));
        });
}
