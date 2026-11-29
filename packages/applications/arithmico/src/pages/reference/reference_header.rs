use leptos::prelude::*;
use translate::{FormattedMessage, use_translate};
use ui::{common::page_title::PageTitle, container::page_header::PageHeader};

#[component]
pub fn ReferenceHeader(search_query: RwSignal<String>) -> impl IntoView {
    let translate = use_translate();

    view! {
        <PageHeader>
            <PageTitle>
                <FormattedMessage id="reference.title" />
            </PageTitle>
            <input
                type="search"
                class="reference-search"
                placeholder=move || {
                    translate("reference.search", None)
                        .unwrap_or(String::from("TranslationError"))
                }
                bind:value=search_query
            />
        </PageHeader>
    }
}
