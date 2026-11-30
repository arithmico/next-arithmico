use leptos::prelude::*;
use leptos_router::components::*;
use leptos_router::path;

use crate::pages::home::HomePage;
use crate::pages::not_found::NotFoundPage;

mod home;
mod not_found;

#[component]
pub fn ApplicationRouter() -> impl IntoView {
    view! {
        <Router>
            <Routes fallback=NotFoundPage>
                <Route path=path!("/") view=HomePage />
            </Routes>
        </Router>
    }
}
