use std::collections::HashMap;

use leptos::{
    context::use_context, logging::warn, prelude::expect_context,
    reactive::wrappers::read::Signal,
};

use crate::TranslateContext;

pub fn use_translate()
-> impl Fn(&str, Option<HashMap<String, String>>) -> Result<String, &'static str>
{
    |id: &str, keys: Option<HashMap<String, String>>| {
        let context = expect_context::<TranslateContext>();
        let template = context
            .get_template_provider()
            .get_template(id)
            .ok_or_else(|| {
                warn!(r#"Missing translation for id "{}""#, &id);
                "TranslationError"
            })?;
        let keys = keys.unwrap_or_default();

        match template.translate_with(context.get_current_language(), &keys) {
            Ok(ok) => Ok(ok),
            Err(_) => match template
                .translate_with(context.get_fallback_language(), &keys)
            {
                Ok(ok) => Ok(ok),
                Err(_) => Err("TranslationError"),
            },
        }
    }
}

pub fn translate_signal(
    id: &str,
    keys: Option<HashMap<String, String>>,
) -> Signal<Option<String>> {
    let id = id.to_string();
    Signal::derive({
        move || {
            let context = use_context::<TranslateContext>()?;
            let template = context
                .get_template_provider()
                .get_template(&id)
                .ok_or_else(|| {
                    warn!(r#"Missing translation for id "{}""#, &id);
                    "TranslationError"
                })
                .ok()?;

            match template.translate_with(
                context.get_current_language(),
                &keys.clone().unwrap_or_default(),
            ) {
                Ok(ok) => Some(ok),
                Err(_) => template
                    .translate_with(
                        context.get_fallback_language(),
                        &Default::default(),
                    )
                    .ok(),
            }
        }
    })
}
