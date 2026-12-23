//! Groups and downloads between services on this computer.

use super::*;
use crate::poll::poll_until;
use std::fs;
use std::net::{Ipv6Addr, TcpListener};
use std::path::Path;
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

fn wait_until(what: &str, done: impl Fn() -> bool) {
    assert!(poll_until(Duration::from_secs(30), Duration::from_millis(20), done), "timed out waiting for {what}");
}

fn loopback() -> (TcpListener, SocketAddrV6) {
    let listener = TcpListener::bind("[::1]:0").unwrap();
    let address = SocketAddrV6::new(Ipv6Addr::LOCALHOST, listener.local_addr().unwrap().port(), 0, 0);
    (listener, address)
}

/// A directory kept in memory, standing in for the relay.
#[derive(Default)]
struct Board(Mutex<Vec<network::directory::Listing>>);

impl network::directory::Directory for Board {
    fn my_ip(&self) -> Option<Ipv6Addr> {
        Some(Ipv6Addr::LOCALHOST)
    }
    fn announce(&self, listing: &network::directory::Listing) {
        self.0.lock().unwrap().push(listing.clone());
    }
    fn look_up(&self) -> Vec<network::directory::Listing> {
        self.0.lock().unwrap().clone()
    }
}

/// Opens the group on loopback as `my_name`, reaching for `known`.
fn open(name: &str, my_name: &str, known: Vec<SocketAddrV6>) -> Arc<Group> {
    open_with(name, my_name, known, Arc::new(Board::default()))
}

fn open_with(name: &str, my_name: &str, known: Vec<SocketAddrV6>, directory: Arc<dyn network::directory::Directory>) -> Arc<Group> {
    let (listener, address) = loopback();
    let identity = Identity { key: code::hex(&network::link::random_bytes::<8>()), name: my_name.into() };
    Group::open([9; 16], name.into(), identity, listener, address, known, directory).unwrap()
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
    let big: Vec<u8> = (0..(transfer::manifest::CHUNK_SIZE as usize * 3 + 12345)).map(|i| (i * 31 % 251) as u8).collect();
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
    assert_eq!(first.transfer().phase(), DownloadPhase::Done, "{:?}", first.transfer().error());
    assert_eq!(second.transfer().phase(), DownloadPhase::Done, "{:?}", second.transfer().error());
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
    assert_eq!(clash.transfer().phase(), DownloadPhase::Failed);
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
    let data: Vec<u8> = (0..(transfer::manifest::CHUNK_SIZE as usize * 40)).map(|i| (i % 253) as u8).collect();
    fs::write(&big, &data).unwrap();
    let item = share(&mina, &big);
    wait_until("the item", || kit.items().len() == 1);

    let saves = tempfile::tempdir().unwrap();
    let paused = download(&kit, &item, saves.path());
    wait_until("some progress", || paused.transfer().done() > 0);
    paused.pause();
    wait_until("the pause", || !paused.is_active());
    assert_eq!(paused.transfer().phase(), DownloadPhase::Paused);
    let kept = paused.transfer().done();

    paused.start(sharer(&kit, &item), kit.secret);
    wait_until("the resume to check saved parts", || paused.transfer().phase() != DownloadPhase::Starting);
    assert!(paused.transfer().done() >= kept, "the resume started over");
    wait_until("the resumed download", || !paused.is_active());
    assert_eq!(paused.transfer().phase(), DownloadPhase::Done, "{:?}", paused.transfer().error());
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
    assert_eq!(again.transfer().phase(), DownloadPhase::Done, "{:?}", again.transfer().error());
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
    // Mina may reach Bea first, which connects Bea just before the name arrives.
    wait_until("the name", || bea.name() == "Night Shift");
    wait_until("both to meet", || mina.members().len() == 2);
}

#[test]
fn a_joiner_reached_first_still_learns_the_groups_name() {
    // The code leads somewhere that never answers, so Bea reaches nobody herself.
    let (_silent, nowhere) = loopback();
    let bea = open("", "Bea", vec![nowhere]);
    let _mina = open("Night Shift", "Mina", vec![code_of(&bea)]);
    wait_until("Mina to reach Bea", || bea.phase() == GroupPhase::Connected);
    assert!(poll_until(Duration::from_secs(3), Duration::from_millis(20), || bea.name() == "Night Shift"), "the name never arrived");
}

#[test]
fn a_group_saved_before_its_name_arrived_gets_it_later() {
    let service = LoadShareService::new(None);
    let mut state = service.state.lock().unwrap();
    let group = open("Night Shift", "Mina", Vec::new());
    let unnamed = SavedGroup { id: group.id.clone(), name: String::new(), code: group.code(), addresses: Vec::new(), members: Vec::new() };
    state.settings.update(|s| s.remember(unnamed)).unwrap();
    assert_eq!(state.describe().groups[0].name, "New group");
    state.group = Some(group);
    assert_eq!(state.describe().groups[0].name, "Night Shift");
}

/// A directory that takes a second to answer, and knows nobody.
struct SlowDirectory;

impl network::directory::Directory for SlowDirectory {
    fn my_ip(&self) -> Option<Ipv6Addr> {
        Some(Ipv6Addr::LOCALHOST)
    }
    fn announce(&self, _: &network::directory::Listing) {}
    fn look_up(&self) -> Vec<network::directory::Listing> {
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
    link: network::link::SecureLink,
}

impl Impostor {
    /// Links to `to` under the id and key of `victim`.
    fn posing_as(victim: &MemberInfo, to: &Group) -> Self {
        let hello = protocol::Hello::Member { id: victim.id, key: victim.key.clone(), name: victim.name.clone(), port: 9, group: String::new() };
        let mut link = network::open(code_of(to), &to.secret, &hello, network::Target::Member).unwrap();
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
    let mut stray = network::open(code_of(&mina), &mina.secret, &hello, network::Target::Sharer).unwrap();
    stray.stream().set_read_timeout(Some(Duration::from_secs(10))).unwrap();
    let ended = stray.recv_json::<protocol::Upload>().err().expect("nothing is sent on it");
    assert!(!matches!(ended.kind(), std::io::ErrorKind::TimedOut | std::io::ErrorKind::WouldBlock), "it was kept waiting");
}

/// Members' states cross while their items change, from every side at once.
#[test]
fn everyone_sharing_at_once_never_locks_up() {
    let (mina, bea, kit) = group_of_three();
    let files = tempfile::tempdir().unwrap();
    let note = files.path().join("note.txt");
    fs::write(&note, b"note").unwrap();
    let (finished, wait) = mpsc::channel();
    for group in [&mina, &bea, &kit] {
        for _ in 0..2 {
            let (group, finished, note) = (group.clone(), finished.clone(), note.clone());
            thread::spawn(move || {
                for _ in 0..300 {
                    let id = share(&group, &note).id;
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
    let size = transfer::manifest::CHUNK_SIZE as usize * 60;
    fs::write(&big, vec![1u8; size]).unwrap();
    let item = share(&mina, &big);
    wait_until("the item", || kit.items().len() == 1);

    let saves = tempfile::tempdir().unwrap();
    let download = download(&kit, &item, saves.path());
    wait_until("some progress", || download.transfer().done() > 0);
    fs::write(&big, vec![2u8; size]).unwrap();
    wait_until("the download to end", || !download.is_active());
    if download.transfer().phase() == DownloadPhase::Done {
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
    fs::write(&big, vec![7u8; transfer::manifest::CHUNK_SIZE as usize * 40]).unwrap();
    let item = share(&bea, &big);
    wait_until("the item", || kit.items().len() == 1);

    let saves = tempfile::tempdir().unwrap();
    let download = download(&kit, &item, saves.path());
    wait_until("some progress", || download.transfer().done() > 0);
    bea.leave();
    wait_until("the download to stop", || !download.is_active());
    assert_eq!(download.transfer().phase(), DownloadPhase::Failed);
    assert!(download.transfer().done() < download.transfer().total());
}

#[test]
fn the_group_goes_on_without_whoever_created_it() {
    let (mina, bea, kit) = group_of_three();
    let files = tempfile::tempdir().unwrap();
    let big = files.path().join("big.bin");
    let data: Vec<u8> = (0..(transfer::manifest::CHUNK_SIZE as usize * 20)).map(|i| (i % 241) as u8).collect();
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
    assert_eq!(download.transfer().phase(), DownloadPhase::Done, "{:?}", download.transfer().error());
    assert_eq!(fs::read(saves.path().join("big.bin")).unwrap(), data);

    // Sharing goes on, and Mina finds everyone again where she met them.
    let photo = files.path().join("photo.png");
    fs::write(&photo, b"picture").unwrap();
    share(&kit, &photo);
    wait_until("Kit's item", || bea.items().len() == 2);
    let back = open("Night Shift", "Mina", remembered);
    wait_until("Mina to be back", || back.members().len() == 3 && back.items().len() == 2);
}
