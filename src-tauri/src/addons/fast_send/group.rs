//! A live share group. Nobody hosts it: every member online links to every
//! other one and tells them what it shares, so the group goes on with
//! whoever is online. Members find each other through the ones they reach,
//! through the group's [directory](super::directory), and where they met
//! last time. Files never pass through
//! anyone: each download connects straight to the member sharing it.

use super::code::GroupCode;
use super::directory::{Directory, Listing};
use super::gate::{Gate, Pass};
use super::link::{LinkWriter, SecureLink, SILENCE_LIMIT};
use super::net::{self, Target};
use super::protocol::{clip_name, Hello, ItemInfo, MemberInfo, Mesh, Upload};
use super::upload::Shares;
use serde::Serialize;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::io;
use std::net::{Shutdown, SocketAddr, SocketAddrV6, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

const PING_INTERVAL: Duration = Duration::from_secs(15);
/// How often the remembered addresses of members not online are tried.
const RETRY_INTERVAL: Duration = Duration::from_secs(30);
const WELCOME_TIMEOUT: Duration = Duration::from_secs(20);
/// A member that stops reading for this long is dropped instead of stalling everyone.
const WRITE_TIMEOUT: Duration = Duration::from_secs(20);
/// How often this member posts its address; the relay keeps posts 12 hours.
const ANNOUNCE_INTERVAL: Duration = Duration::from_secs(30 * 60);
/// How often the directory is read while no other member is online.
const LOOK_UP_ALONE: Duration = Duration::from_secs(60);
/// How often it's read while some are, to find the ones not linked yet.
const LOOK_UP_TOGETHER: Duration = Duration::from_secs(10 * 60);
/// How often this computer checks whether its own address changed.
const READDRESS_INTERVAL: Duration = Duration::from_secs(60);
/// The most addresses a group remembers.
const ADDRESS_LIMIT: usize = 16;
/// Connections still proving they know the code, and all open ones: in total
/// and from one network. A download holds one for each of its links.
const HANDSHAKES: (usize, usize) = (128, 32);
const CONNECTIONS: (usize, usize) = (1024, 256);
/// The most a member's word is taken for: members it knows, and items it shares.
const STATE_MEMBERS: usize = 64;
const STATE_ITEMS: usize = 1000;
/// The longest file name Windows allows, in characters.
const ITEM_NAME_LIMIT: usize = 255;
/// The longest member key; this app's have 32 characters.
const KEY_LIMIT: usize = 64;
/// The most addresses tried at the same time that members told of: in total
/// and by one member. Those this member knows itself always have room.
const TOLD_DIALS: (usize, usize) = (32, 16);
/// The name of a group whose members never said it.
const UNNAMED_GROUP: &str = "LoadShare group";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum GroupPhase {
    /// Joining with a code, until that member answers.
    Connecting,
    Connected,
    /// This computer left.
    Closed,
    /// Joining never worked.
    Failed,
}

/// Who this computer is in the group.
pub struct Identity {
    /// The same on every visit; see [`MemberInfo::key`].
    pub key: String,
    pub name: String,
}

/// Another member online, as it last described itself.
struct Peer {
    /// The id it goes by. Here it's listed under another one if that was taken.
    claimed: u32,
    key: String,
    name: String,
    /// Where it accepts connections.
    address: SocketAddrV6,
    /// With when each was first listed: an item's id belongs to whoever
    /// listed it first, so nobody can pass theirs off as someone else's.
    items: Vec<(u64, ItemInfo)>,
    /// Its latest state's number; it may arrive over two links at once.
    sequence: u64,
    links: usize,
}

impl Peer {
    /// Whether this is the member `claimed` at `address`. Members know each
    /// other's id and key, so only the address tells who is really speaking.
    fn is(&self, claimed: u32, address: &SocketAddrV6) -> bool {
        self.claimed == claimed && same_place(&self.address, address)
    }
}

pub struct Group {
    pub id: String,
    pub secret: [u8; 16],
    pub shares: Shares,
    me: u32,
    identity: Identity,
    /// Where this computer accepts connections: the address in its code.
    /// It follows this computer's public address when that changes.
    address: Mutex<SocketAddrV6>,
    directory: Arc<dyn Directory>,
    /// Whether a join already read the directory, so it fails only once
    /// nobody found there or in the code answered.
    looked_up: AtomicBool,
    /// Why the first try at joining failed.
    join_error: Mutex<Option<String>>,
    name: Mutex<String>,
    phase: Mutex<GroupPhase>,
    error: Mutex<Option<String>>,
    closed: AtomicBool,
    peers: Mutex<BTreeMap<u32, Peer>>,
    my_items: Mutex<Vec<ItemInfo>>,
    /// Links to the other members by number; two may reach the same member.
    links: Mutex<Vec<(u64, LinkWriter)>>,
    next_link: AtomicU64,
    sequence: AtomicU64,
    /// Counts the items other members list.
    arrivals: AtomicU64,
    /// Where members were reached, most recent first.
    known: Mutex<Vec<SocketAddrV6>>,
    /// The addresses being tried, with the member who told of each, if any.
    dialing: Mutex<HashMap<SocketAddrV6, Option<u32>>>,
    sockets: Mutex<Vec<(SocketAddr, TcpStream)>>,
}

impl Group {
    /// Opens the group on this computer, reachable at `address`, and reaches
    /// for the members last seen at `known` and those in `directory`. A
    /// group with no name yet is being joined: it's connecting until a member
    /// answers, and fails once nobody did.
    #[allow(clippy::too_many_arguments)]
    pub fn open(
        id: String,
        secret: [u8; 16],
        name: String,
        identity: Identity,
        listener: TcpListener,
        address: SocketAddrV6,
        known: Vec<SocketAddrV6>,
        directory: Arc<dyn Directory>,
    ) -> io::Result<Arc<Self>> {
        let joining = name.is_empty();
        let group = Arc::new(Self {
            id,
            secret,
            shares: Shares::default(),
            me: u32::from_le_bytes(super::link::random_bytes::<4>()),
            identity,
            address: Mutex::new(address),
            directory,
            looked_up: AtomicBool::new(false),
            join_error: Mutex::new(None),
            name: Mutex::new(name),
            phase: Mutex::new(if joining { GroupPhase::Connecting } else { GroupPhase::Connected }),
            error: Mutex::new(None),
            closed: AtomicBool::new(false),
            peers: Mutex::new(BTreeMap::new()),
            my_items: Mutex::new(Vec::new()),
            links: Mutex::new(Vec::new()),
            next_link: AtomicU64::new(0),
            sequence: AtomicU64::new(0),
            arrivals: AtomicU64::new(0),
            known: Mutex::new(Vec::new()),
            dialing: Mutex::new(HashMap::new()),
            sockets: Mutex::new(Vec::new()),
        });
        for address in known.into_iter().rev() {
            group.remember(address);
        }
        group.listen(listener)?;
        if joining {
            // Under way before the directory is read, so the join can't fail first.
            for address in group.addresses() {
                group.dial(address, None);
            }
        }
        group.keep_alive();
        group.discover();
        Ok(group)
    }

    /// The code that joins this group through this computer.
    pub fn code(&self) -> String {
        GroupCode { address: self.address(), secret: self.secret }.encode()
    }

    /// Blocks until a member answered a join, or the join failed.
    pub fn wait_until_welcomed(&self) {
        while self.phase() == GroupPhase::Connecting {
            thread::sleep(Duration::from_millis(50));
        }
    }

    pub fn name(&self) -> String {
        self.name.lock().unwrap().clone()
    }

    pub fn phase(&self) -> GroupPhase {
        *self.phase.lock().unwrap()
    }

    pub fn error(&self) -> Option<String> {
        self.error.lock().unwrap().clone()
    }

    pub fn me(&self) -> u32 {
        self.me
    }

    fn address(&self) -> SocketAddrV6 {
        *self.address.lock().unwrap()
    }

    /// Where members were reached, most recent first, to try next time.
    pub fn addresses(&self) -> Vec<SocketAddrV6> {
        self.known.lock().unwrap().clone()
    }

    /// You first, then everyone online by name, each name told apart.
    pub fn members(&self) -> Vec<MemberInfo> {
        let mut others: Vec<_> = self
            .peers
            .lock()
            .unwrap()
            .iter()
            .map(|(id, p)| MemberInfo { id: *id, key: p.key.clone(), name: p.name.clone(), address: p.address })
            .collect();
        others.sort_by_key(|m| m.name.to_lowercase());
        let me = MemberInfo { id: self.me, key: self.identity.key.clone(), name: self.identity.name.clone(), address: self.address() };
        let mut members = vec![me];
        for member in others {
            let name = unique_name(&members, &member.name);
            members.push(MemberInfo { name, ..member });
        }
        members
    }

    /// Your items, then everyone else's, oldest first.
    pub fn items(&self) -> Vec<ItemInfo> {
        let mut items = self.my_items.lock().unwrap().clone();
        let mut theirs: Vec<_> = self.peers.lock().unwrap().values().flat_map(|p| p.items.iter().cloned()).collect();
        theirs.sort_by_key(|(arrival, _)| *arrival);
        let mut taken: HashSet<String> = items.iter().map(|item| item.id.clone()).collect();
        items.extend(theirs.into_iter().map(|(_, item)| item).filter(|item| taken.insert(item.id.clone())));
        items
    }

    /// Where `member` accepts downloads.
    pub fn address_of(&self, member: u32) -> Option<SocketAddrV6> {
        self.peers.lock().unwrap().get(&member).map(|p| p.address)
    }

    /// Lists `item` for everyone. This computer must already share it.
    pub fn share(&self, item: ItemInfo) {
        self.my_items.lock().unwrap().push(item);
        self.broadcast();
    }

    pub fn unshare(&self, id: &str) {
        self.shares.remove(id);
        self.my_items.lock().unwrap().retain(|i| i.id != id);
        self.broadcast();
    }

    /// Leaves the group, ending uploads too. The others stay in it.
    pub fn leave(&self) {
        self.shares.clear();
        send_all(&mut self.links.lock().unwrap(), &Mesh::Bye);
        self.close(GroupPhase::Closed, None);
    }

    fn listen(self: &Arc<Self>, listener: TcpListener) -> io::Result<()> {
        listener.set_nonblocking(true)?;
        let this = self.clone();
        let handshakes = Gate::new(HANDSHAKES.0, HANDSHAKES.1);
        let connections = Gate::new(CONNECTIONS.0, CONNECTIONS.1);
        thread::spawn(move || {
            while !this.closed.load(Ordering::Relaxed) {
                match listener.accept() {
                    // The listener is IPv6 only.
                    Ok((stream, SocketAddr::V6(peer))) => {
                        let (Some(handshake), Some(connection)) = (handshakes.enter(peer.ip()), connections.enter(peer.ip())) else { continue };
                        let this = this.clone();
                        // Without a free thread the connection is dropped.
                        let _ = thread::Builder::new().spawn(move || {
                            // Strangers and wrong codes fail here.
                            let link = SecureLink::accept(stream, &this.secret);
                            drop(handshake);
                            if let Ok(link) = link {
                                this.welcome(link, peer, connection);
                            }
                        });
                    }
                    Ok(_) => {}
                    Err(e) if e.kind() == io::ErrorKind::WouldBlock => thread::sleep(Duration::from_millis(100)),
                    Err(_) => thread::sleep(Duration::from_millis(500)),
                }
            }
        });
        Ok(())
    }

    /// Handles one incoming connection: a member reaching this one, or a
    /// download. It counts as open until `pass` is dropped.
    fn welcome(self: &Arc<Self>, mut link: SecureLink, peer: SocketAddrV6, pass: Pass) {
        if link.stream().set_read_timeout(Some(WELCOME_TIMEOUT)).is_err() {
            return;
        }
        match link.recv_json::<Hello>() {
            Ok(Hello::Member { id, key, name, port, group }) if id != self.me => {
                self.learn_name(&group);
                if link.send_json(&self.welcome_message()).is_ok() {
                    self.attach(link, id, key, &name, SocketAddrV6::new(*peer.ip(), port, 0, 0), None);
                }
            }
            Ok(Hello::Download { item, session, index, links }) => {
                // An edited file isn't the shared one anymore, so it stops being shared.
                // Checked on the link that offers it, and again if sending failed.
                if index == 0 && self.unshare_if_changed(&item) {
                    let _ = link.send_json(&Upload::Changed);
                    return;
                }
                if self.shares.serve(link, pass, &item, session, index, links).is_err() && index == 0 {
                    self.unshare_if_changed(&item);
                }
            }
            _ => {}
        }
    }

    /// Stops sharing `item` if its files changed since, and says whether it did.
    fn unshare_if_changed(&self, item: &str) -> bool {
        let changed = self.shares.get(item).is_some_and(|share| !share.unchanged());
        if changed {
            self.unshare(item);
        }
        changed
    }

    /// The group's name as told to the others: nothing while this member
    /// doesn't know it, so a stand-in never spreads.
    fn known_name(&self) -> String {
        Some(self.name()).filter(|name| name != UNNAMED_GROUP).unwrap_or_default()
    }

    /// Takes the group's name from a member, unless this one knows it already.
    /// Returns whether it was news.
    fn learn_name(&self, name: &str) -> bool {
        let name = clip_name(name);
        let mut mine = self.name.lock().unwrap();
        let news = !name.is_empty() && *mine != name && is_unnamed(&mine);
        if news {
            *mine = name;
        }
        news
    }

    /// Whether a member could be at `address`: only on the internet, so nobody
    /// can point this computer at itself or its own network. A group that runs
    /// on loopback itself stays there.
    fn is_reachable(&self, address: &SocketAddrV6) -> bool {
        net::is_global(address.ip()) || (address.ip().is_loopback() && self.address().ip().is_loopback())
    }

    /// Reaches the member at `address` in the background, once at a time.
    /// While joining, a failure ends the join. `teller` is the member who
    /// told of the address, if one did.
    fn dial(self: &Arc<Self>, address: SocketAddrV6, teller: Option<u32>) {
        {
            let mut dialing = self.dialing.lock().unwrap();
            let told = dialing.values().flatten().count();
            let by_teller = dialing.values().flatten().filter(|by| Some(**by) == teller).count();
            let full = teller.is_some() && (told >= TOLD_DIALS.0 || by_teller >= TOLD_DIALS.1);
            if full || !self.is_reachable(&address) || dialing.contains_key(&address) {
                return;
            }
            dialing.insert(address, teller);
        }
        let this = self.clone();
        thread::spawn(move || {
            let result = this.reach(address);
            if let Err(error) = result {
                this.join_error.lock().unwrap().get_or_insert(error.to_string());
            }
            this.dialing.lock().unwrap().remove(&address);
            this.fail_if_nobody_answered();
        });
    }

    fn reach(self: &Arc<Self>, address: SocketAddrV6) -> io::Result<()> {
        let Identity { key, name } = &self.identity;
        let hello = Hello::Member { id: self.me, key: key.clone(), name: name.clone(), port: self.address().port(), group: self.known_name() };
        let mut link = net::open(address, &self.secret, &hello, Target::Member)?;
        link.stream().set_read_timeout(Some(WELCOME_TIMEOUT))?;
        let Mesh::Welcome { group, id, key, name, port } = link.recv_json::<Mesh>()? else {
            return Err(io::Error::other("That member answered with something unexpected. Both of you should update RBX Tools."));
        };
        if id == self.me {
            return Err(io::Error::other("That's your own code. Paste a code from someone else in the group."));
        }
        self.learn_name(&group);
        self.attach(link, id, key, &name, SocketAddrV6::new(*address.ip(), port, 0, 0), Some(address));
        Ok(())
    }

    /// The answer to a member reaching this one.
    fn welcome_message(&self) -> Mesh {
        let Identity { key, name } = &self.identity;
        Mesh::Welcome { group: self.known_name(), id: self.me, key: key.clone(), name: name.clone(), port: self.address().port() }
    }

    /// Lists the member who says it's `claimed` at `address`, and returns the
    /// id it has here. Another link to a member already listed counts for it;
    /// someone else using its id is listed on their own.
    fn admit(&self, claimed: u32, key: String, name: &str, address: SocketAddrV6) -> u32 {
        let mut peers = self.peers.lock().unwrap();
        if let Some((id, known)) = peers.iter_mut().find(|(_, p)| p.key == key && p.is(claimed, &address)) {
            known.links += 1;
            return *id;
        }
        let mut id = claimed;
        while id == self.me || peers.contains_key(&id) {
            id = u32::from_le_bytes(super::link::random_bytes::<4>());
        }
        peers.insert(id, Peer { claimed, key, name: clip_name(name), address, items: Vec::new(), sequence: 0, links: 1 });
        id
    }

    /// Follows the member `claimed` over `link` until the link ends. `dialed` is
    /// the address this member was reached at, if it didn't come by itself.
    fn attach(self: &Arc<Self>, link: SecureLink, claimed: u32, key: String, name: &str, address: SocketAddrV6, dialed: Option<SocketAddrV6>) {
        // Keys are saved, so nobody may fill the settings with one.
        if key.len() > KEY_LIMIT {
            return;
        }
        let Ok(peer) = link.stream().peer_addr() else { return };
        self.track(link.stream());
        let (writer, mut reader) = link.split();
        if writer.set_write_timeout(Some(WRITE_TIMEOUT)).is_err() || reader.set_read_timeout(Some(SILENCE_LIMIT)).is_err() {
            self.untrack(peer);
            return;
        }
        let number = self.next_link.fetch_add(1, Ordering::Relaxed);
        self.links.lock().unwrap().push((number, writer));
        let id = self.admit(claimed, key, name, address);
        self.remember(address);
        // A join waits for a member who knows the group's name.
        if !self.name().is_empty() {
            self.joined();
        }
        if let Some(dialed) = dialed {
            // Reached: a join needn't wait for the link to end.
            self.dialing.lock().unwrap().remove(&dialed);
            self.fail_if_nobody_answered();
        }
        // Everyone else learns of the new member, and it learns what's shared.
        self.broadcast();
        loop {
            match reader.recv_json::<Mesh>() {
                Ok(Mesh::State { sequence, items, members, group }) => {
                    if self.learn_name(&group) {
                        self.joined();
                        self.broadcast();
                    }
                    self.follow(id, sequence, items, &members);
                }
                Ok(Mesh::Ping | Mesh::Welcome { .. }) => {}
                Ok(Mesh::Bye) | Err(_) => break,
            }
        }
        self.links.lock().unwrap().retain(|(n, _)| *n != number);
        self.untrack(peer);
        let mut peers = self.peers.lock().unwrap();
        if let Some(gone) = peers.get_mut(&id) {
            gone.links -= 1;
            if gone.links == 0 {
                peers.remove(&id);
            }
        }
    }

    fn joined(&self) {
        // Under the phase lock, so a leave can't be overwritten.
        let mut phase = self.phase.lock().unwrap();
        if *phase == GroupPhase::Connecting && !self.closed.load(Ordering::SeqCst) {
            *phase = GroupPhase::Connected;
        }
    }

    /// Takes member `id`'s newest state, and reaches the members it knows.
    fn follow(self: &Arc<Self>, id: u32, sequence: u64, items: Vec<ItemInfo>, members: &[(u32, SocketAddrV6)]) {
        {
            let mut peers = self.peers.lock().unwrap();
            let Some(peer) = peers.get_mut(&id) else { return };
            if sequence <= peer.sequence {
                return;
            }
            peer.sequence = sequence;
            let listed: HashMap<String, u64> = peer.items.drain(..).map(|(arrival, item)| (item.id, arrival)).collect();
            peer.items = items
                .into_iter()
                .filter(|item| item.name.chars().count() <= ITEM_NAME_LIMIT)
                .take(STATE_ITEMS)
                .map(|item| {
                    let arrival = listed.get(&item.id).copied().unwrap_or_else(|| self.arrivals.fetch_add(1, Ordering::Relaxed));
                    (arrival, ItemInfo { owner: id, ..item })
                })
                .collect();
        }
        for &(member, address) in members.iter().take(STATE_MEMBERS) {
            if member != self.me && !self.peers.lock().unwrap().values().any(|p| p.is(member, &address)) {
                self.dial(address, Some(id));
            }
        }
    }

    /// Tells every member what this computer shares and whom it's linked to.
    /// Numbered while holding the links, so a newer state is never sent first.
    fn broadcast(&self) {
        let mut links = self.links.lock().unwrap();
        // One lock at a time besides the links: others take these too.
        let items = self.my_items.lock().unwrap().clone();
        let members = self.peers.lock().unwrap().values().map(|p| (p.claimed, p.address)).collect();
        let sequence = self.sequence.fetch_add(1, Ordering::Relaxed) + 1;
        send_all(&mut links, &Mesh::State { sequence, items, members, group: self.known_name() });
    }

    /// Keeps `address` as the most recent place a member was reached.
    fn remember(&self, address: SocketAddrV6) {
        if address == self.address() {
            return;
        }
        let mut known = self.known.lock().unwrap();
        known.retain(|a| *a != address);
        known.insert(0, address);
        known.truncate(ADDRESS_LIMIT);
    }

    /// Pings so members notice a dead link, and routers keep it open; and
    /// tries the remembered addresses of members who aren't online.
    fn keep_alive(self: &Arc<Self>) {
        let this = self.clone();
        thread::spawn(move || {
            let mut pinged = Instant::now();
            let mut retried: Option<Instant> = None;
            while !this.closed.load(Ordering::Relaxed) {
                if pinged.elapsed() >= PING_INTERVAL {
                    pinged = Instant::now();
                    send_all(&mut this.links.lock().unwrap(), &Mesh::Ping);
                }
                if retried.is_none_or(|at| at.elapsed() >= RETRY_INTERVAL) {
                    retried = Some(Instant::now());
                    let online: Vec<_> = this.peers.lock().unwrap().values().map(|p| p.address).collect();
                    for address in this.addresses().into_iter().filter(|a| !online.contains(a)) {
                        this.dial(address, None);
                    }
                }
                thread::sleep(Duration::from_millis(250));
            }
        });
    }

    /// Ends a join once the directory was read and every member tried, from
    /// it and the code, failed to answer.
    fn fail_if_nobody_answered(&self) {
        let waiting = !self.looked_up.load(Ordering::SeqCst) || !self.dialing.lock().unwrap().is_empty();
        if waiting || self.phase() != GroupPhase::Connecting {
            return;
        }
        if !self.peers.lock().unwrap().is_empty() {
            // Linked, but nobody could say the name: they're joining too, or
            // use an older version. It's learned once someone knows it.
            self.learn_name(UNNAMED_GROUP);
            return self.joined();
        }
        let error = self.join_error.lock().unwrap().clone();
        self.close(GroupPhase::Failed, Some(error.unwrap_or_else(|| net::NOBODY_ONLINE.into())));
    }

    /// Posts where this computer is, follows its address when it changes,
    /// and reaches the members posted in the directory.
    fn discover(self: &Arc<Self>) {
        let this = self.clone();
        thread::spawn(move || {
            let mut announced: Option<Instant> = None;
            let mut looked: Option<Instant> = None;
            let mut readdressed = Instant::now();
            while !this.closed.load(Ordering::Relaxed) {
                if readdressed.elapsed() >= READDRESS_INTERVAL {
                    readdressed = Instant::now();
                    if this.readdress() {
                        announced = None;
                    }
                }
                if announced.is_none_or(|at| at.elapsed() >= ANNOUNCE_INTERVAL) {
                    announced = Some(Instant::now());
                    this.directory.announce(&Listing { key: this.identity.key.clone(), address: this.address() });
                }
                let wait = if this.peers.lock().unwrap().is_empty() { LOOK_UP_ALONE } else { LOOK_UP_TOGETHER };
                if looked.is_none_or(|at| at.elapsed() >= wait) {
                    looked = Some(Instant::now());
                    this.reach_listed();
                }
                thread::sleep(Duration::from_millis(250));
            }
        });
    }

    /// Reaches every member in the directory that isn't online here.
    fn reach_listed(self: &Arc<Self>) {
        let listings = self.directory.look_up();
        let me = self.address();
        for listing in listings {
            let is_online = self.peers.lock().unwrap().values().any(|p| p.key == listing.key && same_place(&p.address, &listing.address));
            if listing.key != self.identity.key && listing.address != me && !is_online {
                self.dial(listing.address, None);
            }
        }
        self.looked_up.store(true, Ordering::SeqCst);
        self.fail_if_nobody_answered();
    }

    /// Takes this computer's new public address, if it changed. Members
    /// linked now keep their links; the rest find it in the directory.
    fn readdress(&self) -> bool {
        let Some(ip) = self.directory.my_ip() else { return false };
        let mut address = self.address.lock().unwrap();
        if *address.ip() == ip {
            return false;
        }
        *address = SocketAddrV6::new(ip, address.port(), 0, 0);
        true
    }

    /// Keeps a clone of `stream` to shut down on close; after a close, or
    /// if it's already gone, shuts it now.
    fn track(&self, stream: &TcpStream) {
        let mut sockets = self.sockets.lock().unwrap();
        match (stream.peer_addr(), stream.try_clone()) {
            (Ok(peer), Ok(clone)) if !self.closed.load(Ordering::SeqCst) => sockets.push((peer, clone)),
            _ => {
                let _ = stream.shutdown(Shutdown::Both);
            }
        }
    }

    /// Forgets the socket to `peer`; it's keyed by the address seen when
    /// tracked, since a dead socket can't report its peer.
    fn untrack(&self, peer: SocketAddr) {
        self.sockets.lock().unwrap().retain(|(address, _)| *address != peer);
    }

    /// Ends the group on this computer. The first reason counts. Uploads
    /// already running keep going until this computer leaves.
    fn close(&self, phase: GroupPhase, reason: Option<String>) {
        let mut current = self.phase.lock().unwrap();
        if self.closed.swap(true, Ordering::SeqCst) {
            return;
        }
        *self.error.lock().unwrap() = reason;
        *current = phase;
        drop(current);
        self.links.lock().unwrap().clear();
        for (_, socket) in self.sockets.lock().unwrap().drain(..) {
            let _ = socket.shutdown(Shutdown::Both);
        }
    }
}

/// Whether two addresses are one computer's: the same port in the same home
/// network, as Windows also connects from temporary addresses there.
fn same_place(a: &SocketAddrV6, b: &SocketAddrV6) -> bool {
    a.port() == b.port() && a.ip().octets()[..8] == b.ip().octets()[..8]
}

/// Whether `name` only stands in for a group's real name.
pub fn is_unnamed(name: &str) -> bool {
    name.is_empty() || name == UNNAMED_GROUP
}

/// Sends `message` to every member. A member it can't reach is cut off,
/// so its reader drops it and later sends don't wait on it again.
fn send_all(links: &mut Vec<(u64, LinkWriter)>, message: &Mesh) {
    links.retain_mut(|(_, writer)| {
        let sent = writer.send_json(message).is_ok();
        if !sent {
            writer.shutdown();
        }
        sent
    });
}

/// `name`, tidied and cut to length, or `name (2)`, `name (3)`… if one of
/// `members` already uses it. Members' names come from the network.
fn unique_name(members: &[MemberInfo], name: &str) -> String {
    let name = clip_name(name);
    let taken = |candidate: &str| members.iter().any(|m| m.name.eq_ignore_ascii_case(candidate));
    if !taken(&name) {
        return name;
    }
    (2..).map(|n| format!("{name} ({n})")).find(|candidate| !taken(candidate)).unwrap()
}
