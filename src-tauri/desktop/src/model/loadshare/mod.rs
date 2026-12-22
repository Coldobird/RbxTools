//! LoadShare's page state and wording, ported from FastSendController and FastSendView.

mod item;

pub use item::{item_views, items_note, Activity, ItemAction, ItemView};
use rbx_core::{
    addons::loadshare::{DownloadPhase, GroupPhase, GroupStatus, LoadShareService, LoadShareStatus},
    Error,
};

const CODE_PREFIX: &str = "rbx3-";
/// `rbx3-` and 46 characters: a member's address, port and the group secret.
const CODE_LENGTH: usize = 46;
pub const NOT_LIVE: &str = "LoadShare works in the installed desktop app.";

/// What the page shows when you're not inside a group.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Form {
    Groups,
    Create,
    Join,
}

/// What a yes to the open question does.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Ask {
    Leave,
    Forget(String),
    Unshare(String),
}

/// A step that needs a yes first, because it interrupts someone.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Confirm {
    pub title: String,
    pub message: String,
    pub yes: &'static str,
    pub no: &'static str,
    pub ask: Ask,
}

/// What's wrong with the form, shown under the field it belongs to.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Hints {
    pub group_name: Option<String>,
    pub name: Option<String>,
    pub code: Option<String>,
}

/// A change the backend makes; every one answers with a new status.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Command {
    SetName(String),
    CreateGroup(String),
    Join(String),
    Connect(String),
    Disconnect,
    Forget(String),
    Share(Vec<String>),
    Unshare(String),
    Download(String),
    Pause(String),
    SetSaveFolder(String),
}

impl Command {
    pub fn run(&self, service: &LoadShareService) -> Result<LoadShareStatus, Error> {
        match self {
            Self::SetName(name) => service.set_name(name),
            Self::CreateGroup(name) => service.create_group(name),
            Self::Join(code) => service.join(code),
            Self::Connect(id) => service.connect(id),
            Self::Disconnect => Ok(service.disconnect()),
            Self::Forget(id) => service.forget_group(id),
            Self::Share(paths) => service.share(paths.clone()),
            Self::Unshare(id) => Ok(service.unshare(id)),
            Self::Download(item) => service.download(item),
            Self::Pause(item) => Ok(service.pause(item)),
            Self::SetSaveFolder(folder) => service.set_save_folder(folder.clone()),
        }
    }
}

#[derive(Clone, Debug)]
pub struct LoadShareState {
    /// Commands reach the backend; false in the UI test view.
    pub live: bool,
    pub status: LoadShareStatus,
    pub form: Form,
    pub group_name: String,
    /// Your name as typed in settings, until it's saved.
    pub name_input: Option<String>,
    pub code_input: String,
    pub hints: Hints,
    pub error: Option<String>,
    pub copied: bool,
    pub confirm: Option<Confirm>,
    /// Requests still running; the page is busy until all are done.
    pending: u32,
    /// Counts statuses from commands, so a poll that started earlier is dropped.
    version: u64,
}

impl LoadShareState {
    pub fn new(live: bool) -> Self {
        Self {
            live,
            status: LoadShareStatus::default(),
            form: Form::Groups,
            group_name: String::new(),
            name_input: None,
            code_input: String::new(),
            hints: Hints::default(),
            error: None,
            copied: false,
            confirm: None,
            pending: 0,
            version: 0,
        }
    }

    pub fn busy(&self) -> bool {
        self.pending > 0
    }

    /// The name field's text: what you typed, else your name.
    pub fn name_text(&self) -> &str {
        self.name_input.as_deref().unwrap_or(&self.status.name)
    }

    pub fn in_group(&self) -> bool {
        self.status.group.as_ref().is_some_and(|g| g.phase == GroupPhase::Connected)
    }

    pub fn show_form(&mut self, form: Form) {
        self.form = form;
        self.hints = Hints::default();
        self.error = None;
    }

    pub fn set_group_name(&mut self, text: String) {
        self.group_name = text;
        self.hints.group_name = None;
    }

    pub fn set_name(&mut self, text: String) {
        self.name_input = Some(text);
        self.hints.name = None;
    }

    pub fn set_code_input(&mut self, text: String) {
        self.hints.code = code_hint(&clean(&text));
        self.code_input = text;
    }

    /// The name you typed, to save; groups you open from now on use it.
    pub fn save_name(&mut self) -> Option<Command> {
        let name = self.name_input.as_deref()?.trim().to_owned();
        if name.is_empty() {
            self.hints.name = Some("Choose the name the others see.".into());
            return None;
        }
        if name == self.status.name {
            self.name_input = None;
            return None;
        }
        Some(Command::SetName(name))
    }

    pub fn create_group(&mut self) -> Option<Command> {
        // Enter reaches here past the disabled button.
        if self.busy() {
            return None;
        }
        let name = self.group_name.trim();
        if name.is_empty() {
            self.hints = Hints { group_name: Some("Give the group a name.".into()), ..Hints::default() };
            return None;
        }
        Some(Command::CreateGroup(name.to_owned()))
    }

    pub fn join(&mut self) -> Option<Command> {
        if self.busy() {
            return None;
        }
        let code = clean(&self.code_input);
        let hint = if code.is_empty() { Some("Paste the group code.".to_owned()) } else { code_hint(&code) };
        if let Some(hint) = hint {
            self.hints = Hints { code: Some(hint), ..Hints::default() };
            return None;
        }
        Some(Command::Join(code))
    }

    /// Leaves the group, asking first when that would interrupt someone.
    pub fn disconnect(&mut self) -> Option<Command> {
        let (Some(group), Some(effects)) = (&self.status.group, self.leave_effects()) else { return Some(Command::Disconnect) };
        self.confirm = Some(Confirm { title: format!("Leave {}?", group.name), message: effects, yes: "Leave", no: "Stay here", ask: Ask::Leave });
        None
    }

    pub fn forget_group(&mut self, id: &str) {
        let Some(group) = self.status.groups.iter().find(|g| g.id == id) else { return };
        self.confirm = Some(Confirm {
            title: "Forget group?".into(),
            message: format!("{} leaves your saved groups. You can join again with a code from anyone in it.", group.name),
            yes: "Forget",
            no: "Keep it",
            ask: Ask::Forget(id.to_owned()),
        });
    }

    pub fn unshare(&mut self, id: &str) -> Option<Command> {
        let item = self.status.group.as_ref()?.items.iter().find(|i| i.id == id)?;
        if item.uploads == 0 {
            return Some(Command::Unshare(id.to_owned()));
        }
        let people = if item.uploads == 1 { "Someone is".to_owned() } else { format!("{} people are", item.uploads) };
        self.confirm = Some(Confirm {
            title: "Stop sharing?".into(),
            message: format!("{people} downloading {}. Their downloads stop. They keep the parts they received.", item.name),
            yes: "Stop sharing",
            no: "Keep sharing",
            ask: Ask::Unshare(id.to_owned()),
        });
        None
    }

    pub fn answer(&mut self, yes: bool) -> Option<Command> {
        let confirm = self.confirm.take()?;
        yes.then_some(match confirm.ask {
            Ask::Leave => Command::Disconnect,
            Ask::Forget(id) => Command::Forget(id),
            Ask::Unshare(id) => Command::Unshare(id),
        })
    }

    /// A command is on its way; `SetName` doesn't make the page busy.
    pub fn begin(&mut self, command: &Command) {
        if !matches!(command, Command::SetName(_)) {
            self.pending += 1;
            self.error = None;
        }
    }

    /// Shows a command's answer or its error.
    pub fn finish(&mut self, command: &Command, result: Result<LoadShareStatus, String>) {
        if let Command::SetName(_) = command {
            match result {
                Ok(status) => {
                    self.accept(status);
                    self.name_input = None;
                }
                Err(message) => self.hints.name = Some(message),
            }
            return;
        }
        self.pending = self.pending.saturating_sub(1);
        let status = match result {
            Ok(status) => status,
            Err(message) => return self.error = Some(message),
        };
        self.accept(status);
        match command {
            Command::CreateGroup(_) => {
                self.group_name.clear();
                self.form = Form::Groups;
                self.copied = false;
            }
            Command::Join(_) => {
                // A failed join isn't saved, so the code stays to try again.
                if self.in_group() {
                    self.code_input.clear();
                    self.form = Form::Groups;
                }
                self.copied = false;
            }
            Command::Connect(_) | Command::Disconnect => self.copied = false,
            _ => {}
        }
    }

    fn accept(&mut self, status: LoadShareStatus) {
        self.version += 1;
        self.status = status;
    }

    /// Where the next poll starts, to tell whether a command answered since.
    pub fn version(&self) -> u64 {
        self.version
    }

    /// Takes a status read since `version`, unless a command answered first;
    /// says whether anything changed.
    pub fn polled(&mut self, version: u64, status: LoadShareStatus) -> bool {
        let changed = version == self.version && self.status != status;
        if changed {
            self.status = status;
        }
        changed
    }

    /// What leaving the current group interrupts, or None if nothing.
    fn leave_effects(&self) -> Option<String> {
        let group = self.status.group.as_ref()?;
        let downloading = self.status.downloads.iter().filter(|d| matches!(d.phase, DownloadPhase::Starting | DownloadPhase::Transferring)).count();
        let mut effects = Vec::new();
        if downloading > 0 {
            let pause = if downloading == 1 { "download pauses".to_owned() } else { format!("{downloading} downloads pause") };
            effects.push(format!("Your {pause}; resume later to get the rest."));
        }
        if group.uploads > 0 {
            effects.push("Downloads from you stop, and what you share stops being shared.".to_owned());
        }
        (!effects.is_empty()).then(|| effects.join(" "))
    }
}

fn clean(code: &str) -> String {
    code.split_whitespace().collect()
}

/// Why `code` can't be a group code, or None if it may be one.
fn code_hint(code: &str) -> Option<String> {
    let whole = code.len() == CODE_PREFIX.len() + CODE_LENGTH
        && code.starts_with(CODE_PREFIX)
        && code[CODE_PREFIX.len()..].bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-');
    if code.is_empty() || whole {
        return None;
    }
    if code.starts_with("rbx1-") {
        return Some("That's an old two-person code. Ask for a group code: they start with rbx3-.".into());
    }
    if CODE_PREFIX.starts_with(code) {
        return None;
    }
    if !code.starts_with(CODE_PREFIX) {
        return Some(format!("That isn't a LoadShare group code. Group codes start with {CODE_PREFIX}"));
    }
    Some("That code is cut off. Copy the whole code and paste it again.".into())
}

/// The line under the group's name.
pub fn group_subtitle(group: &GroupStatus, my_name: &str) -> String {
    match group.phase {
        GroupPhase::Connecting => "Joining".into(),
        GroupPhase::Connected => {
            let me = group.members.iter().find(|m| m.you).map_or(my_name, |m| &m.name);
            format!("Connected as {me}")
        }
        _ => "Couldn't join".into(),
    }
}

/// The group bar's way out.
pub fn leave_label(phase: GroupPhase) -> &'static str {
    match phase {
        GroupPhase::Connected => "Disconnect",
        GroupPhase::Connecting => "Cancel",
        _ => "Close",
    }
}

/// A backend error, split into its reason and any "What to do:" advice.
pub fn explain(message: &str) -> (&str, Option<&str>) {
    let Some(at) = message.find("\nWhat to do:") else { return (message, None) };
    let reason = message[..at].strip_suffix('\r').unwrap_or(&message[..at]);
    (reason, Some(message[at + "\nWhat to do:".len()..].trim_start()))
}

#[cfg(test)]
mod tests {
    use super::{
        item::tests::{download, item},
        *,
    };
    use rbx_core::addons::loadshare::{DownloadStatus, GroupEntry, ItemStatus, MemberStatus};

    fn group(uploads: u32, items: Vec<ItemStatus>) -> GroupStatus {
        GroupStatus {
            id: "night".into(), name: "Night Shift".into(), code: "rbx3-code".into(), phase: GroupPhase::Connected, error: None, uploads,
            members: vec![MemberStatus { id: 1, name: "Me".into(), you: true }], offline: Vec::new(), items,
        }
    }

    fn in_group(group: GroupStatus, downloads: Vec<DownloadStatus>) -> LoadShareState {
        let mut state = LoadShareState::new(true);
        state.status = LoadShareStatus { name: "DESKTOP-7Q2".into(), save_folder: String::new(), groups: Vec::new(), group: Some(group), downloads };
        state
    }

    #[test]
    fn enter_never_repeats_a_request_still_running() {
        let mut state = LoadShareState::new(true);
        state.set_group_name("Night Shift".into());
        state.set_code_input(format!("{CODE_PREFIX}{}", "a".repeat(CODE_LENGTH)));
        let create = state.create_group().unwrap();
        assert!(state.join().is_some());
        state.begin(&create);
        assert!(state.create_group().is_none() && state.join().is_none());
    }

    #[test]
    fn says_why_a_pasted_code_cant_join_while_its_typed() {
        let hint = |text: &str| {
            let mut state = LoadShareState::new(true);
            state.set_code_input(text.into());
            state.hints.code
        };
        assert!(hint("rbx1-AAAA").unwrap().contains("old two-person code"));
        assert!(hint("rbx3-AAAA").unwrap().contains("cut off"));
        assert!(hint("hello").unwrap().contains("isn't a LoadShare group code"));
        assert_eq!(hint("rbx"), None);
        assert_eq!(hint(&format!("rbx3-{}", "A".repeat(46))), None);
    }

    #[test]
    fn keeps_the_pasted_code_when_no_one_answers() {
        let code = format!("rbx3-{}", "A".repeat(46));
        let mut state = LoadShareState::new(true);
        state.show_form(Form::Join);
        state.set_code_input(format!(" {code} "));
        let command = state.join().unwrap();
        assert_eq!(command, Command::Join(code.clone()));
        state.begin(&command);
        let mut failed = group(0, Vec::new());
        failed.phase = GroupPhase::Failed;
        state.finish(&command, Ok(LoadShareStatus { group: Some(failed), ..LoadShareStatus::default() }));
        assert_eq!((state.code_input.trim(), state.form, state.busy()), (code.as_str(), Form::Join, false));
    }

    #[test]
    fn asks_before_leaving_a_group_would_interrupt_downloads() {
        let mut state = in_group(group(1, Vec::new()), vec![download("i", DownloadPhase::Transferring)]);
        assert_eq!(state.disconnect(), None);
        let message = &state.confirm.as_ref().unwrap().message;
        assert!(message.contains("Your download pauses") && message.contains("Downloads from you stop"));
        assert_eq!(state.answer(true), Some(Command::Disconnect));
    }

    #[test]
    fn leaves_a_group_straight_away_when_no_one_is_interrupted() {
        let mut state = in_group(group(0, Vec::new()), Vec::new());
        assert_eq!(state.disconnect(), Some(Command::Disconnect));
        assert_eq!(state.confirm, None);
    }

    #[test]
    fn saves_the_typed_name_only_when_it_changed_and_never_an_empty_one() {
        let mut state = in_group(group(0, Vec::new()), Vec::new());
        assert_eq!(state.name_text(), "DESKTOP-7Q2");
        state.set_name("  ".into());
        assert_eq!(state.save_name(), None);
        assert_eq!(state.hints.name.as_deref(), Some("Choose the name the others see."));
        state.set_name("DESKTOP-7Q2".into());
        assert_eq!(state.save_name(), None);
        state.set_name("Rafa".into());
        assert_eq!(state.save_name(), Some(Command::SetName("Rafa".into())));
    }

    #[test]
    fn asks_before_it_stops_sharing_something_others_are_downloading() {
        let mut state = in_group(group(2, vec![item("l", true, 2)]), Vec::new());
        assert_eq!(state.unshare("l"), None);
        assert!(state.confirm.as_ref().unwrap().message.contains("2 people are downloading Files"));
        assert_eq!(state.answer(true), Some(Command::Unshare("l".into())));
        state.status.groups.push(GroupEntry { id: "night".into(), name: "Night Shift".into() });
        state.forget_group("night");
        assert_eq!(state.answer(false), None);
    }

    #[test]
    fn drops_a_poll_that_started_before_a_command_answered() {
        let mut state = LoadShareState::new(true);
        let version = state.version();
        state.begin(&Command::Disconnect);
        state.finish(&Command::Disconnect, Ok(LoadShareStatus { name: "new".into(), ..LoadShareStatus::default() }));
        state.polled(version, LoadShareStatus { name: "old".into(), ..LoadShareStatus::default() });
        assert_eq!(state.status.name, "new");
    }

    #[test]
    fn splits_advice_from_its_reason() {
        assert_eq!(explain("No route.\r\nWhat to do: Check IPv6."), ("No route.", Some("Check IPv6.")));
        assert_eq!(explain("Plain."), ("Plain.", None));
    }
}
