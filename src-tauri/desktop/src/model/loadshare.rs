//! LoadShare's page state and wording, ported from FastSendController and FastSendView.

use rbx_core::addons::fast_send::{DownloadStatus, FastSendService, FastSendStatus, GroupPhase, GroupStatus, ItemStatus};
use rbx_core::Error;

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
    pub fn run(&self, service: &FastSendService) -> Result<FastSendStatus, Error> {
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
    pub status: FastSendStatus,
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
            status: FastSendStatus::default(),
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
        let name = self.group_name.trim();
        if name.is_empty() {
            self.hints = Hints { group_name: Some("Give the group a name.".into()), ..Hints::default() };
            return None;
        }
        Some(Command::CreateGroup(name.to_owned()))
    }

    pub fn join(&mut self) -> Option<Command> {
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
    pub fn finish(&mut self, command: &Command, result: Result<FastSendStatus, String>) {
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

    fn accept(&mut self, status: FastSendStatus) {
        self.version += 1;
        self.status = status;
    }

    /// Where the next poll starts, to tell whether a command answered since.
    pub fn version(&self) -> u64 {
        self.version
    }

    /// A poll's reading, unless a command's newer answer arrived meanwhile.
    /// Takes a status read since `version`, unless a command answered first;
    /// says whether anything changed.
    pub fn polled(&mut self, version: u64, status: FastSendStatus) -> bool {
        let changed = version == self.version && self.status != status;
        if changed {
            self.status = status;
        }
        changed
    }

    /// What leaving the current group interrupts, or None if nothing.
    fn leave_effects(&self) -> Option<String> {
        let group = self.status.group.as_ref()?;
        let downloading = self.status.downloads.iter().filter(|d| d.phase == "starting" || d.phase == "transferring").count();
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

/// The action a shared item's row offers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ItemAction {
    Download,
    Pause,
    Pausing,
    Resume,
    Show,
    StopSharing,
}

/// What's happening to an item right now, shown by its row's arrow.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Activity {
    Downloading,
    Uploading,
    Checking,
    Idle,
}

/// Wording and numbers the page shows for one shared item and its download.
/// An item can be gone while its paused download stays listed.
#[derive(Clone, Copy, Debug)]
pub struct ItemView<'a> {
    pub item: Option<&'a ItemStatus>,
    pub download: Option<&'a DownloadStatus>,
    /// The group's list is out of reach, so a missing item may still be shared.
    offline: bool,
}

impl<'a> ItemView<'a> {
    fn phase(&self) -> Option<&'a str> {
        self.download.map(|d| d.phase.as_str())
    }

    pub fn id(&self) -> &'a str {
        self.item.map_or_else(|| self.download.unwrap().item.as_str(), |i| &i.id)
    }

    pub fn name(&self) -> &'a str {
        self.item.map_or_else(|| self.download.unwrap().name.as_str(), |i| &i.name)
    }

    pub fn mine(&self) -> bool {
        self.item.is_some_and(|i| i.mine)
    }

    pub fn is_running(&self) -> bool {
        matches!(self.phase(), Some("starting" | "transferring" | "pausing"))
    }

    /// The row's class: its download phase, else `mine` or `offered`.
    pub fn row_phase(&self) -> &'a str {
        self.phase().unwrap_or(if self.mine() { "mine" } else { "offered" })
    }

    pub fn action(&self) -> Option<ItemAction> {
        if self.mine() {
            return Some(ItemAction::StopSharing);
        }
        match self.phase() {
            None => Some(ItemAction::Download),
            // Only offered while listed: outside the group, a paused download can't resume yet.
            Some("starting" | "transferring") => self.item.map(|_| ItemAction::Pause),
            Some("pausing") => Some(ItemAction::Pausing),
            Some("done") => Some(ItemAction::Show),
            Some(_) => self.item.map(|_| ItemAction::Resume),
        }
    }

    /// Who shares it, and how big it is.
    pub fn summary(&self) -> String {
        let (owner, total, files) = match (self.item, self.download) {
            (Some(i), _) => (if i.mine { "You" } else { i.owner.as_str() }, i.total_bytes, i.file_count),
            (None, Some(d)) => (d.owner.as_str(), d.total_bytes, d.file_count),
            (None, None) => unreachable!("a view has an item or a download"),
        };
        let mut parts = vec![owner.to_owned()];
        if self.item.is_some_and(|i| i.folder) {
            parts.push("Folder".into());
            parts.push(format!("{files} {}", if files == 1 { "file" } else { "files" }));
        }
        if total > 0 {
            parts.push(format_bytes(total as f64));
        }
        parts.join(" · ")
    }

    pub fn activity(&self) -> Activity {
        if let Some(item) = self.item.filter(|i| i.mine) {
            return if item.uploads > 0 { Activity::Uploading } else { Activity::Idle };
        }
        match self.phase() {
            Some("starting") => Activity::Checking,
            Some("transferring") => Activity::Downloading,
            _ => Activity::Idle,
        }
    }

    /// What the row's arrow says on hover.
    // shortcut: the web shows this as the arrow's `title` tooltip; tooltips aren't ported yet, so only tests read it.
    #[cfg(test)]
    pub fn activity_label(&self) -> String {
        match self.activity() {
            Activity::Checking => "Checking saved parts".into(),
            Activity::Downloading => "Downloading".into(),
            Activity::Uploading => format!("{} downloading from you", self.item.unwrap().uploads),
            Activity::Idle if self.mine() => "Shared by you".into(),
            Activity::Idle => self.state().unwrap_or("Not downloaded yet").into(),
        }
    }

    /// How it ended up, shown at the row's right; what's happening now shows in its arrow instead.
    pub fn state(&self) -> Option<&'static str> {
        if self.mine() {
            return None;
        }
        match self.phase()? {
            "pausing" => Some("Pausing"),
            "paused" => Some(if self.item.is_some() || self.offline { "Paused" } else { "No longer shared" }),
            "done" => Some("Downloaded"),
            "failed" => Some("Stopped"),
            _ => None,
        }
    }

    pub fn percent(&self) -> f64 {
        let Some(d) = self.download else { return 0. };
        if d.phase == "done" {
            return 100.;
        }
        if d.total_bytes > 0 { (d.done_bytes as f64 / d.total_bytes as f64 * 100.).min(100.) } else { 0. }
    }

    /// Bytes and percent so far, for running and paused downloads.
    pub fn progress(&self) -> Option<String> {
        let d = self.download.filter(|d| d.phase != "done" && d.total_bytes > 0)?;
        let bytes = format!("{} of {}", format_bytes(d.done_bytes as f64), format_bytes(d.total_bytes as f64));
        Some(if d.phase == "starting" { bytes } else { format!("{bytes} · {:.1}%", self.percent()) })
    }

    /// The meter shows while running, and for stopped downloads that got somewhere.
    pub fn shows_meter(&self) -> bool {
        self.is_running() || self.download.is_some_and(|d| (d.phase == "paused" || d.phase == "failed") && d.done_bytes > 0)
    }

    pub fn speed(&self) -> Option<String> {
        let d = self.download.filter(|d| d.phase == "transferring")?;
        Some(format!("{}/s", format_bytes(d.bytes_per_second)))
    }

    pub fn time_left(&self) -> Option<String> {
        let d = self.download.filter(|d| d.phase == "transferring")?;
        if d.bytes_per_second < 1. {
            return Some("Estimating time left".into());
        }
        Some(format_duration((d.total_bytes - d.done_bytes.min(d.total_bytes)) as f64 / d.bytes_per_second))
    }

    pub fn error(&self) -> Option<String> {
        let d = self.download.filter(|d| d.phase == "failed")?;
        let reason = d.error.as_deref().unwrap_or("The download stopped.");
        Some(if self.action() == Some(ItemAction::Resume) { format!("{reason} Press Resume to get the rest.") } else { reason.to_owned() })
    }
}

/// Pairs each shared item with its download, then lists downloads whose item is gone.
pub fn item_views<'a>(items: &'a [ItemStatus], downloads: &'a [DownloadStatus], offline: bool) -> Vec<ItemView<'a>> {
    let paired = items.iter().map(|item| ItemView { item: Some(item), download: downloads.iter().find(|d| d.item == item.id), offline: false });
    let orphans = downloads.iter().filter(|d| !items.iter().any(|i| i.id == d.item)).map(|d| ItemView { item: None, download: Some(d), offline });
    paired.chain(orphans).collect()
}

/// The note beside the list's heading.
pub fn items_note(views: &[ItemView]) -> String {
    let running = views.iter().filter(|v| v.is_running()).count();
    if running > 0 {
        return format!("{running} {} in progress", if running == 1 { "download" } else { "downloads" });
    }
    if views.iter().any(|v| !v.mine()) { "Choose what to download.".into() } else { String::new() }
}

pub fn format_bytes(bytes: f64) -> String {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let (mut value, mut unit) = (bytes, 0);
    while value >= 1024. && unit < UNITS.len() - 1 {
        value /= 1024.;
        unit += 1;
    }
    let digits = if unit == 0 || value >= 100. { 0 } else { 1 };
    format!("{value:.digits$} {}", UNITS[unit])
}

fn format_duration(seconds: f64) -> String {
    if seconds < 60. {
        return format!("{}s left", seconds.ceil());
    }
    let minutes = (seconds / 60.).ceil() as u64;
    if minutes < 60 {
        return format!("{minutes} min left");
    }
    format!("{} h {} min left", minutes / 60, minutes % 60)
}

#[cfg(test)]
mod tests {
    use super::*;
    use rbx_core::addons::fast_send::{GroupEntry, MemberStatus};

    fn item(id: &str, mine: bool, uploads: u32) -> ItemStatus {
        ItemStatus { id: id.into(), name: "Files".into(), owner: "Mina".into(), total_bytes: 100, file_count: 1, folder: false, mine, uploads }
    }

    fn download(id: &str, phase: &str) -> DownloadStatus {
        DownloadStatus {
            item: id.into(), name: "Files".into(), owner: "Mina".into(), phase: phase.into(),
            total_bytes: 100, done_bytes: 40, bytes_per_second: 10., file_count: 1, error: None,
        }
    }

    fn group(uploads: u32, items: Vec<ItemStatus>) -> GroupStatus {
        GroupStatus {
            id: "night".into(), name: "Night Shift".into(), code: "rbx3-code".into(), phase: GroupPhase::Connected, error: None, uploads,
            members: vec![MemberStatus { id: 1, name: "Me".into(), you: true }], offline: Vec::new(), items,
        }
    }

    fn in_group(group: GroupStatus, downloads: Vec<DownloadStatus>) -> LoadShareState {
        let mut state = LoadShareState::new(true);
        state.status = FastSendStatus { name: "DESKTOP-7Q2".into(), save_folder: String::new(), groups: Vec::new(), group: Some(group), downloads };
        state
    }

    #[test]
    fn offers_each_item_the_one_action_its_download_allows() {
        let items = [item("offered", false, 0), item("running", false, 0), item("paused", false, 0), item("done", false, 0), item("mine", true, 2)];
        let downloads = [download("running", "transferring"), download("paused", "paused"), download("done", "done")];
        let rows: Vec<_> = item_views(&items, &downloads, false)
            .iter()
            .map(|v| (v.id().to_owned(), v.action(), v.state(), v.activity(), v.activity_label()))
            .collect();
        assert_eq!(rows, [
            ("offered".into(), Some(ItemAction::Download), None, Activity::Idle, "Not downloaded yet".into()),
            ("running".into(), Some(ItemAction::Pause), None, Activity::Downloading, "Downloading".into()),
            ("paused".into(), Some(ItemAction::Resume), Some("Paused"), Activity::Idle, "Paused".into()),
            ("done".into(), Some(ItemAction::Show), Some("Downloaded"), Activity::Idle, "Downloaded".into()),
            ("mine".into(), Some(ItemAction::StopSharing), None, Activity::Uploading, "2 downloading from you".into()),
        ]);
    }

    #[test]
    fn keeps_downloads_whose_item_is_gone_without_a_way_to_resume() {
        let gone = [download("gone", "paused")];
        let view = item_views(&[], &gone, false)[0];
        assert_eq!((view.action(), view.state(), view.progress().as_deref()), (None, Some("No longer shared"), Some("40 B of 100 B · 40.0%")));
        assert_eq!(item_views(&[], &gone, true)[0].state(), Some("Paused"));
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
        state.finish(&command, Ok(FastSendStatus { group: Some(failed), ..FastSendStatus::default() }));
        assert_eq!((state.code_input.trim(), state.form, state.busy()), (code.as_str(), Form::Join, false));
    }

    #[test]
    fn asks_before_leaving_a_group_would_interrupt_downloads() {
        let mut state = in_group(group(1, Vec::new()), vec![download("i", "transferring")]);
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
        state.finish(&Command::Disconnect, Ok(FastSendStatus { name: "new".into(), ..FastSendStatus::default() }));
        state.polled(version, FastSendStatus { name: "old".into(), ..FastSendStatus::default() });
        assert_eq!(state.status.name, "new");
    }

    #[test]
    fn formats_sizes_times_and_advice_like_the_web_page() {
        assert_eq!([format_bytes(512.), format_bytes(1536.), format_bytes(150. * 1024. * 1024.)], ["512 B", "1.5 KB", "150 MB"]);
        assert_eq!([format_duration(9.2), format_duration(61.), format_duration(3720.)], ["10s left", "2 min left", "1 h 2 min left"]);
        assert_eq!(explain("No route.\r\nWhat to do: Check IPv6."), ("No route.", Some("Check IPv6.")));
        assert_eq!(explain("Plain."), ("Plain.", None));
    }
}
