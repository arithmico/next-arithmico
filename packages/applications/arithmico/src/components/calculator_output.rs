use engine_protocol::Error;
use leptos::{logging::log, prelude::*};
use node::Node;

use crate::components::{CalculatorErrorOutput, DisplayNode};

#[component]
pub fn CalculatorOutput(
    #[prop(into)] value: Signal<Option<Result<Node, Error>>>,
    #[prop(optional, into)] class: Option<String>,
) -> impl IntoView {
    // Memoize value to prevent redundant DOM updates when nothing has changed.
    // This avoids triggering duplicate or unnecessary screen reader announcements
    // from the <output> live region.
    let value = Memo::new(move |_| value.get());

    view! {
        <output
            data-testid="calculator-output"
            class=format!("calculator-output {}", class.unwrap_or_default())
        >
            {move || {
                log!("test");
                match value.get() {
                    Some(result) => {
                        match result {
                            Ok(node) => view! { <DisplayNode node=node /> }.into_any(),
                            Err(error) => {
                                view! { <CalculatorErrorOutput error=error /> }.into_any()
                            }
                        }
                    }
                    None => view! { <>" "</> }.into_any(),
                }
            }}
        </output>
    }
}
