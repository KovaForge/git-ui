use super::*;

impl GitCometView {
    pub(in crate::view) fn maybe_show_user_survey_on_startup(
        &mut self,
        _cx: &mut gpui::Context<Self>,
    ) {
        // User surveys are disabled in Git UI.
    }
}
