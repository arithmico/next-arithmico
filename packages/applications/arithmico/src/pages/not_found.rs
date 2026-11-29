use crate::{components::*, title::set_title};
use leptos::prelude::*;
use translate::FormattedMessage;
use ui::common::page_title::PageTitle;

#[component]
pub fn NotFoundPage() -> impl IntoView {
    set_title("not-found.page.title");

    view! {
        <PageWithSidebar>
            <PageTitle>
                <FormattedMessage id="not-found.title" />
            </PageTitle>
            <p>
                <FormattedMessage id="not-found.description" />
            </p>
        </PageWithSidebar>
    }
}
