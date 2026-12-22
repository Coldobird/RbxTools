//! LoadShare add-on: share groups over direct IPv6, which skips
//! carrier-grade NAT. Someone creates a group and sends its code; anyone in
//! it can send theirs too. Members share files or folders, and each chooses
//! what to download. Nobody hosts: the group goes on with whoever is online.
//! Downloads connect straight to the member sharing the item, over eight
//! parallel encrypted links, and resume where they stopped.
//!
//! The app touches it only through [`LoadShareService`].

mod code;
mod group;
mod network;
mod protocol;
mod settings;
mod status;
#[cfg(test)]
mod tests;
mod transfer;

use crate::Error;
use code::GroupCode;
pub use group::GroupPhase;
pub use status::{DownloadStatus, LoadShareStatus, GroupEntry, GroupStatus, ItemStatus, MemberStatus};
use group::{Group, Identity};
use protocol::{tidy_name, ItemInfo, MemberInfo, NAME_LIMIT};
use settings::{KnownMember, SavedGroup, SettingsFile};
use std::collections::HashMap;
use std::net::SocketAddrV6;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Instant;
use transfer::{download::Download, manifest::Manifest, speed::Speed, upload::Share, TransferPhase};

/// The most members a saved group remembers.
const MEMBER_LIMIT: usize = 32;

pub struct LoadShareService {
    state: Mutex<State>,
}

struct State {
    settings: SettingsFile,
    group: Option<Arc<Group>>,
    downloads: Vec<Arc<Download>>,
    speeds: HashMap<String, Speed>,
}

impl LoadShareService {
    /// Keeps its settings in `config_folder`, or nowhere without one.
    pub fn new(config_folder: Option<PathBuf>) -> Self {
        Self {
            state: Mutex::new(State {
                settings: SettingsFile::open(config_folder),
                group: None,
                downloads: Vec::new(),
                speeds: HashMap::new(),
            }),
        }
    }

    /// Saves the name the others see; every group opened from now on uses it.
    pub fn set_name(&self, name: &str) -> Result<LoadShareStatus, Error> {
        let name = clean_name(name, "Choose the name the others see.")?;
        let mut state = self.state.lock().unwrap();
        state.settings.current.name = Some(name);
        state.settings.save()?;
        Ok(state.describe())
    }

    /// Creates a group and opens it.
    pub fn create_group(&self, name: &str) -> Result<LoadShareStatus, Error> {
        let name = clean_name(name, "Give the group a name.")?;
        network::firewall::allow_inbound();
        let mut state = self.state.lock().unwrap();
        let secret = network::link::random_bytes::<16>();
        let group = state.open(code::group_id(&secret), secret, name, Vec::new())?;
        drop(state);
        self.remember_when_welcomed(&group)
    }

    /// Joins the group of `code`, returning once the member who sent it
    /// answered. A code for a saved group opens it at once.
    pub fn join(&self, code: &str) -> Result<LoadShareStatus, Error> {
        let code = GroupCode::decode(code).ok_or("That isn't a whole LoadShare group code. Copy the whole code and try again.")?;
        network::firewall::allow_inbound();
        let mut state = self.state.lock().unwrap();
        let id = code.group_id();
        let group = match state.settings.group(&id).cloned() {
            Some(saved) => state.open(id, code.secret, saved.name, [vec![code.address], saved.addresses].concat())?,
            None => state.open(id, code.secret, String::new(), vec![code.address])?,
        };
        drop(state);
        self.remember_when_welcomed(&group)
    }

    /// Opens a saved group, leaving the current one.
    pub fn connect(&self, id: &str) -> Result<LoadShareStatus, Error> {
        network::firewall::allow_inbound();
        let mut state = self.state.lock().unwrap();
        let saved = state.settings.group(id).cloned().ok_or("That group isn't saved anymore.")?;
        let code = GroupCode::decode(&saved.code).ok_or("The saved code is damaged. Paste a fresh one.")?;
        let group = state.open(saved.id, code.secret, saved.name, [saved.addresses, vec![code.address]].concat())?;
        drop(state);
        self.remember_when_welcomed(&group)
    }

    /// Waits, without holding the state, until a join was answered; then
    /// saves the group under its name.
    fn remember_when_welcomed(&self, group: &Group) -> Result<LoadShareStatus, Error> {
        group.wait_until_welcomed();
        let mut state = self.state.lock().unwrap();
        if group.phase() == GroupPhase::Connected {
            state.remember(group)?;
        }
        Ok(state.describe())
    }

    /// Leaves the current group, pausing its downloads. It stays saved.
    pub fn disconnect(&self) -> LoadShareStatus {
        let mut state = self.state.lock().unwrap();
        state.leave();
        state.describe()
    }

    pub fn forget_group(&self, id: &str) -> Result<LoadShareStatus, Error> {
        let mut state = self.state.lock().unwrap();
        if state.group.as_ref().is_some_and(|g| g.id == id) {
            state.leave();
        }
        state.downloads.retain(|d| d.group != id);
        state.settings.current.groups.retain(|g| g.id != id);
        state.settings.save()?;
        Ok(state.describe())
    }

    /// Shares each of `paths` with the group as its own item.
    pub fn share(&self, paths: Vec<String>) -> Result<LoadShareStatus, Error> {
        let group = self.state.lock().unwrap().connected_group()?;
        // Scanning a big folder takes a while; status reads go on meanwhile.
        for path in paths {
            share_path(&group, PathBuf::from(path))?;
        }
        Ok(self.state.lock().unwrap().describe())
    }

    pub fn unshare(&self, id: &str) -> LoadShareStatus {
        let mut state = self.state.lock().unwrap();
        if let Ok(group) = state.connected_group() {
            group.unshare(id);
        }
        state.describe()
    }

    /// Downloads, or resumes, another member's item into the save folder.
    pub fn download(&self, item: &str) -> Result<LoadShareStatus, Error> {
        let mut state = self.state.lock().unwrap();
        let group = state.connected_group()?;
        let items = group.items();
        let info = items.iter().find(|i| i.id == item).cloned().ok_or("That item isn't shared anymore.")?;
        let address = group.address_of(info.owner).ok_or("The member sharing that left the group.")?;
        let owner = member_name(&group.members(), info.owner);
        let existing = state.download(item).cloned();
        let download = match existing {
            Some(download) if download.is_active() => return Ok(state.describe()),
            Some(download) => download,
            None => {
                // A re-shared item replaces its unfinished download that's no longer listed,
                // which resumes through the saved progress instead of staying a dead row.
                state.downloads.retain(|d| {
                    d.group != group.id
                        || d.name != info.name
                        || items.iter().any(|i| i.id == d.item)
                        || d.is_active()
                        || d.transfer().phase() == TransferPhase::Done
                });
                let download = Download::new(info.id.clone(), group.id.clone(), info.name.clone(), owner, state.save_folder());
                state.downloads.push(download.clone());
                download
            }
        };
        download.start(address, group.secret);
        Ok(state.describe())
    }

    pub fn pause(&self, item: &str) -> LoadShareStatus {
        let mut state = self.state.lock().unwrap();
        if let Some(download) = state.download(item) {
            download.pause();
        }
        state.describe()
    }

    /// Where downloads go from now on. Unfinished ones keep their folder.
    pub fn set_save_folder(&self, folder: String) -> Result<LoadShareStatus, Error> {
        let folder = PathBuf::from(folder);
        if !folder.is_dir() {
            return Err("Choose a folder to save the files in.".into());
        }
        let mut state = self.state.lock().unwrap();
        state.settings.current.save_folder = Some(folder);
        state.settings.save()?;
        Ok(state.describe())
    }

    pub fn open_save_folder(&self) -> Result<(), Error> {
        let folder = self.state.lock().unwrap().save_folder();
        std::fs::create_dir_all(&folder)?;
        std::process::Command::new("explorer.exe").arg(&folder).spawn()?;
        Ok(())
    }

    /// Opens the folder a download saves in, which the save folder may no longer be.
    pub fn show_download(&self, item: &str) -> Result<(), Error> {
        let state = self.state.lock().unwrap();
        let download = state.download(item).ok_or("That download isn't listed anymore.")?;
        std::process::Command::new("explorer.exe").arg(download.folder()).spawn()?;
        Ok(())
    }

    pub fn status(&self) -> LoadShareStatus {
        self.state.lock().unwrap().describe()
    }
}

impl State {
    fn my_name(&self) -> String {
        self.settings.current.name.clone().unwrap_or_else(computer_name)
    }

    /// Who this computer is in groups. Its key is made once and kept.
    fn identity(&mut self) -> Result<Identity, Error> {
        let key = match &self.settings.current.key {
            Some(key) => key.clone(),
            None => {
                let key = code::hex(&network::link::random_bytes::<16>());
                self.settings.current.key = Some(key.clone());
                self.settings.save()?;
                key
            }
        };
        Ok(Identity { key, name: self.my_name() })
    }

    fn save_folder(&self) -> PathBuf {
        self.settings.current.save_folder.clone().unwrap_or_else(default_save_folder)
    }

    fn connected_group(&self) -> Result<Arc<Group>, Error> {
        self.group.clone().filter(|g| g.phase() == GroupPhase::Connected).ok_or_else(|| "Connect to a group first.".into())
    }

    /// Opens group `id`, leaving the current one, and reaches for members
    /// at `addresses`. A group with no name yet is being joined.
    fn open(&mut self, id: String, secret: [u8; 16], name: String, addresses: Vec<SocketAddrV6>) -> Result<Arc<Group>, Error> {
        let identity = self.identity()?;
        let ip = network::public_ipv6().ok_or(network::NO_IPV6_HERE)?;
        self.leave_for(Some(&id));
        let listener = network::listen()?;
        let address = SocketAddrV6::new(ip, listener.local_addr()?.port(), 0, 0);
        let directory = Arc::new(network::directory::Ntfy::new(&secret));
        let group = Group::open(id, secret, name, identity, listener, address, addresses, directory)?;
        self.group = Some(group.clone());
        Ok(group)
    }

    /// Leaves the current group: its downloads pause and its shares end.
    fn leave(&mut self) {
        self.leave_for(None);
    }

    /// Leaves the current group to open group `next`. Reopening the same
    /// group lets its downloads run on: they go straight to the sharer.
    fn leave_for(&mut self, next: Option<&str>) {
        if let Some(group) = self.group.take() {
            if next != Some(group.id.as_str()) {
                for download in self.downloads.iter().filter(|d| d.group == group.id && d.is_active()) {
                    download.pause();
                }
            }
            group.leave();
        }
        self.speeds.clear();
    }

    /// The current group's download of `item`.
    fn download(&self, item: &str) -> Option<&Arc<Download>> {
        let group = self.group.as_ref()?;
        self.downloads.iter().find(|d| d.group == group.id && d.item == item)
    }

    /// The status the interface shows. Samples speeds, so it needs `&mut`.
    fn describe(&mut self) -> LoadShareStatus {
        if let Some(group) = self.group.clone().filter(|g| self.settings.group(&g.id).is_some()) {
            // A failed save is tried again on the next status.
            let _ = self.remember(&group);
        }
        let current = self.group.as_ref().map(|g| g.id.clone());
        let groups = self.settings.current.groups.iter().map(|g| GroupEntry { id: g.id.clone(), name: g.name.clone() }).collect();
        let group = self.group.clone().map(|g| self.describe_group(&g));
        let downloads: Vec<_> = self.downloads.iter().filter(|d| Some(&d.group) == current.as_ref()).cloned().collect();
        let downloads = downloads.iter().rev().map(|d| self.describe_download(d)).collect();
        LoadShareStatus {
            name: self.my_name(),
            save_folder: self.save_folder().display().to_string(),
            groups,
            group,
            downloads,
        }
    }

    /// Saves `group` with where its members were reached and who they are,
    /// so it finds them next time even if the code's member is away.
    fn remember(&mut self, group: &Group) -> Result<(), Error> {
        let saved = self.settings.group(&group.id);
        let mut members: Vec<KnownMember> = group.members().into_iter().skip(1).map(|m| KnownMember { key: m.key, name: m.name }).collect();
        for known in saved.map_or(&[][..], |s| &s.members[..]) {
            if members.len() < MEMBER_LIMIT && members.iter().all(|m| m.key != known.key) {
                members.push(known.clone());
            }
        }
        let entry = SavedGroup {
            id: group.id.clone(),
            name: saved.map_or_else(|| group.name(), |s| s.name.clone()),
            code: group.code(),
            addresses: group.addresses(),
            members,
        };
        if saved != Some(&entry) {
            self.settings.remember(entry);
            self.settings.save()?;
        }
        Ok(())
    }

    fn describe_group(&self, group: &Group) -> GroupStatus {
        let me = group.me();
        let phase = group.phase();
        let connected = phase == GroupPhase::Connected;
        let members = if connected { group.members() } else { Vec::new() };
        let items = if connected { group.items() } else { Vec::new() };
        GroupStatus {
            id: group.id.clone(),
            name: match self.settings.group(&group.id) {
                Some(saved) => saved.name.clone(),
                // A group joined for the first time is named by the welcome.
                None if group.name().is_empty() => "New group".into(),
                None => group.name(),
            },
            code: group.code(),
            phase,
            uploads: group.shares.uploads(),
            error: group.error(),
            items: items
                .iter()
                .map(|item| ItemStatus {
                    id: item.id.clone(),
                    name: item.name.clone(),
                    owner: member_name(&members, item.owner),
                    total_bytes: item.total_bytes,
                    file_count: item.file_count,
                    folder: item.folder,
                    mine: item.owner == me,
                    uploads: if item.owner == me { group.shares.get(&item.id).map_or(0, |s| s.uploads()) } else { 0 },
                })
                .collect(),
            members: members.iter().map(|m| MemberStatus { id: m.id, name: m.name.clone(), you: m.id == me }).collect(),
            offline: match (connected, self.settings.group(&group.id)) {
                (true, Some(saved)) => {
                    let mut names: Vec<_> =
                        saved.members.iter().filter(|known| members.iter().all(|m| m.key != known.key)).map(|known| known.name.clone()).collect();
                    names.sort_by_key(|name| name.to_lowercase());
                    names
                }
                _ => Vec::new(),
            },
        }
    }

    fn describe_download(&mut self, download: &Download) -> DownloadStatus {
        let transfer = download.transfer();
        let phase = transfer.phase();
        let done = transfer.done();
        let phase_name = if transfer.is_active() && transfer.is_paused() { "pausing".into() } else { kebab(phase) };
        DownloadStatus {
            item: download.item.clone(),
            name: download.name.clone(),
            owner: download.owner.clone(),
            phase: phase_name,
            total_bytes: transfer.total(),
            done_bytes: done,
            bytes_per_second: self.speed(&download.item, done, phase),
            file_count: transfer.files(),
            error: transfer.error(),
        }
    }

    /// Bytes per second while transferring, averaged over about half a minute.
    fn speed(&mut self, key: &str, done: u64, phase: TransferPhase) -> f64 {
        if phase != TransferPhase::Transferring {
            self.speeds.remove(key);
            return 0.0;
        }
        let now = Instant::now();
        self.speeds.entry(key.to_string()).or_insert_with(|| Speed::new(now, done)).sample(now, done)
    }
}

fn member_name(members: &[MemberInfo], id: u32) -> String {
    members.iter().find(|m| m.id == id).map_or_else(|| "Someone".into(), |m| m.name.clone())
}

fn clean_name(name: &str, missing: &str) -> Result<String, Error> {
    let name = tidy_name(name);
    if name.is_empty() {
        return Err(missing.into());
    }
    if name.chars().count() > NAME_LIMIT {
        return Err(format!("Keep names to {NAME_LIMIT} characters or fewer.").into());
    }
    Ok(name)
}

fn kebab(value: impl serde::Serialize) -> String {
    serde_json::to_value(value).ok().and_then(|v| v.as_str().map(String::from)).unwrap_or_default()
}

/// Lists `path` for the group as one item.
fn share_path(group: &Group, path: PathBuf) -> Result<ItemInfo, Error> {
    let (manifest, sources, name) = Manifest::scan(&path)?;
    let info = ItemInfo {
        id: code::hex(&network::link::random_bytes::<8>()),
        owner: group.me(),
        name,
        total_bytes: manifest.total_bytes(),
        file_count: manifest.files.len() as u64,
        folder: path.is_dir(),
    };
    group.shares.add(Share::new(info.clone(), manifest, sources));
    group.share(info.clone());
    Ok(info)
}

/// This computer's name, the name you have until you choose one.
fn computer_name() -> String {
    let name = std::env::var("COMPUTERNAME").map(|n| protocol::clip_name(&n)).unwrap_or_default();
    if name.is_empty() {
        "Someone".into()
    } else {
        name
    }
}

/// `Downloads\LoadShare` in the user's folder.
fn default_save_folder() -> PathBuf {
    let home = std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME")).map(PathBuf::from).unwrap_or_default();
    home.join("Downloads").join("LoadShare")
}
