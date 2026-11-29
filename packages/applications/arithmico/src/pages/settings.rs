use decimal_places::DecimalPlacesSetting;
use leptos::prelude::*;
use settings_section::SettingsSection;
use translate::FormattedMessage;
use ui::{common::page_title::PageTitle, container::page_header::PageHeader};
use web_state::use_state;

use crate::{
    components::*,
    pages::settings::{
        angle_unit::AngleUnitSetting, language::LanguageSetting,
        number_representation::NumberRepresentationSetting,
        override_decimal_format::OverrideDecimalFormatSetting,
        theme::ThemeSetting,
    },
    state::{ResetSettingsAction, State},
    title::set_title,
};

mod angle_unit;
mod decimal_places;
mod language;
mod number_representation;
mod override_decimal_format;
mod settings_section;
mod theme;

#[component]
pub fn SettingsPage() -> impl IntoView {
    let state = use_state::<State>();
    set_title("settings.page.title");

    view! {
        <PageWithSidebar class="settings-page">
            <PageHeader>
                <PageTitle>
                    <FormattedMessage id="settings.title" />
                </PageTitle>
            </PageHeader>

            <SettingsSection title="settings.section.general">
                <LanguageSetting />
                <ThemeSetting />
            </SettingsSection>

            <SettingsSection title="settings.section.calculator">
                <NumberRepresentationSetting />
                <OverrideDecimalFormatSetting />
                <DecimalPlacesSetting />
                <AngleUnitSetting />
            </SettingsSection>

            <SettingsSection title="settings.section.misc">
                <div class="reset-settings-container">
                    <span>
                        <FormattedMessage id="settings.section.reset-settings" />
                    </span>
                    <button
                        class="reset-settings-button"
                        on:click=move |_| {
                            state.dispatch(ResetSettingsAction::new());
                        }
                    >
                        <FormattedMessage id="settings.section.reset-settings.reset" />
                    </button>
                </div>
            </SettingsSection>
        </PageWithSidebar>
    }
}
