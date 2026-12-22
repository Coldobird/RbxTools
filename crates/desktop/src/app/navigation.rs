//! Moving between pages and dialogs, and dismissing notices.

use super::RbxApp;
use crate::{
    model::{
        running::Action,
        state::{AppState, Modal, Page},
    },
    ui::overlays::test_panel::TestPanel,
};
use gpui::Context;

impl RbxApp {
    pub fn show_page(&mut self, page: Page, cx: &mut Context<Self>) {
        self.state.page = page;
        self.loadshare_shown(page == Page::LoadShare, cx);
        cx.notify();
    }

    pub fn open_modal(&mut self, modal: Modal, cx: &mut Context<Self>) {
        self.state.modal = Some(modal);
        if modal == Modal::Settings {
            self.load_loadshare(cx);
        }
        cx.notify();
    }

    pub fn close_modal(&mut self, cx: &mut Context<Self>) {
        self.state.modal = None;
        self.show_startup_update_when_clear(cx);
        cx.notify();
    }

    /// Backdrop click or Escape. A forced restart and a running install must be answered explicitly;
    /// LoadShare's questions take it as no.
    pub fn dismiss_modal(&mut self, cx: &mut Context<Self>) {
        if self.loadshare.state.confirm.is_some() {
            self.answer(false, cx);
        } else if self.can_dismiss_modal() {
            self.close_modal(cx);
        }
    }

    pub fn can_dismiss_modal(&self) -> bool {
        self.state.modal != Some(Modal::Force) && self.can_close_modal()
    }

    /// A running install keeps its dialog open.
    pub fn can_close_modal(&self) -> bool {
        !self.state.running.has(Action::InstallUpdate)
    }

    pub fn dismiss_error(&mut self, cx: &mut Context<Self>) {
        self.show_error(None, cx);
    }

    pub fn dismiss_notice(&mut self, cx: &mut Context<Self>) {
        self.state.notice = None;
        cx.notify();
    }

    /// Enters or leaves the UI test view, starting over in the new mode.
    pub fn toggle_test_view(&mut self, cx: &mut Context<Self>) {
        if !self.state.running.is_idle() {
            return;
        }
        self.state = AppState::initial(!self.state.test_view);
        self.loadshare.reset(!self.state.test_view);
        self.test_panel = TestPanel::new(self.test_panel.shown);
        self.loadshare_shown(false, cx);
        self.start(cx);
        cx.notify();
    }
}
