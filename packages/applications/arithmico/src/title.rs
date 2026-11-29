use leptos::{
    logging::warn,
    reactive::{effect::Effect, traits::Get},
    tachys::dom::document,
};
use translate::translate_signal;

pub fn set_title(translate_id: &str) {
    let title = translate_signal(translate_id, None);

    Effect::new(move || {
        let title = title.get().unwrap_or_else(|| {
            warn!("Failed to translate title");
            String::from("Arithmico")
        });
        document().set_title(&title);
    });
}
