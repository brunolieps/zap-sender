use eframe::egui::{self, IconData};
use zap_sender::app::ZapSenderApp;

fn window_icon() -> Option<IconData> {
    let image = image::load_from_memory(include_bytes!("../assets/icon.png"))
        .ok()?
        .to_rgba8();
    let (width, height) = image.dimensions();
    Some(IconData {
        rgba: image.into_raw(),
        width,
        height,
    })
}

fn main() -> eframe::Result {
    let mut viewport = egui::ViewportBuilder::default()
        .with_inner_size([1120.0, 740.0])
        .with_min_inner_size([920.0, 620.0])
        .with_title("Zap Sender");

    if let Some(icon) = window_icon() {
        viewport = viewport.with_icon(icon);
    }

    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };

    eframe::run_native(
        "Zap Sender",
        options,
        Box::new(|cc| Ok(Box::new(ZapSenderApp::new(cc)))),
    )
}
