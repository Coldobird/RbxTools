//! LoadShare add-on: share groups over direct IPv6, which skips
//! carrier-grade NAT. Someone creates a group and sends its code; anyone in
//! it can send theirs too. Members share files or folders, and each chooses
//! what to download. Nobody hosts: the group goes on with whoever is online.
//! Downloads connect straight to the member sharing the item, over eight
//! parallel encrypted links, and resume where they stopped.
//!
//! The app touches it only through [`FastSendService`] and its commands.

mod code;
pub mod commands;
mod directory;
mod download;
mod firewall;
mod gate;
mod group;
mod link;
mod manifest;
mod net;
mod placement;
mod progress;
mod protocol;
mod receiver;
mod settings;
mod speed;
mod transfer;
mod upload;

use crate::Error;
use code::GroupCode;
use download::Download;
use group::{Group, GroupPhase, Identity};
use manifest::Manifest;
use protocol::{tidy_name, ItemInfo, MemberInfo, NAME_LIMIT};
use serde::Serialize;
use settings::{KnownMember, SavedGroup, SettingsFile};
use speed::Speed;
use std::collections::HashMap;
use std::net::SocketAddrV6;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Instant;
use transfer::TransferPhase;
use upload::Share;

/// The most members a saved group remembers.
const MEMBER_LIMIT: usize = 32;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FastSendStatus {
    /// Your name in every group: the one you chose, else this computer's.
    name: String,
    save_folder: String,
    groups: Vec<GroupEntry>,
    /// The group this computer is in, or the one that just ended on its own.
    group: Option<GroupStatus>,
    /// Downloads in the current group, newest first.
    downloads: Vec<DownloadStatus>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GroupEntry {
    id: String,
    name: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GroupStatus {
    id: String,
    name: String,
    code: String,
    /// `connecting`, `connected` or `failed`.
    phase: GroupPhase,
    error: Option<String>,
    /// Downloads from this computer running now.
    uploads: u32,
    members: Vec<MemberStatus>,
    /// Names of members seen here before who aren't online now.
    offline: Vec<String>,
    items: Vec<ItemStatus>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MemberStatus {
    id: u32,
    name: String,
    you: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ItemStatus {
    id: String,
    name: String,
    owner: String,
    total_bytes: u64,
    file_count: u64,
    folder: bool,
    mine: bool,
    /// Members downloading it from this computer, for your own items.
    uploads: u32,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DownloadStatus {
    item: String,
    name: String,
    owner: String,
    /// `starting`, `transferring`, `pausing`, `paused`, `done` or `failed`.
    phase: String,
    total_bytes: u64,
    done_bytes: u64,
    bytes_per_second: f64,
    file_count: u64,
    error: Option<String>,
}

pub struct FastSendService {
    state: Mutex<State>,
}

struct State {
    settings: SettingsFile,
    group: Option<Arc<Group>>,
    downloads: Vec<Arc<Download>>,
    speeds: HashMap<String, Speed>,
}

impl FastSendService {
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
    pub fn set_name(&self, name: &str) -> Result<FastSendStatus, Error> {
        let name = clean_name(name, "Choose the name the others see.")?;
        let mut state = self.state.lock().unwrap();
        state.settings.current.name = Some(name);
        state.settings.save()?;
        Ok(state.describe())
    }

    /// Creates a group and opens it.
    pub fn create_group(&self, name: &str) -> Result<FastSendStatus, Error> {
        let name = clean_name(name, "Give the group a name.")?;
        firewall::allow_inbound();
        let mut state = self.state.lock().unwrap();
        let secret = link::random_bytes::<16>();
        let group = state.open(code::group_id(&secret), secret, name, Vec::new())?;
        drop(state);
        self.remember_when_welcomed(&group)
    }

    /// Joins the group of `code`, returning once the member who sent it
    /// answered. A code for a saved group opens it at once.
    pub fn join(&self, code: &str) -> Result<FastSendStatus, Error> {
        let code = GroupCode::decode(code).ok_or("That isn't a whole LoadShare group code. Copy the whole code and try again.")?;
        firewall::allow_inbound();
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
    pub fn connect(&self, id: &str) -> Result<FastSendStatus, Error> {
        firewall::allow_inbound();
        let mut state = self.state.lock().unwrap();
        let saved = state.settings.group(id).cloned().ok_or("That group isn't saved anymore.")?;
        let code = GroupCode::decode(&saved.code).ok_or("The saved code is damaged. Paste a fresh one.")?;
        let group = state.open(saved.id, code.secret, saved.name, [saved.addresses, vec![code.address]].concat())?;
        drop(state);
        self.remember_when_welcomed(&group)
    }

    /// Waits, without holding the state, until a join was answered; then
    /// saves the group under its name.
    fn remember_when_welcomed(&self, group: &Group) -> Result<FastSendStatus, Error> {
        group.wait_until_welcomed();
        let mut state = self.state.lock().unwrap();
        if group.phase() == GroupPhase::Connected {
            state.remember(group)?;
        }
        Ok(state.describe())
    }

    /// Leaves the current group, pausing its downloads. It stays saved.
    pub fn disconnect(&self) -> FastSendStatus {
        let mut state = self.state.lock().unwrap();
        state.leave();
        state.describe()
    }

    pub fn forget_group(&self, id: &str) -> Result<FastSendStatus, Error> {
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
    pub fn share(&self, paths: Vec<String>) -> Result<FastSendStatus, Error> {
        let group = self.state.lock().unwrap().connected_group()?;
        // Scanning a big folder takes a while; status reads go on meanwhile.
        for path in paths {
            share_path(&group, PathBuf::from(path))?;
        }
        Ok(self.state.lock().unwrap().describe())
    }

    pub fn unshare(&self, id: &str) -> FastSendStatus {
        let mut state = self.state.lock().unwrap();
        if let Ok(group) = state.connected_group() {
            group.unshare(id);
        }
        state.describe()
    }

    /// Downloads, or resumes, another member's item into the save folder.
    pub fn download(&self, item: &str) -> Result<FastSendStatus, Error> {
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
                        || d.item.name != info.name
                        || items.iter().any(|i| i.id == d.item.id)
                        || d.is_active()
                        || d.transfer().phase() == TransferPhase::Done
                });
                let download = Download::new(info, group.id.clone(), owner, state.save_folder());
                state.downloads.push(download.clone());
                download
            }
        };
        download.start(address, group.secret);
        Ok(state.describe())
    }

    pub fn pause(&self, item: &str) -> FastSendStatus {
        let mut state = self.state.lock().unwrap();
        if let Some(download) = state.download(item) {
            download.pause();
        }
        state.describe()
    }

    /// Where downloads go from now on. Unfinished ones keep their folder.
    pub fn set_save_folder(&self, folder: String) -> Result<FastSendStatus, Error> {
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
        open_folder(&folder)
    }

    /// Opens the folder a download saves in, which the save folder may no longer be.
    pub fn show_download(&self, item: &str) -> Result<(), Error> {
        let state = self.state.lock().unwrap();
        let download = state.download(item).ok_or("That download isn't listed anymore.")?;
        open_folder(download.folder())
    }

    pub fn status(&self) -> FastSendStatus {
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
                let key = code::hex(&link::random_bytes::<16>());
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
        let ip = net::public_ipv6().ok_or(net::NO_IPV6_HERE)?;
        self.leave_for(Some(&id));
        let listener = net::listen()?;
        let address = SocketAddrV6::new(ip, listener.local_addr()?.port(), 0, 0);
        let directory = Arc::new(directory::Ntfy::new(&secret));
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
        self.downloads.iter().find(|d| d.group == group.id && d.item.id == item)
    }

    /// The status the interface shows. Samples speeds, so it needs `&mut`.
    fn describe(&mut self) -> FastSendStatus {
        if let Some(group) = self.group.clone().filter(|g| self.settings.group(&g.id).is_some()) {
            // A failed save is tried again on the next status.
            let _ = self.remember(&group);
        }
        let current = self.group.as_ref().map(|g| g.id.clone());
        let groups = self.settings.current.groups.iter().map(|g| GroupEntry { id: g.id.clone(), name: g.name.clone() }).collect();
        let group = self.group.clone().map(|g| self.describe_group(&g));
        let downloads: Vec<_> = self.downloads.iter().filter(|d| Some(&d.group) == current.as_ref()).cloned().collect();
        let downloads = downloads.iter().rev().map(|d| self.describe_download(d)).collect();
        FastSendStatus {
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
        let online = group.members().into_iter().skip(1).map(|m| KnownMember { key: m.key, name: m.name });
        let mut members: Vec<KnownMember> = Vec::new();
        for known in online.chain(saved.map_or(&[][..], |s| &s.members[..]).iter().cloned()) {
            if members.len() < MEMBER_LIMIT && members.iter().all(|m| m.key != known.key) {
                members.push(known);
            }
        }
        let entry = SavedGroup {
            id: group.id.clone(),
            name: saved.map(|s| s.name.clone()).filter(|name| !group::is_unnamed(name)).unwrap_or_else(|| group.name()),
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
            item: download.item.id.clone(),
            name: download.item.name.clone(),
            owner: download.owner.clone(),
            phase: phase_name,
            total_bytes: transfer.total(),
            done_bytes: done,
            bytes_per_second: self.speed(&download.item.id, done, phase),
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

/// Shows `folder` in Windows' own Explorer, by its full path so that nothing
/// beside this app can take its place.
fn open_folder(folder: &std::path::Path) -> Result<(), Error> {
    std::process::Command::new(crate::win32::windows_folder().join("explorer.exe")).arg(folder).spawn()?;
    Ok(())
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

fn kebab(value: impl Serialize) -> String {
    serde_json::to_value(value).ok().and_then(|v| v.as_str().map(String::from)).unwrap_or_default()
}

/// Lists `path` for the group as one item.
fn share_path(group: &Group, path: PathBuf) -> Result<ItemInfo, Error> {
    let (manifest, sources, name) = Manifest::scan(&path)?;
    let info = ItemInfo {
        id: code::hex(&link::random_bytes::<8>()),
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::net::{Ipv6Addr, TcpListener};
    use std::path::Path;
    use std::thread;
    use std::time::Duration;

    fn wait_until(what: &str, done: impl Fn() -> bool) {
        let deadline = Instant::now() + Duration::from_secs(30);
        while !done() {
            assert!(Instant::now() < deadline, "timed out waiting for {what}");
            thread::sleep(Duration::from_millis(20));
        }
    }

    fn loopback() -> (TcpListener, SocketAddrV6) {
        let listener = TcpListener::bind("[::1]:0").unwrap();
        let address = SocketAddrV6::new(Ipv6Addr::LOCALHOST, listener.local_addr().unwrap().port(), 0, 0);
        (listener, address)
    }

    /// A directory kept in memory, standing in for the relay.
    #[derive(Default)]
    struct Board(Mutex<Vec<directory::Listing>>);

    impl directory::Directory for Board {
        fn my_ip(&self) -> Option<Ipv6Addr> {
            Some(Ipv6Addr::LOCALHOST)
        }
        fn announce(&self, listing: &directory::Listing) {
            self.0.lock().unwrap().push(listing.clone());
        }
        fn look_up(&self) -> Vec<directory::Listing> {
            self.0.lock().unwrap().clone()
        }
    }

    /// Opens the group on loopback as `my_name`, reaching for `known`.
    fn open(name: &str, my_name: &str, known: Vec<SocketAddrV6>) -> Arc<Group> {
        open_with(name, my_name, known, Arc::new(Board::default()))
    }

    fn open_with(name: &str, my_name: &str, known: Vec<SocketAddrV6>, directory: Arc<dyn directory::Directory>) -> Arc<Group> {
        let (listener, address) = loopback();
        let identity = Identity { key: code::hex(&link::random_bytes::<8>()), name: my_name.into() };
        Group::open("g".into(), [9; 16], name.into(), identity, listener, address, known, directory).unwrap()
    }

    /// Where the code of `member` leads.
    fn code_of(member: &Group) -> SocketAddrV6 {
        GroupCode::decode(&member.code()).unwrap().address
    }

    /// Mina's group: Bea joins with Mina's code, then Kit with Bea's.
    fn group_of_three() -> (Arc<Group>, Arc<Group>, Arc<Group>) {
        let mina = open("Night Shift", "Mina", Vec::new());
        let bea = open("", "Bea", vec![code_of(&mina)]);
        wait_until("Bea to join", || bea.phase() == GroupPhase::Connected);
        // Kit picks Mina's name, so the group tells them apart.
        let kit = open("", "Mina", vec![code_of(&bea)]);
        wait_until("everyone to meet", || [&mina, &bea, &kit].iter().all(|g| g.members().len() == 3));
        (mina, bea, kit)
    }

    /// Where `to` downloads `item` from.
    fn sharer(to: &Group, item: &ItemInfo) -> SocketAddrV6 {
        let owner = to.items().into_iter().find(|i| i.id == item.id).unwrap().owner;
        to.address_of(owner).unwrap()
    }

    fn share(group: &Group, path: &Path) -> ItemInfo {
        share_path(group, path.to_path_buf()).unwrap()
    }

    fn download(to: &Group, item: &ItemInfo, folder: &Path) -> Arc<Download> {
        let listed = to.items().into_iter().find(|i| i.id == item.id).unwrap();
        let owner = member_name(&to.members(), listed.owner);
        let download = Download::new(listed, to.id.clone(), owner, folder.to_path_buf());
        download.start(sharer(to, item), to.secret);
        download
    }

    #[test]
    fn members_see_each_other_and_download_straight_from_the_sharer() {
        let (mina, bea, kit) = group_of_three();
        assert_eq!(kit.name(), "Night Shift");
        // Names stay unique inside a group.
        assert!(mina.members().iter().any(|m| m.name == "Mina (2)"));

        let files = tempfile::tempdir().unwrap();
        let game = files.path().join("game");
        fs::create_dir_all(game.join("saves")).unwrap();
        let big: Vec<u8> = (0..(manifest::CHUNK_SIZE as usize * 3 + 12345)).map(|i| (i * 31 % 251) as u8).collect();
        fs::write(game.join("big.bin"), &big).unwrap();
        fs::write(game.join("saves/empty.dat"), b"").unwrap();
        let photo = files.path().join("photo.png");
        fs::write(&photo, b"picture").unwrap();

        // Each download comes straight from whoever shares the item.
        let shared = share(&bea, &game);
        let from_mina = share(&mina, &photo);
        wait_until("both items to be listed", || kit.items().len() == 2);
        let saves = tempfile::tempdir().unwrap();
        let first = download(&kit, &shared, saves.path());
        let second = download(&kit, &from_mina, saves.path());
        wait_until("both downloads", || !first.is_active() && !second.is_active());
        assert_eq!(first.transfer().phase(), TransferPhase::Done, "{:?}", first.transfer().error());
        assert_eq!(second.transfer().phase(), TransferPhase::Done, "{:?}", second.transfer().error());
        assert_eq!(fs::read(saves.path().join("game/big.bin")).unwrap(), big);
        assert_eq!(fs::read(saves.path().join("game/saves/empty.dat")).unwrap(), b"");
        assert_eq!(fs::read(saves.path().join("photo.png")).unwrap(), b"picture");

        // Stopping a share removes it for everyone.
        bea.unshare(&shared.id);
        wait_until("the item to disappear", || kit.items().len() == 1);

        // Another item with a saved item's name never writes over it.
        fs::write(&photo, b"other picture").unwrap();
        let same_name = share(&bea, &photo);
        wait_until("the new item", || kit.items().len() == 2);
        let clash = download(&kit, &same_name, saves.path());
        wait_until("the clash", || !clash.is_active());
        assert_eq!(clash.transfer().phase(), TransferPhase::Failed);
        assert_eq!(fs::read(saves.path().join("photo.png")).unwrap(), b"picture");

        // Mina's photo changed after sharing, so it isn't served and stops being shared.
        let elsewhere = tempfile::tempdir().unwrap();
        let stale = download(&kit, &from_mina, elsewhere.path());
        wait_until("the stale download", || !stale.is_active());
        assert!(stale.transfer().error().is_some_and(|e| e.contains("changed")), "{:?}", stale.transfer().error());
        wait_until("the changed item to disappear", || kit.items().iter().all(|i| i.id != from_mina.id));

        // A member leaving takes their items along.
        bea.leave();
        wait_until("Bea to leave", || kit.members().len() == 2 && kit.items().is_empty());
    }

    #[test]
    fn a_paused_download_resumes_without_starting_over() {
        let (mina, _bea, kit) = group_of_three();
        let files = tempfile::tempdir().unwrap();
        let big = files.path().join("big.bin");
        let data: Vec<u8> = (0..(manifest::CHUNK_SIZE as usize * 40)).map(|i| (i % 253) as u8).collect();
        fs::write(&big, &data).unwrap();
        let item = share(&mina, &big);
        wait_until("the item", || kit.items().len() == 1);

        let saves = tempfile::tempdir().unwrap();
        let paused = download(&kit, &item, saves.path());
        wait_until("some progress", || paused.transfer().done() > 0);
        paused.pause();
        wait_until("the pause", || !paused.is_active());
        assert_eq!(paused.transfer().phase(), TransferPhase::Paused);
        let kept = paused.transfer().done();

        paused.start(sharer(&kit, &item), kit.secret);
        wait_until("the resume to check saved parts", || paused.transfer().phase() != TransferPhase::Starting);
        assert!(paused.transfer().done() >= kept, "the resume started over");
        wait_until("the resumed download", || !paused.is_active());
        assert_eq!(paused.transfer().phase(), TransferPhase::Done, "{:?}", paused.transfer().error());
        assert_eq!(fs::read(saves.path().join("big.bin")).unwrap(), data);

        // Deleting a paused download's files starts it over, never leaving gaps.
        let fresh = tempfile::tempdir().unwrap();
        let again = download(&kit, &item, fresh.path());
        wait_until("more progress", || again.transfer().done() > 0);
        again.pause();
        wait_until("the second pause", || !again.is_active());
        fs::remove_file(fresh.path().join("big.bin")).unwrap();
        again.start(sharer(&kit, &item), kit.secret);
        wait_until("the fresh download", || !again.is_active());
        assert_eq!(again.transfer().phase(), TransferPhase::Done, "{:?}", again.transfer().error());
        assert_eq!(fs::read(fresh.path().join("big.bin")).unwrap(), data);
    }

    #[test]
    fn a_stale_code_still_joins_through_the_directory() {
        let board = Arc::new(Board::default());
        let mina = open_with("Night Shift", "Mina", Vec::new(), board.clone());
        // Nothing listens where the code leads anymore: Mina's address changed.
        let stale = SocketAddrV6::new(Ipv6Addr::LOCALHOST, 1, 0, 0);
        let bea = open_with("", "Bea", vec![stale], board);
        wait_until("Bea to join", || bea.phase() != GroupPhase::Connecting);
        assert_eq!(bea.phase(), GroupPhase::Connected, "{:?}", bea.error());
        assert_eq!(bea.name(), "Night Shift");
        wait_until("both to meet", || mina.members().len() == 2);
    }

    /// A directory that takes a second to answer, and knows nobody.
    struct SlowDirectory;

    impl directory::Directory for SlowDirectory {
        fn my_ip(&self) -> Option<Ipv6Addr> {
            Some(Ipv6Addr::LOCALHOST)
        }
        fn announce(&self, _: &directory::Listing) {}
        fn look_up(&self) -> Vec<directory::Listing> {
            thread::sleep(Duration::from_secs(1));
            Vec::new()
        }
    }

    #[test]
    fn joining_through_an_incoming_link_still_learns_the_groups_name() {
        // Bea can't reach Mina, whose router blocks her, but Mina reaches Bea.
        let stale = SocketAddrV6::new(Ipv6Addr::LOCALHOST, 1, 0, 0);
        let bea = open_with("", "Bea", vec![stale], Arc::new(SlowDirectory));
        let mina = open("Night Shift", "Mina", vec![code_of(&bea)]);
        wait_until("Bea to join", || bea.phase() != GroupPhase::Connecting);
        assert_eq!(bea.phase(), GroupPhase::Connected, "{:?}", bea.error());
        assert_eq!(bea.name(), "Night Shift");
        mina.leave();
    }

    #[test]
    fn two_people_joining_at_once_learn_the_name_once_someone_knows_it() {
        // Mina's code is stale and she's away, so Bea and Kit only find each other.
        let board = Arc::new(Board::default());
        let stale = SocketAddrV6::new(Ipv6Addr::LOCALHOST, 1, 0, 0);
        let bea = open_with("", "Bea", vec![stale], Arc::new(SlowDirectory));
        let kit = open_with("", "Kit", vec![code_of(&bea)], board);
        wait_until("both to connect", || [&bea, &kit].iter().all(|g| g.phase() == GroupPhase::Connected));
        assert_eq!(kit.members().len(), 2);

        let mina = open("Night Shift", "Mina", vec![code_of(&kit)]);
        wait_until("everyone to learn the name", || [&bea, &kit].iter().all(|g| g.name() == "Night Shift"));
        assert_eq!(mina.name(), "Night Shift");
    }

    /// Someone with the code who talks to `to` without playing by the rules.
    struct Impostor {
        link: link::SecureLink,
    }

    impl Impostor {
        /// Links to `to` under the id and key of `victim`.
        fn posing_as(victim: &MemberInfo, to: &Group) -> Self {
            let hello = protocol::Hello::Member { id: victim.id, key: victim.key.clone(), name: victim.name.clone(), port: 9, group: String::new() };
            let mut link = net::open(code_of(to), &to.secret, &hello, net::Target::Member).unwrap();
            link.recv_json::<protocol::Mesh>().unwrap();
            Self { link }
        }

        fn list(&mut self, items: Vec<ItemInfo>) {
            self.link.send_json(&protocol::Mesh::State { sequence: u64::MAX, items, members: Vec::new(), group: String::new() }).unwrap();
        }
    }

    #[test]
    fn nobody_can_speak_for_another_member() {
        let (mina, bea, kit) = group_of_three();
        let files = tempfile::tempdir().unwrap();
        let photo = files.path().join("photo.png");
        fs::write(&photo, b"picture").unwrap();
        let real = share(&bea, &photo);
        wait_until("Bea's photo", || kit.items().len() == 1);

        let victim = bea.members().remove(0);
        let mut impostor = Impostor::posing_as(&victim, &kit);
        let fake = ItemInfo { id: "fake".into(), name: "fake.png".into(), ..real.clone() };
        impostor.list(vec![ItemInfo { name: "copy.png".into(), ..real.clone() }, fake]);
        wait_until("the impostor's item", || kit.items().len() == 2);
        assert_eq!(kit.members().len(), 4, "they're a member of their own");
        let (listed, fake) = (kit.items().remove(0), kit.items().remove(1));
        assert_eq!((listed.name.as_str(), listed.owner), ("photo.png", bea.me()));
        assert_ne!(fake.owner, bea.me());
        assert_eq!(kit.address_of(bea.me()), Some(code_of(&bea)));

        // Bea is still heard, and still gone once she leaves.
        bea.unshare(&real.id);
        wait_until("Bea's photo to go", || kit.items().iter().all(|i| i.owner != bea.me()));
        bea.leave();
        wait_until("Bea to leave", || kit.address_of(bea.me()).is_none());
        drop(mina);
    }

    #[test]
    fn links_of_made_up_downloads_are_refused() {
        let mina = open("Night Shift", "Mina", Vec::new());
        let files = tempfile::tempdir().unwrap();
        let photo = files.path().join("photo.png");
        fs::write(&photo, b"picture").unwrap();
        let item = share(&mina, &photo);
        let hello = protocol::Hello::Download { item: item.id, session: 7, index: 1, links: 8 };
        let mut stray = net::open(code_of(&mina), &mina.secret, &hello, net::Target::Sharer).unwrap();
        stray.stream().set_read_timeout(Some(Duration::from_secs(10))).unwrap();
        let ended = stray.recv_json::<protocol::Upload>().err().expect("nothing is sent on it");
        assert!(!matches!(ended.kind(), std::io::ErrorKind::TimedOut | std::io::ErrorKind::WouldBlock), "it was kept waiting");
    }

    /// Members' states cross while their items change, from every side at once.
    #[test]
    fn everyone_sharing_at_once_never_locks_up() {
        let (mina, bea, kit) = group_of_three();
        let (finished, wait) = std::sync::mpsc::channel();
        for group in [&mina, &bea, &kit] {
            for _ in 0..2 {
                let (group, finished) = (group.clone(), finished.clone());
                thread::spawn(move || {
                    for _ in 0..300 {
                        let id = code::hex(&link::random_bytes::<8>());
                        group.share(ItemInfo { id: id.clone(), owner: group.me(), name: "a".into(), total_bytes: 1, file_count: 1, folder: false });
                        group.items();
                        group.members();
                        group.unshare(&id);
                    }
                    finished.send(()).unwrap();
                });
            }
        }
        for _ in 0..6 {
            wait.recv_timeout(Duration::from_secs(30)).expect("a member locked up");
        }
        wait_until("every list to settle", || [&mina, &bea, &kit].iter().all(|g| g.items().is_empty()));
    }

    #[test]
    fn a_file_edited_while_sending_never_arrives_as_done() {
        let (mina, _bea, kit) = group_of_three();
        let files = tempfile::tempdir().unwrap();
        let big = files.path().join("save.dat");
        let size = manifest::CHUNK_SIZE as usize * 60;
        fs::write(&big, vec![1u8; size]).unwrap();
        let item = share(&mina, &big);
        wait_until("the item", || kit.items().len() == 1);

        let saves = tempfile::tempdir().unwrap();
        let download = download(&kit, &item, saves.path());
        wait_until("some progress", || download.transfer().done() > 0);
        fs::write(&big, vec![2u8; size]).unwrap();
        wait_until("the download to end", || !download.is_active());
        if download.transfer().phase() == TransferPhase::Done {
            // It finished before the edit; then it's all the shared version.
            assert!(fs::read(saves.path().join("save.dat")).unwrap().iter().all(|b| *b == 1));
        } else {
            assert!(download.transfer().error().is_some_and(|e| e.contains("changed")), "{:?}", download.transfer().error());
            wait_until("the changed item to disappear", || kit.items().is_empty());
        }
    }

    #[test]
    fn a_join_fails_once_nobody_answers() {
        let stale = SocketAddrV6::new(Ipv6Addr::LOCALHOST, 1, 0, 0);
        let bea = open("", "Bea", vec![stale]);
        wait_until("the join to end", || bea.phase() != GroupPhase::Connecting);
        assert_eq!(bea.phase(), GroupPhase::Failed);
        assert!(bea.error().is_some());
    }

    #[test]
    fn leaving_ends_your_shares() {
        let (_mina, bea, kit) = group_of_three();
        let files = tempfile::tempdir().unwrap();
        let big = files.path().join("big.bin");
        fs::write(&big, vec![7u8; manifest::CHUNK_SIZE as usize * 40]).unwrap();
        let item = share(&bea, &big);
        wait_until("the item", || kit.items().len() == 1);

        let saves = tempfile::tempdir().unwrap();
        let download = download(&kit, &item, saves.path());
        wait_until("some progress", || download.transfer().done() > 0);
        bea.leave();
        wait_until("the download to stop", || !download.is_active());
        assert_eq!(download.transfer().phase(), TransferPhase::Failed);
        assert!(download.transfer().done() < download.transfer().total());
    }

    #[test]
    fn the_group_goes_on_without_whoever_created_it() {
        let (mina, bea, kit) = group_of_three();
        let files = tempfile::tempdir().unwrap();
        let big = files.path().join("big.bin");
        let data: Vec<u8> = (0..(manifest::CHUNK_SIZE as usize * 20)).map(|i| (i % 241) as u8).collect();
        fs::write(&big, &data).unwrap();
        let item = share(&bea, &big);
        wait_until("the item", || kit.items().len() == 1);

        let saves = tempfile::tempdir().unwrap();
        let download = download(&kit, &item, saves.path());
        wait_until("some progress", || download.transfer().done() > 0);
        let remembered = mina.addresses();
        mina.leave();
        wait_until("Mina to leave", || bea.members().len() == 2 && kit.members().len() == 2);
        assert_eq!(kit.phase(), GroupPhase::Connected);
        wait_until("the download", || !download.is_active());
        assert_eq!(download.transfer().phase(), TransferPhase::Done, "{:?}", download.transfer().error());
        assert_eq!(fs::read(saves.path().join("big.bin")).unwrap(), data);

        // Sharing goes on, and Mina finds everyone again where she met them.
        let photo = files.path().join("photo.png");
        fs::write(&photo, b"picture").unwrap();
        share(&kit, &photo);
        wait_until("Kit's item", || bea.items().len() == 2);
        let back = open("Night Shift", "Mina", remembered);
        wait_until("Mina to be back", || back.members().len() == 3 && back.items().len() == 2);
    }
}
