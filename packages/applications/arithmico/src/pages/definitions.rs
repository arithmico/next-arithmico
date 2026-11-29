use leptos::prelude::*;

use crate::{
    components::PageWithSidebar,
    pages::definitions::{definitions::Definitions, header::Header},
    title::set_title,
};

mod definitions;
mod header;

#[component]
pub fn DefinitionsPage() -> impl IntoView {
    set_title("definitions.page.title");

    view! {
        <PageWithSidebar class="definitions-page">
            <Header />
            <Definitions />
        </PageWithSidebar>
    }
}
