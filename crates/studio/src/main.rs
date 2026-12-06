fn main() -> iced::Result {
    #[cfg(target_arch = "wasm32")]
    {
        console_log::init().expect("No se pudo iniciar el registro WASM");
        std::panic::set_hook(Box::new(console_error_panic_hook::hook));
    }

    let mut app = iced::application(
        studio::boot,
        studio::update,
        studio::view,
    )
    .title("AI Game Studio")
    .theme(|_: &studio::StudioApp| iced::Theme::Dark)
    .subscription(studio::subscription)
    .default_font(iced::Font::with_name("DejaVu Sans"));

    for font in iced_markdown_editor::FONTS {
        app = app.font(font);
    }

    app.run()
}
