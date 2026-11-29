use crate::{components::PageWithSidebar, title::set_title};
use history_header::HistoryHeader;
use history_list::HistoryList;
use leptos::prelude::*;

mod history_header;
mod history_item;
mod history_list;

#[component]
pub fn HistoryPage() -> impl IntoView {
    set_title("history.page.title");

    view! {
        <PageWithSidebar class="history-page">
            <HistoryHeader />
            <HistoryList />
        </PageWithSidebar>
    }
}
