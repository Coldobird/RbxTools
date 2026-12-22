//! One shared item's row: its action, wording and numbers.

use rbx_core::addons::loadshare::{DownloadPhase, DownloadStatus, ItemStatus};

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

impl ItemAction {
    pub fn label(self) -> &'static str {
        match self {
            Self::Download => "Download",
            Self::Pause | Self::Pausing => "Pause",
            Self::Resume => "Resume",
            Self::Show => "Show in folder",
            Self::StopSharing => "Stop sharing",
        }
    }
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
        matches!(self.row_phase(), Some(DownloadPhase::Starting | DownloadPhase::Transferring | DownloadPhase::Pausing))
    }

    /// Its download's phase; without one it's [`Self::mine`], or offered to you.
    pub fn row_phase(&self) -> Option<DownloadPhase> {
        self.download.map(|d| d.phase)
    }

    pub fn action(&self) -> Option<ItemAction> {
        if self.mine() {
            return Some(ItemAction::StopSharing);
        }
        match self.row_phase() {
            None => Some(ItemAction::Download),
            // Only offered while listed: outside the group, a paused download can't resume yet.
            Some(DownloadPhase::Starting | DownloadPhase::Transferring) => self.item.map(|_| ItemAction::Pause),
            Some(DownloadPhase::Pausing) => Some(ItemAction::Pausing),
            Some(DownloadPhase::Done) => Some(ItemAction::Show),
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
        match self.row_phase() {
            Some(DownloadPhase::Starting) => Activity::Checking,
            Some(DownloadPhase::Transferring) => Activity::Downloading,
            _ => Activity::Idle,
        }
    }

    /// What the row's arrow says on hover.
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
        match self.row_phase()? {
            DownloadPhase::Pausing => Some("Pausing"),
            DownloadPhase::Paused => Some(if self.item.is_some() || self.offline { "Paused" } else { "No longer shared" }),
            DownloadPhase::Done => Some("Downloaded"),
            DownloadPhase::Failed => Some("Stopped"),
            _ => None,
        }
    }

    pub fn percent(&self) -> f64 {
        let Some(d) = self.download else { return 0. };
        if d.phase == DownloadPhase::Done {
            return 100.;
        }
        if d.total_bytes > 0 { (d.done_bytes as f64 / d.total_bytes as f64 * 100.).min(100.) } else { 0. }
    }

    /// Bytes and percent so far, for running and paused downloads.
    pub fn progress(&self) -> Option<String> {
        let d = self.download.filter(|d| d.phase != DownloadPhase::Done && d.total_bytes > 0)?;
        let bytes = format!("{} of {}", format_bytes(d.done_bytes as f64), format_bytes(d.total_bytes as f64));
        Some(if d.phase == DownloadPhase::Starting { bytes } else { format!("{bytes} · {:.1}%", self.percent()) })
    }

    /// The meter shows while running, and for stopped downloads that got somewhere.
    pub fn shows_meter(&self) -> bool {
        self.is_running() || self.download.is_some_and(|d| (d.phase == DownloadPhase::Paused || d.phase == DownloadPhase::Failed) && d.done_bytes > 0)
    }

    pub fn speed(&self) -> Option<String> {
        let d = self.download.filter(|d| d.phase == DownloadPhase::Transferring)?;
        Some(format!("{}/s", format_bytes(d.bytes_per_second)))
    }

    pub fn time_left(&self) -> Option<String> {
        let d = self.download.filter(|d| d.phase == DownloadPhase::Transferring)?;
        if d.bytes_per_second < 1. {
            return Some("Estimating time left".into());
        }
        Some(format_duration((d.total_bytes - d.done_bytes.min(d.total_bytes)) as f64 / d.bytes_per_second))
    }

    pub fn error(&self) -> Option<String> {
        let d = self.download.filter(|d| d.phase == DownloadPhase::Failed)?;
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
pub mod tests {
    use super::*;

    pub fn item(id: &str, mine: bool, uploads: u32) -> ItemStatus {
        ItemStatus { id: id.into(), name: "Files".into(), owner: "Mina".into(), total_bytes: 100, file_count: 1, folder: false, mine, uploads }
    }

    pub fn download(id: &str, phase: DownloadPhase) -> DownloadStatus {
        DownloadStatus {
            item: id.into(), name: "Files".into(), owner: "Mina".into(), phase,
            total_bytes: 100, done_bytes: 40, bytes_per_second: 10., file_count: 1, error: None,
        }
    }

    #[test]
    fn offers_each_item_the_one_action_its_download_allows() {
        let items = [item("offered", false, 0), item("running", false, 0), item("paused", false, 0), item("done", false, 0), item("mine", true, 2)];
        let downloads = [download("running", DownloadPhase::Transferring), download("paused", DownloadPhase::Paused), download("done", DownloadPhase::Done)];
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
        let gone = [download("gone", DownloadPhase::Paused)];
        let view = item_views(&[], &gone, false)[0];
        assert_eq!((view.action(), view.state(), view.progress().as_deref()), (None, Some("No longer shared"), Some("40 B of 100 B · 40.0%")));
        assert_eq!(item_views(&[], &gone, true)[0].state(), Some("Paused"));
    }

    #[test]
    fn formats_sizes_and_times_like_the_web_page() {
        assert_eq!([format_bytes(512.), format_bytes(1536.), format_bytes(150. * 1024. * 1024.)], ["512 B", "1.5 KB", "150 MB"]);
        assert_eq!([format_duration(9.2), format_duration(61.), format_duration(3720.)], ["10s left", "2 min left", "1 h 2 min left"]);
    }
}
