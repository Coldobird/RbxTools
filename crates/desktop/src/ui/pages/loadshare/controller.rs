//! What LoadShare's controls do, and its polling.

use super::Field;
use crate::{
    app::{RbxApp, Services},
    model::{
        loadshare::{self as model, Command, Form, ItemAction, LoadShareState},
        state::Page,
        testview::fixtures,
    },
    platform::file_dialog,
};
use gpui::{point, px, ClipboardItem, Context, Focusable, Window};
use rbx_core::{addons::loadshare::LoadShareService, Error};
use std::time::Duration;

const POLL: Duration = Duration::from_millis(500);
const COPIED: Duration = Duration::from_secs(2);

/// A file dialog over the window, and the paths chosen in it.
pub type Picker = fn(isize) -> Vec<String>;

impl RbxApp {
    /// Sets a test view scene; `loadshare=<fixture>` opens the page on it.
    pub fn apply_loadshare_scene(&mut self, name: &str, value: &str) -> Result<(), String> {
        let state = &mut self.loadshare.state;
        match name {
            "loadshare" => {
                state.status = fixtures::loadshare(value).ok_or_else(|| format!("Unknown LoadShare scene {value}"))?;
                state.live = true;
                self.state.page = Page::LoadShare;
            }
            "loadshare-form" => {
                let (form, field) = if value == "join" { (Form::Join, Field::Code) } else { (Form::Create, Field::GroupName) };
                state.form = form;
                self.loadshare.focus_next = Some(field);
            }
            "loadshare-code" => state.set_code_input(value.to_owned()),
            "loadshare-scroll" => {
                let y: f32 = value.parse().map_err(|_| format!("Bad scroll {value}"))?;
                self.loadshare.scroll_to = Some(y);
            }
            "loadshare-confirm" => {
                let _ = state.disconnect();
            }
            _ => return Err(format!("Unknown scene {name}")),
        }
        Ok(())
    }

    /// Mirrors the state's text into the fields that aren't being typed in.
    pub fn sync_loadshare_fields(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let state = &self.loadshare.state;
        let fields = [
            (&self.loadshare.group_name, state.group_name.clone(), state.hints.group_name.is_some()),
            (&self.loadshare.code, state.code_input.clone(), state.hints.code.is_some()),
            (&self.loadshare.name, state.name_text().to_owned(), state.hints.name.is_some()),
        ];
        for (field, text, invalid) in fields {
            field.update(cx, |input, cx| {
                if !input.is_focused(window) {
                    input.set_text(&text, cx);
                }
                input.set_invalid(invalid, cx);
            });
        }
        if let Some(y) = self.loadshare.scroll_to {
            self.loadshare.items.handle.set_offset(point(px(0.), px(-y)));
            if f32::from(self.loadshare.items.handle.max_offset().y) >= y {
                self.loadshare.scroll_to = None;
            }
            cx.notify();
        }
        if let Some(next) = self.loadshare.focus_next.take() {
            let field = if next == Field::GroupName { &self.loadshare.group_name } else { &self.loadshare.code };
            window.focus(&field.focus_handle(cx), cx);
        }
    }

    pub fn loadshare_edit(&mut self, change: impl FnOnce(&mut LoadShareState), cx: &mut Context<Self>) {
        change(&mut self.loadshare.state);
        cx.notify();
    }

    /// Polls the backend while the page is open.
    pub fn loadshare_shown(&mut self, shown: bool, cx: &mut Context<Self>) {
        self.loadshare.poll = (shown && !self.state.test_view).then(|| {
            cx.spawn(async move |this, cx| {
                while poll_once(&this, cx).await {
                    cx.background_executor().timer(POLL).await;
                }
            })
        });
    }

    /// Reads the status once, for Settings shown while the page is closed.
    pub fn load_loadshare(&mut self, cx: &mut Context<Self>) {
        if self.state.test_view || self.loadshare.poll.is_some() {
            return;
        }
        cx.spawn(async move |this, cx| poll_once(&this, cx).await).detach();
    }

    /// Runs `work` on the backend, then hands its result, or its error's words, to `then`.
    fn with_backend<T: Send + 'static>(
        &mut self,
        work: impl FnOnce(&LoadShareService) -> Result<T, Error> + Send + 'static,
        then: impl FnOnce(&mut LoadShareState, Result<T, String>) + 'static,
        cx: &mut Context<Self>,
    ) {
        if self.state.test_view {
            return self.loadshare_edit(|state| then(state, Err(model::NOT_LIVE.into())), cx);
        }
        let service = cx.global::<Services>().loadshare.clone();
        let working = cx.background_executor().spawn(async move { work(&service).map_err(|error| error.message().to_owned()) });
        cx.spawn(async move |this, cx| {
            let result = working.await;
            let _ = this.update(cx, |app, cx| app.loadshare_edit(|state| then(state, result), cx));
        })
        .detach();
    }

    /// Sends `command` to the backend and shows its answer or its error.
    pub fn send(&mut self, command: Command, cx: &mut Context<Self>) {
        self.loadshare_edit(|state| state.begin(&command), cx);
        let sent = command.clone();
        self.with_backend(move |service| sent.run(service), move |state, result| state.finish(&command, result), cx);
    }

    /// Answers LoadShare's question.
    pub fn answer(&mut self, yes: bool, cx: &mut Context<Self>) {
        self.loadshare_do(|state| state.answer(yes), cx);
    }

    /// Applies a page action, sending the command it returns, if any.
    pub fn loadshare_do(&mut self, action: impl FnOnce(&mut LoadShareState) -> Option<Command>, cx: &mut Context<Self>) {
        match action(&mut self.loadshare.state) {
            Some(command) => self.send(command, cx),
            None => cx.notify(),
        }
    }

    pub fn show_loadshare_form(&mut self, form: Form, cx: &mut Context<Self>) {
        self.loadshare.state.show_form(form);
        self.loadshare.focus_next = match form {
            Form::Create => Some(Field::GroupName),
            Form::Join => Some(Field::Code),
            Form::Groups => None,
        };
        cx.notify();
    }

    pub fn copy_code(&mut self, cx: &mut Context<Self>) {
        let Some(group) = &self.loadshare.state.status.group else { return };
        cx.write_to_clipboard(ClipboardItem::new_string(group.code.clone()));
        self.loadshare_edit(|state| (state.copied, state.error) = (true, None), cx);
        self.loadshare.copied = Some(self.after(COPIED, cx, |app, _| app.loadshare.state.copied = false));
    }

    /// Asks Windows for paths, then shares them or saves to them.
    pub fn pick(&mut self, picker: Picker, to_command: fn(Vec<String>) -> Command, cx: &mut Context<Self>) {
        if self.state.test_view {
            return self.loadshare_edit(|state| state.error = Some(model::NOT_LIVE.into()), cx);
        }
        let owner = self.hwnd;
        cx.spawn(async move |this, cx| {
            let paths = cx.background_executor().spawn(async move { picker(owner) }).await;
            if !paths.is_empty() {
                let _ = this.update(cx, |app, cx| app.send(to_command(paths), cx));
            }
        })
        .detach();
    }

    /// Opens a folder in Explorer; only its errors show.
    pub fn open_folder(&mut self, item: Option<String>, cx: &mut Context<Self>) {
        self.with_backend(
            move |service| if let Some(item) = item { service.show_download(&item) } else { service.open_save_folder() },
            |state, result| if let Err(error) = result { state.error = Some(error) },
            cx,
        );
    }

    pub fn item_action(&mut self, action: ItemAction, id: String, cx: &mut Context<Self>) {
        match action {
            ItemAction::Download | ItemAction::Resume => self.send(Command::Download(id), cx),
            ItemAction::Pause => self.send(Command::Pause(id), cx),
            ItemAction::Pausing => {}
            ItemAction::Show => self.open_folder(Some(id), cx),
            ItemAction::StopSharing => self.loadshare_do(|state| state.unshare(&id), cx),
        }
    }
}

fn path_strings(paths: impl IntoIterator<Item = std::path::PathBuf>) -> Vec<String> {
    paths.into_iter().map(|path| path.display().to_string()).collect()
}

pub fn pick_files(owner: isize) -> Vec<String> {
    path_strings(file_dialog::choose_files(owner))
}

pub fn pick_share_folder(owner: isize) -> Vec<String> {
    path_strings(file_dialog::choose_folder(owner, "Choose a folder to share"))
}

pub fn pick_save_folder(owner: isize) -> Vec<String> {
    path_strings(file_dialog::choose_folder(owner, "Choose where to save downloads"))
}

/// Reads the backend's status once and shows it if it changed; false once the app is gone.
async fn poll_once(this: &gpui::WeakEntity<RbxApp>, cx: &mut gpui::AsyncApp) -> bool {
    let Ok(version) = this.update(cx, |app, _| app.loadshare.state.version()) else { return false };
    let service = cx.update(|cx| cx.global::<Services>().loadshare.clone());
    let status = cx.background_executor().spawn(async move { service.status() }).await;
    this.update(cx, |app, cx| {
        if app.loadshare.state.polled(version, status) {
            cx.notify();
        }
    })
    .is_ok()
}
