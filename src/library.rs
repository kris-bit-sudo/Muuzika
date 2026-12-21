use super::*;
use cloud::{Cloud, Server};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::HashSet;
#[derive(Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct Track {
    pub title: String,
    pub path: PathBuf,
    pub id: String,
    pub profile: String,
}
impl Track {
    fn key(&self) -> String {
        if self.id.is_empty() {
            format!("local:{}", self.path.to_string_lossy().to_lowercase())
        } else {
            format!("{}:{}", self.profile, self.id)
        }
    }
    pub fn location(&self, dir: &std::path::Path) -> PathBuf {
        if self.id.is_empty() {
            self.path.clone()
        } else {
            dir.join(format!("{:x}.audio", Sha256::digest(self.key())))
        }
    }
}
#[derive(Serialize, Deserialize, Default)]
struct Playlist {
    name: String,
    songs: Vec<Track>,
}
#[derive(Serialize, Deserialize, Default)]
pub struct Data {
    #[serde(default)]
    pub normalize: bool,
    #[serde(default)]
    pub tone: audio::Tone,
    #[serde(default)]
    pub theme: i32,
    #[serde(default)]
    pub green_icon: bool,
    #[serde(default)]
    pub mac_controls: bool,
    #[serde(default)]
    pub rounded_corners: bool,
    #[serde(default)]
    pub extra: i32,
    #[serde(default)]
    pub gains: std::collections::HashMap<String, f32>,
    library: Vec<Track>,
    lists: Vec<Playlist>,
    active: usize,
    server: Server,
}
pub enum Event {
    Gain(usize, String, Option<f32>),
    Sync(Option<usize>, Result<Vec<Track>, &'static str>),
    Audio(usize, Result<(), &'static str>),
}
impl Deck {
    pub fn init(&mut self, w: &Player, test: bool) {
        if !test {
            self.dir = std::env::var_os("LOCALAPPDATA")
                .map(PathBuf::from)
                .unwrap_or_default()
                .join("Muuzika4");
        }
        if !self.dir.as_os_str().is_empty() {
            let path = self.dir.join("library.json");
            if let Err(e) = std::fs::create_dir_all(&self.dir)
                .and_then(|_| std::fs::read(path))
                .and_then(|b| {
                    self.db = serde_json::from_slice(&b)?;
                    Ok(())
                })
            {
                if e.kind() != std::io::ErrorKind::NotFound {
                    self.readonly = true;
                    w.set_notice("Library unreadable. Saving disabled".into());
                }
            }
        }
        if self.db.lists.is_empty() {
            self.db.lists.push(Playlist {
                name: "Favorites".into(),
                ..Default::default()
            })
        }
        self.db.active = self.db.active.min(self.db.lists.len() - 1);
        self.files = self.db.lists[self.db.active].songs.clone();
        if !self.files.is_empty() {
            w.set_current(0);
            w.set_status("Press Play to start".into())
        }
        w.set_normalize(self.db.normalize);
        w.set_low(self.db.tone.bass);
        w.set_mid(self.db.tone.mid);
        w.set_high(self.db.tone.high);
        w.set_green_icon(self.db.green_icon);
        w.set_mac_controls(self.db.mac_controls);
        w.set_rounded_corners(self.db.rounded_corners);
        w.set_theme(self.db.theme.clamp(0, 25));
        w.set_extra(self.db.extra.clamp(0, 200));
        self.fields(w);
        self.refresh(w);
    }
    fn fields(&self, w: &Player) {
        w.set_endpoint(self.db.server.url.clone().into());
        w.set_username(self.db.server.user.clone().into());
        w.set_password("".into());
        w.set_api(self.db.server.api)
    }
    pub fn save(&mut self, w: &Player) {
        self.persist(w);
    }
    fn persist(&mut self, w: &Player) -> bool {
        self.db.lists[self.db.active].songs = self.files.clone();
        if self.dir.as_os_str().is_empty() {
            return false;
        }
        let write = || -> std::io::Result<()> {
            let mut f = tempfile::NamedTempFile::new_in(&self.dir)?;
            serde_json::to_writer(&mut f, &self.db)?;
            f.as_file().sync_all()?;
            f.persist(self.dir.join("library.json"))?;
            Ok(())
        };
        if self.readonly || write().is_err() {
            w.set_notice("Unable to save library".into());
            return false;
        }
        true
    }

    pub fn move_options(&mut self, w: &Player, row: usize) {
        if w.get_page() != 0 {
            return;
        }
        let Some(&i) = self.rows.get(row) else { return };
        w.set_moving_index(i as i32);
        w.set_moving_title(self.files[i].title.clone().into());
        w.set_queue_length(self.files.len() as i32);
        let names: Vec<slint::SharedString> = self
            .db
            .lists
            .iter()
            .enumerate()
            .filter(|(j, _)| *j != self.db.active)
            .map(|(_, p)| p.name.clone().into())
            .collect();
        w.set_destinations(Rc::new(VecModel::from(names)).into());
        self.page(w, 7);
        if w.get_current() == i as i32 && (self.sink.is_some() || self.pending) {
            w.set_notice("Moving this track to another playlist stops playback.".into());
        }
    }

    pub fn reorder(&mut self, w: &Player, from: usize, to: usize) {
        let (a, b) = match w.get_page() {
            0 => {
                let (Some(&a), Some(&b)) = (self.rows.get(from), self.rows.get(to)) else {
                    return;
                };
                (a, b)
            }
            7 => (from, to),
            _ => return,
        };
        if a >= self.files.len() || b >= self.files.len() {
            return;
        }
        if a != b {
            let item = self.files.remove(a);
            self.files.insert(b, item);
            if !self.persist(w) {
                let item = self.files.remove(b);
                self.files.insert(a, item);
                self.db.lists[self.db.active].songs = self.files.clone();
                return;
            }
            let remap = |i: usize| {
                if i == a {
                    b
                } else if a < i && i <= b {
                    i - 1
                } else if b <= i && i < a {
                    i + 1
                } else {
                    i
                }
            };
            if w.get_current() >= 0 {
                w.set_current(remap(w.get_current() as usize) as i32);
            }
            for i in &mut self.history {
                *i = remap(*i);
            }
        }
        if w.get_page() == 7 {
            self.page(w, 0)
        } else {
            self.cursor = to;
            w.set_notice("".into());
            self.refresh(w);
        }
    }

    pub fn transfer(&mut self, w: &Player, choice: usize) {
        if w.get_page() != 7 {
            return;
        }
        let i = w.get_moving_index() as usize;
        let Some(dest) = (0..self.db.lists.len())
            .filter(|&j| j != self.db.active)
            .nth(choice)
        else {
            return;
        };
        let Some(track) = self.files.get(i) else {
            return;
        };
        let key = track.key();
        if self.db.lists[dest].songs.iter().any(|t| t.key() == key) {
            w.set_notice("Already in that playlist. Nothing moved.".into());
            return;
        }
        self.db.lists[dest].songs.push(self.files.remove(i));
        if !self.persist(w) {
            let t = self.db.lists[dest].songs.pop().unwrap();
            self.files.insert(i, t);
            self.db.lists[self.db.active].songs = self.files.clone();
            return;
        }
        if w.get_current() == i as i32 {
            self.reset(w);
            if !self.files.is_empty() {
                w.set_current(i.min(self.files.len() - 1) as i32);
                w.set_status("Press Play to start".into());
            }
        } else if w.get_current() > i as i32 {
            w.set_current(w.get_current() - 1);
        }
        self.history.retain(|&j| j != i);
        for j in &mut self.history {
            if *j > i {
                *j -= 1;
            }
        }
        self.page(w, 0);
        let message = slint::SharedString::from(format!("Moved to {}", self.db.lists[dest].name));
        w.set_notice(message.clone());
        let weak = w.as_weak();
        Timer::single_shot(Duration::from_secs(2), move || {
            if let Some(window) = weak.upgrade() {
                if window.get_notice() == message {
                    window.set_notice("".into());
                }
            }
        });
    }
    pub fn refresh(&mut self, w: &Player) {
        let page = w.get_page();
        let query = w.get_query().to_lowercase();
        let mut labels: Vec<slint::SharedString> = vec![];
        self.rows.clear();
        let active = self.db.active;
        if page == 2 {
            for (i, p) in self.db.lists.iter().enumerate() {
                self.rows.push(i);
                labels.push(format!("{}    ·    {}", p.name, p.songs.len()).into())
            }
            w.set_marker(active as i32);
            w.set_selected(self.selected as i32);
        } else {
            let keys: HashSet<_> = self.files.iter().map(Track::key).collect();
            let src = if page == 1 {
                &self.db.library
            } else {
                &self.files
            };
            for (i, t) in src.iter().enumerate() {
                if !query.is_empty() && !t.title.to_lowercase().contains(&query) {
                    continue;
                }
                self.rows.push(i);
                let mark = if page != 1 {
                    ""
                } else if keys.contains(&t.key()) {
                    "✓   "
                } else {
                    "+   "
                };
                labels.push(
                    format!(
                        "{mark}{}{}",
                        if page == 0 || t.id.is_empty() {
                            ""
                        } else {
                            "☁  "
                        },
                        t.title
                    )
                    .into(),
                )
            }
            let marker = if page == 0 {
                self.rows
                    .iter()
                    .position(|&i| i as i32 == w.get_current())
                    .map_or(-1, |i| i as i32)
            } else {
                -1
            };
            w.set_marker(marker);
            self.cursor = self.cursor.min(self.rows.len().saturating_sub(1));
            w.set_selected(if query.is_empty() || self.rows.is_empty() {
                marker
            } else {
                self.cursor as i32
            });
        }
        w.set_caption(
            format!(
                "{}   ·   {} tracks",
                self.db.lists[active].name,
                self.files.len()
            )
            .into(),
        );
        w.set_count(
            if query.is_empty() || self.rows.is_empty() {
                self.rows.len().to_string()
            } else {
                format!("{}/{}", self.cursor + 1, self.rows.len())
            }
            .into(),
        );
        w.set_tracks(Rc::new(VecModel::from(labels)).into());
    }
    pub fn add(&mut self, w: &Player, paths: Vec<PathBuf>) {
        if paths.is_empty() {
            return;
        }
        let mut lib: HashSet<_> = self.db.library.iter().map(Track::key).collect();
        let mut queue: HashSet<_> = self.files.iter().map(Track::key).collect();
        for path in paths {
            let t = Track {
                title: path
                    .file_stem()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .into(),
                path,
                ..Default::default()
            };
            if lib.insert(t.key()) {
                self.db.library.push(t.clone())
            }
            if queue.insert(t.key()) {
                self.files.push(t)
            }
        }
        self.commit(w);
    }
    fn commit(&mut self, w: &Player) {
        if w.get_current() < 0 && !self.files.is_empty() {
            w.set_current(0);
            w.set_status("Press Play to start".into())
        }
        self.save(w);
        self.refresh(w);
    }
    pub fn pick(&mut self, w: &Player, row: usize) {
        let Some(&i) = self.rows.get(row) else { return };
        self.confirm.clear();
        w.set_notice("".into());
        match w.get_page() {
            0 => {
                self.cursor = row;
                self.history.clear();
                self.start(w, i);
                self.refresh(w)
            }
            1 => {
                let t = self.db.library[i].clone();
                if let Some(j) = self.files.iter().position(|f| f.key() == t.key()) {
                    self.files.remove(j);
                    self.history.clear();
                    if w.get_current() == j as i32 {
                        self.reset(w)
                    } else if w.get_current() > j as i32 {
                        w.set_current(w.get_current() - 1);
                        if self.pending {
                            self.stop(w)
                        }
                    }
                } else {
                    self.files.push(t)
                }
                self.commit(w)
            }
            2 => {
                self.selected = i;
                w.set_selected(row as i32)
            }
            _ => {}
        }
    }
    fn reset(&mut self, w: &Player) {
        self.stop(w);
        self.history.clear();
        w.set_current(-1);
        w.set_status("No track selected".into());
        w.set_total("0:00".into())
    }
    fn page(&mut self, w: &Player, page: i32) {
        w.set_page(page);
        self.cursor = 0;
        self.selected = self.db.active;
        w.set_name("".into());
        w.set_query("".into());
        w.set_notice("".into());
        self.fields(w);
        self.refresh(w)
    }
    pub fn command(&mut self, w: &Player, c: &str) {
        let confirmed = self.confirm == c;
        self.confirm.clear();
        w.set_notice("".into());
        match c {
            "menu" => self.page(w, 4),
            "settings" => self.page(w, 5),
            "style" => self.page(w, 6),
            "apply" => {
                self.db.normalize = w.get_normalize();
                self.db.tone = audio::Tone {
                    bass: w.get_low(),
                    mid: w.get_mid(),
                    high: w.get_high(),
                };
                self.db.theme = w.get_theme();
                self.db.green_icon = w.get_green_icon();
                self.db.mac_controls = w.get_mac_controls();
                self.db.rounded_corners = w.get_rounded_corners();
                colors::caption(w);
                colors::refresh_after_layout(w);
                self.db.extra = w.get_extra();
                w.set_notice("Saved".into());
                self.save(w);
            }
            "quick" => {
                if self.db.server.url.is_empty() {
                    self.page(w, 3)
                } else {
                    self.fields(w);
                    self.command(w, "sync")
                }
            }
            "player" => self.page(w, 0),
            "library" => self.page(w, 1),
            "lists" => self.page(w, 2),
            "server" => self.page(w, 3),
            "clear" | "filter" => {
                if c == "clear" {
                    w.set_query("".into())
                }
                self.cursor = 0;
                self.refresh(w)
            }
            "forward" | "back" => {
                let n = self.rows.len();
                if n > 0 {
                    self.cursor = (self.cursor + if c == "back" { n - 1 } else { 1 }) % n;
                    self.refresh(w)
                }
            }
            "new" | "rename" | "open" | "delete" => {
                if self.syncing {
                    w.set_notice("Wait for sync to finish".into());
                    return;
                }
                let name = w.get_name().trim().to_owned();
                if c == "new" || c == "rename" {
                    if name.is_empty()
                        || self
                            .db
                            .lists
                            .iter()
                            .any(|p| p.name.to_lowercase() == name.to_lowercase())
                    {
                        w.set_notice("Choose a unique playlist name".into());
                        return;
                    }
                    if c == "new" {
                        self.selected = self.db.lists.len();
                        self.db.lists.push(Playlist {
                            name,
                            songs: vec![],
                        })
                    } else {
                        self.db.lists[self.selected].name = name;
                        w.set_name("".into());
                        self.save(w);
                        self.refresh(w);
                        return;
                    }
                }
                if c == "delete" {
                    if self.db.lists.len() == 1 {
                        w.set_notice("Keep at least one playlist".into());
                        return;
                    }
                    if !confirmed {
                        self.confirm = c.into();
                        w.set_notice("Click Delete again to remove this list".into());
                        return;
                    }
                    self.db.lists.remove(self.selected);
                    if self.db.active == self.selected {
                        self.reset(w);
                        self.db.active = 0;
                        self.files = self.db.lists[0].songs.clone()
                    } else if self.db.active > self.selected {
                        self.db.active -= 1
                    }
                    self.selected = self.db.active;
                    self.commit(w);
                    return;
                }
                if self.db.active != self.selected {
                    self.reset(w);
                    self.db.active = self.selected;
                    self.files = self.db.lists[self.selected].songs.clone()
                }
                self.commit(w);
                self.page(w, if c == "new" { 1 } else { 0 })
            }

            "save" | "sync" | "missing" | "forget" => {
                if self.syncing {
                    w.set_notice("Sync in progress".into());
                    return;
                }
                if c == "forget" {
                    if !confirmed {
                        self.confirm = c.into();
                        w.set_notice("Click Forget again to disconnect".into());
                        return;
                    }
                    self.db.server.forget();
                    self.db.server = Server::default();
                    self.fields(w);
                    self.save(w);
                    return;
                }
                if c != "missing" {
                    let s = match Server::new(&w.get_endpoint(), &w.get_username(), w.get_api()) {
                        Ok(v) => v,
                        Err(e) => {
                            w.set_notice(e.into());
                            return;
                        }
                    };
                    if let Err(e) = s.save(&w.get_password()) {
                        w.set_notice(e.into());
                        return;
                    }
                    self.db.server = s;
                    self.fields(w);
                    w.set_notice("Server saved".into());
                    self.save(w);
                    if c == "save" {
                        return;
                    }
                }
                if self.db.server.url.is_empty() {
                    self.page(w, 3);
                    w.set_notice("Set up your server first".into());
                    return;
                }
                let s = self.db.server.clone();
                let tx = self.tx.clone().unwrap();
                let target = (c == "missing").then_some(self.db.active);
                self.syncing = true;
                w.set_notice("Syncing library…".into());
                std::thread::spawn(move || {
                    let result = Cloud::connect(s).and_then(|c| c.songs());
                    let _ = tx.send(Event::Sync(target, result));
                });
            }
            _ => self.action(w, c),
        }
    }
    pub fn fetch(&mut self, w: &Player, i: usize, path: PathBuf) {
        let t = &self.files[i];
        let s = self.db.server.clone();
        if s.url.is_empty() || t.profile != s.profile() {
            w.set_status("Connect this track’s server in Library".into());
            return;
        }
        let id = t.id.clone();
        let tx = self.tx.clone().unwrap();
        let token = self.token;
        self.pending = true;
        w.set_status("Opening remote track…".into());
        std::thread::spawn(move || {
            let r = Cloud::connect(s).and_then(|c| c.download(&id, &path));
            let _ = tx.send(Event::Audio(token, r));
        });
    }
    pub fn event(&mut self, w: &Player, e: Event) {
        match e {
            Event::Gain(token, key, result) if token == self.token => {
                let i = w.get_current() as usize;
                self.pending = false;
                if let Some(g) = result {
                    self.db.gains.insert(key, g);
                    self.save(w);
                    self.start(w, i)
                } else {
                    w.set_status("Could not measure volume".into())
                }
            }
            Event::Audio(token, r) if token == self.token => {
                let i = w.get_current() as usize;
                self.pending = false;
                match r {
                    Ok(()) => self.start(w, i),
                    Err(e) => w.set_status(e.into()),
                }
            }
            Event::Sync(target, r) => {
                self.syncing = false;
                match r {
                    Err(e) => w.set_notice(e.into()),
                    Ok(songs) => {
                        let profile = self.db.server.profile();
                        self.db
                            .library
                            .retain(|t| t.id.is_empty() || t.profile != profile);
                        let n = songs.len();
                        let before = self.files.len();
                        if target == Some(self.db.active) {
                            let mut keys: HashSet<_> = self.files.iter().map(Track::key).collect();
                            self.files
                                .extend(songs.iter().filter(|t| keys.insert(t.key())).cloned())
                        }
                        self.db.library.extend(songs);
                        w.set_notice(
                            if target.is_some() {
                                format!("{} tracks added", self.files.len() - before)
                            } else {
                                format!("{n} server tracks synced")
                            }
                            .into(),
                        );
                        self.commit(w)
                    }
                }
            }
            _ => {}
        }
    }
}

impl Deck {
    pub fn verify(&mut self, w: &Player) {
        let mut copy = Deck {
            dir: self.dir.clone(),
            ..Default::default()
        };
        copy.init(w, true);
        assert_eq!(copy.db.lists.len(), 2);
        assert_eq!(copy.db.active, 1);
        assert_eq!(copy.files[0].title, "Night Drive");
        assert_eq!(copy.files[1].title, "Green Room");
        let song = Track {
            title: "Cloud song".into(),
            id: "1".into(),
            profile: copy.db.server.profile(),
            ..Default::default()
        };
        for _ in 0..2 {
            copy.event(w, Event::Sync(Some(1), Ok(vec![song.clone()])))
        }
        assert_eq!(copy.files.len(), 3);
        copy.event(w, Event::Sync(None, Err("Offline")));
        assert_eq!(copy.db.library.len(), 3);
        self.save(w);
        self.refresh(w);
    }
}
