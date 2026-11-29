use crate::{
    components::*, pages::reference::matching::match_reference_modules,
    state::State, title::set_title,
};
use leptos::prelude::*;
use reference_header::ReferenceHeader;
use reference_section::ReferenceSection;
use translate::use_language;
use web_state::use_state;

mod matching;
mod reference_header;
mod reference_item;
mod reference_section;

#[component]
pub fn ReferencePage() -> impl IntoView {
    let state = use_state::<State>();
    let language = use_language();
    let search_query = RwSignal::new(String::new());
    let modules = state.query(move |state| {
        let mut items = state.documentation.modules().to_vec();

        let language = language.get();
        items.sort_by_key(|a| a.name(language));
        items
    });
    let options = state.query(|state| state.create_serialize_options());
    let search_results = match_reference_modules(
        modules,
        language,
        search_query.into(),
        options,
    );
    set_title("reference.page.title");

    view! {
        <PageWithSidebar class="reference-page">
            <ReferenceHeader search_query=search_query />
            {move || {
                search_results
                    .get()
                    .into_iter()
                    .map(|module| {
                        view! { <ReferenceSection module=module /> }
                    })
                    .collect_view()
            }}

        </PageWithSidebar>
    }
}
