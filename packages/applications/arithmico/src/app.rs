use leptos::prelude::*;
use leptos_meta::provide_meta_context;

use crate::{
    app::{
        state::StateProvider, theme::ThemeProvider,
        translation::TranslationProvider,
    },
    pages::ApplicationRouter,
};

mod state;
mod theme;
mod translation;

#[component]
pub fn App() -> impl IntoView {
    provide_meta_context();

    view! {
        <StateProvider>
            <ThemeProvider>
                <TranslationProvider>
                    <ApplicationRouter />
                </TranslationProvider>
            </ThemeProvider>
        </StateProvider>
    }
}
