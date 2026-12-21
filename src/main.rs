#![windows_subsystem = "windows"]
mod audio;
mod cloud;
mod colors;
mod library;
mod ui;
use library::{Data, Event, Track};
use rodio::{Decoder, OutputStream, OutputStreamBuilder, Sink, Source};
use slint::{ComponentHandle, Timer, TimerMode, VecModel};
use std::{cell::RefCell, fs::File, path::PathBuf, rc::Rc, time::Duration};
use ui::Player;

#[derive(Default)]
struct Deck {
    files: Vec<Track>,
    db: Data,
    dir: PathBuf,
    readonly: bool,
    rows: Vec<usize>,
    cursor: usize,
    selected: usize,
    confirm: String,
    pending: bool,
    cancel: std::sync::Arc<std::sync::atomic::AtomicBool>,
    token: usize,
    syncing: bool,
    tx: Option<std::sync::mpsc::Sender<Event>>,
    stream: Option<OutputStream>,
    sink: Option<Sink>,
    length: Duration,
    saved: i32,
    history: Vec<usize>,
}
fn clock(d: Duration) -> slint::SharedString {
    let n = d.as_secs();
    format!("{}:{:02}", n / 60, n % 60).into()
}
impl Deck {
    fn stop(&mut self, w: &Player) {
        self.cancel
            .store(true, std::sync::atomic::Ordering::Relaxed);
        if self.pending {
            w.set_status("Stopped".into())
        }
        self.token += 1;
        self.pending = false;
        if let Some(s) = self.sink.take() {
            s.stop()
        }
        w.set_playing(false);
        w.set_progress(0.);
        w.set_elapsed(clock(Duration::ZERO));
    }
    fn start(&mut self, w: &Player, i: usize) {
        if i >= self.files.len() {
            return;
        }
        self.stop(w);
        w.set_current(i as i32);
        w.set_total("0:00".into());
        self.refresh(w);
        let path = self.files[i].location(&self.dir);
        if !self.files[i].id.is_empty() && !path.is_file() {
            self.fetch(w, i, path);
            return;
        }
        let tone = self.db.tone;
        let gain = if self.db.normalize {
            let Ok(meta) = path.metadata() else {
                w.set_status("Cannot open this track".into());
                return;
            };
            let key = format!(
                "v1:{path:?}:{}:{:?}:{tone:?}",
                meta.len(),
                meta.modified().ok()
            );
            if let Some(&v) = self.db.gains.get(&key) {
                v
            } else {
                self.pending = true;
                self.cancel = Default::default();
                let cancel = self.cancel.clone();
                let tx = self.tx.clone().unwrap();
                let token = self.token;
                w.set_status("Measuring volume…".into());
                std::thread::spawn(move || {
                    let gain = audio::measure(&path, tone, &cancel);
                    let _ = tx.send(Event::Gain(token, key, gain));
                });
                return;
            }
        } else {
            10f32.powf(-tone.bass.max(tone.mid).max(tone.high).max(0) as f32 / 20.)
        };
        let title = self.files[i].title.clone();
        let Ok(src) = File::open(path)
            .map_err(|_| ())
            .and_then(|f| Decoder::try_from(f).map_err(|_| ()))
        else {
            w.set_status("Cannot open this track".into());
            return;
        };
        if self.stream.is_none() {
            self.stream = OutputStreamBuilder::open_default_stream().ok()
        }
        let Some(stream) = &self.stream else {
            w.set_status("No audio output available".into());
            return;
        };
        self.length = src.total_duration().unwrap_or_default();
        let s = Sink::connect_new(stream.mixer());
        s.set_volume(w.get_volume() as f32 / 100.);
        s.append(audio::Filter::new(src, tone).amplify(gain));
        self.sink = Some(s);
        w.set_total(clock(self.length));
        w.set_playing(true);
        w.set_status(title.into());
    }
    fn advance(&mut self, w: &Player, back: bool, auto: bool) {
        let n = self.files.len();
        if n == 0 {
            return;
        }
        let i = w.get_current().max(0) as usize;
        let j = if auto && w.get_repeat() {
            i
        } else if back {
            self.history.pop().unwrap_or((i + n - 1) % n)
        } else if w.get_shuffle() && n > 1 {
            let seed = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .subsec_nanos() as usize;
            (i + 1 + seed % (n - 1)) % n
        } else if auto && i + 1 == n {
            self.stop(w);
            return;
        } else {
            (i + 1) % n
        };
        if !back && j != i {
            if self.history.len() >= 256 {
                self.history.remove(0);
            }
            self.history.push(i)
        }
        self.start(w, j)
    }
    fn volume(&mut self, w: &Player, v: i32) {
        let v = v.clamp(0, 100);
        if v == 0 && w.get_volume() > 0 {
            self.saved = w.get_volume()
        }
        w.set_volume(v);
        if let Some(s) = &self.sink {
            s.set_volume(v as f32 / 100.)
        }
    }
    fn action(&mut self, w: &Player, cmd: &str) {
        let v = w.get_volume();
        match cmd {
            "up" => self.volume(w, (v / 5 + 1) * 5),
            "down" => self.volume(w, ((v - 1) / 5) * 5),
            "mute" => self.volume(
                w,
                if v == 0 {
                    if self.saved > 0 { self.saved } else { 35 }
                } else {
                    0
                },
            ),
            "stop" => self.stop(w),
            "next" | "prev" => self.advance(w, cmd == "prev", false),
            "play" => {
                if let Some(s) = &self.sink {
                    if s.is_paused() {
                        s.play()
                    } else {
                        s.pause()
                    }
                    w.set_playing(!s.is_paused())
                } else if !self.files.is_empty() {
                    self.start(w, w.get_current().max(0) as usize)
                }
            }
            _ => {}
        }
    }
    fn tick(&mut self, w: &Player) {
        if let Some(s) = &self.sink {
            if s.empty() {
                self.advance(w, false, true);
                return;
            }
            let pos = s.get_pos();
            w.set_elapsed(clock(pos));
            if !self.length.is_zero() {
                w.set_progress((pos.as_secs_f32() / self.length.as_secs_f32()).min(1.))
            }
        }
    }
}
fn main() -> Result<(), slint::PlatformError> {
    let w = Player::new()?;
    colors::install(&w);
    let deck = Rc::new(RefCell::new(Deck::default()));
    let (tx, rx) = std::sync::mpsc::channel();
    deck.borrow_mut().tx = Some(tx);
    let mut args = std::env::args_os().skip(1).peekable();
    let test = args.peek().is_some_and(|a| a == "--self-test");
    if test {
        std::panic::set_hook(Box::new(|info| {
            let _ = std::fs::write("test-panic.txt", info.to_string());
            std::process::exit(1);
        }));
        args.next();
        w.set_volume(0)
    }
    let _scratch = if test {
        let temp = tempfile::tempdir().unwrap();
        deck.borrow_mut().dir = temp.path().into();
        Some(temp)
    } else {
        None
    };
    deck.borrow_mut().init(&w, test);
    deck.borrow_mut().add(&w, args.map(PathBuf::from).collect());
    let (weak, d) = (w.as_weak(), deck.clone());
    w.on_action(move |a| {
        let w = weak.unwrap();
        if a == "add" || (a == "play" && d.borrow().files.is_empty()) {
            if let Some(paths) = rfd::FileDialog::new()
                .set_title("Add local music")
                .add_filter("Music", &["mp3", "flac", "wav", "ogg"])
                .pick_files()
            {
                d.borrow_mut().add(&w, paths)
            }
        } else {
            d.borrow_mut().command(&w, a.as_str())
        }
    });
    let (weak, d) = (w.as_weak(), deck.clone());
    w.on_reorder(move |a, b| {
        d.borrow_mut()
            .reorder(&weak.unwrap(), a as usize, b as usize)
    });
    let (weak, d) = (w.as_weak(), deck.clone());
    w.on_move_options(move |i| d.borrow_mut().move_options(&weak.unwrap(), i as usize));
    let (weak, d) = (w.as_weak(), deck.clone());
    w.on_transfer(move |i| d.borrow_mut().transfer(&weak.unwrap(), i as usize));
    let (weak, d) = (w.as_weak(), deck.clone());
    w.on_choose(move |i| {
        let mut p = d.borrow_mut();
        p.history.clear();
        p.pick(&weak.unwrap(), i as usize)
    });
    let (weak, d) = (w.as_weak(), deck.clone());
    w.on_level(move |v| d.borrow_mut().volume(&weak.unwrap(), v));
    let d = deck.clone();
    w.on_seek(move |v| {
        let p = d.borrow();
        if let Some(s) = &p.sink {
            if !p.length.is_zero() {
                let _ = s.try_seek(p.length.mul_f32(v));
            }
        }
    });
    let weak = w.as_weak();
    // Keep the entire press/move/release sequence in Slint. Starting a native
    // caption drag mid-press would swallow the release and leave input grabbed.
    w.on_drag_window(move |dx, dy| {
        let w = weak.unwrap();
        let window = w.window();
        let scale = window.scale_factor();
        let pos = window.position();
        window.set_position(slint::PhysicalPosition::new(
            pos.x + (dx * scale).round() as i32,
            pos.y + (dy * scale).round() as i32,
        ));
    });
    let weak = w.as_weak();
    w.on_minimize_window(move || weak.unwrap().window().set_minimized(true));
    w.on_exit_window(|| {
        let _ = slint::quit_event_loop();
    });
    let test_deck = deck.clone();
    let timer = Timer::default();
    let weak = w.as_weak();
    timer.start(TimerMode::Repeated, Duration::from_millis(100), move || {
        while let Ok(event) = rx.try_recv() {
            deck.borrow_mut().event(&weak.unwrap(), event)
        }
        deck.borrow_mut().tick(&weak.unwrap())
    });
    if test {
        self_test(&w, test_deck);
    }
    w.show()?;
    colors::refresh_after_layout(&w);
    slint::run_event_loop()
}
fn self_test(w: &Player, deck: Rc<RefCell<Deck>>) {
    w.invoke_action("library".into());
    w.set_query("night".into());
    w.invoke_action("filter".into());
    assert_eq!(w.get_count(), "1/1");
    w.invoke_action("lists".into());
    w.set_name("Road trip".into());
    w.invoke_action("new".into());
    w.invoke_choose(1);
    w.invoke_choose(0);
    deck.borrow_mut().verify(w);
    w.invoke_action("lists".into());
    w.invoke_choose(0);
    w.invoke_action("open".into());
    w.invoke_level(37);
    w.invoke_action("up".into());
    assert_eq!(w.get_volume(), 40);
    w.invoke_action("down".into());
    assert_eq!(w.get_volume(), 35);
    w.invoke_level(0);
    w.set_normalize(true);
    w.invoke_action("apply".into());
    w.invoke_action("player".into());
    w.invoke_choose(0);
    let weak = w.as_weak();
    Timer::single_shot(Duration::from_millis(850), move || {
        let w = weak.unwrap();
        let mut report = format!(
            "persistence=ok dedup=ok sync_failure=ok playing={} progress={} duration={} ",
            w.get_playing(),
            w.get_progress(),
            w.get_total()
        );
        assert!(w.get_playing() && w.get_progress() > 0.);
        assert!(colors::native_caption(&w));
        report.push_str("native_frame=ok ");
        assert!(!deck.borrow().db.gains.is_empty());
        if let Ok(p) = w.window().take_snapshot() {
            std::fs::write("preview.rgba", p.as_bytes()).unwrap();
            report.push_str(&format!("{}x{} ", p.width(), p.height()));
        }
        use slint::platform::{PointerEventButton, WindowEvent};
        let gesture = |x, y, end| {
            let position = slint::LogicalPosition::new(x, y);
            let button = PointerEventButton::Left;
            w.window()
                .dispatch_event(WindowEvent::PointerMoved { position });
            w.window()
                .dispatch_event(WindowEvent::PointerPressed { position, button });
            let position = slint::LogicalPosition::new(x, end);
            w.window()
                .dispatch_event(WindowEvent::PointerMoved { position });
            w.window()
                .dispatch_event(WindowEvent::PointerReleased { position, button });
        };
        gesture(100., 109., 129.);
        assert_eq!(w.get_current(), 1);
        assert!(w.get_playing());
        assert_eq!(deck.borrow().files[1].title, "Green Room");
        let probe = Player::new().unwrap();
        colors::install(&probe);
        let mut saved = Deck {
            dir: deck.borrow().dir.clone(),
            ..Default::default()
        };
        saved.init(&probe, true);
        assert_eq!(saved.files[1].title, "Green Room");
        gesture(100., 129., 109.);
        assert_eq!(w.get_current(), 0);
        gesture(366., 129., 129.);
        assert_eq!(w.get_page(), 7);
        std::fs::write("move.rgba", w.window().take_snapshot().unwrap().as_bytes()).unwrap();
        w.invoke_transfer(0);
        assert_eq!(w.get_page(), 7);
        assert_eq!(deck.borrow().files.len(), 2);
        w.invoke_action("player".into());
        report.push_str("drag=ok duplicate=ok ");
        w.invoke_action("play".into());
        report.push_str(&format!("paused={} ", !w.get_playing()));
        w.invoke_seek(0.5);
        w.invoke_action("play".into());
        let weak = w.as_weak();
        Timer::single_shot(Duration::from_millis(450), move || {
            let w = weak.unwrap();
            report.push_str(&format!("seek={} ", w.get_progress()));
            w.set_normalize(false);
            w.invoke_action("apply".into());
            w.invoke_action("player".into());
            w.invoke_action("next".into());
            report.push_str(&format!(
                "next={} playing={} ",
                w.get_current(),
                w.get_playing()
            ));
            w.invoke_action("prev".into());
            w.invoke_action("stop".into());
            report.push_str(&format!(
                "prev={} stopped={}",
                w.get_current(),
                !w.get_playing()
            ));
            w.invoke_action("lists".into());
            w.set_name("Empty list".into());
            w.invoke_action("new".into());
            w.invoke_action("lists".into());
            w.invoke_choose(0);
            w.invoke_action("open".into());
            w.invoke_move_options(1);
            w.invoke_transfer(1);
            assert_eq!(deck.borrow().files.len(), 1);
            w.invoke_action("lists".into());
            w.invoke_choose(2);
            w.invoke_action("open".into());
            assert_eq!(deck.borrow().files[0].title, "Night Drive");
            report.push_str(" transfer=ok ");
            for page in ["menu", "settings", "style", "library", "server", "lists"] {
                w.invoke_action(page.into());
                if let Ok(p) = w.window().take_snapshot() {
                    std::fs::write(format!("{page}.rgba"), p.as_bytes()).unwrap();
                }
            }
            w.invoke_action("player".into());
            w.invoke_level(37);
            let scroll = |x, y, delta_y| {
                let position = slint::LogicalPosition::new(x, y);
                w.window()
                    .dispatch_event(slint::platform::WindowEvent::PointerMoved { position });
                w.window()
                    .dispatch_event(slint::platform::WindowEvent::PointerScrolled {
                        position,
                        delta_x: 0.,
                        delta_y,
                    });
                w.get_volume()
            };
            for (x, y) in [
                (200., 375.),
                (200., 285.),
                (50., 469.),
                (315., 469.),
                (200., 459.),
                (200., 478.),
                (71., 469.),
            ] {
                report.push_str(&format!(" off={}", scroll(x, y, 120.)));
            }
            report.push_str(&format!(
                " on={} down={}",
                scroll(200., 469., 120.),
                scroll(200., 469., -120.)
            ));
            for n in 0..26 {
                w.set_theme(n);
                w.invoke_action("player".into());
                let p = w.window().take_snapshot().unwrap();
                std::fs::write(format!("palette-{n}.rgba"), p.as_bytes()).unwrap();
            }
            w.set_theme(6);
            w.invoke_action("style".into());
            std::fs::write("teal.rgba", w.window().take_snapshot().unwrap().as_bytes()).unwrap();
            report.push_str(&format!(
                " black={}",
                !w.get_green_icon() && colors::verify_frame(&w)
            ));
            assert!(!w.get_rounded_corners());
            w.set_rounded_corners(true);
            w.set_green_icon(true);
            w.set_mac_controls(true);
            w.invoke_action("apply".into());
            report.push_str(&format!(" green={}", colors::verify_frame(&w)));
            let restored = Player::new().unwrap();
            colors::install(&restored);
            let mut fresh = Deck {
                dir: deck.borrow().dir.clone(),
                ..Default::default()
            };
            fresh.init(&restored, true);
            assert!(restored.get_green_icon());
            assert!(restored.get_mac_controls());
            assert!(restored.get_rounded_corners());
            report.push_str(" corners=ok");
            assert_eq!(restored.get_theme(), 6);
            restored.show().unwrap();
            colors::refresh_after_layout(&restored);
            report.push_str(" restored_icon=ok");
            w.set_rounded_corners(false);
            w.set_extra(100);
            w.set_theme(1);
            w.invoke_action("apply".into());
            w.invoke_action("player".into());
            let weak = w.as_weak();
            Timer::single_shot(Duration::from_millis(400), move || {
                let w = weak.unwrap();
                assert!(colors::verify_frame(&restored));
                assert!(!colors::native_caption(&restored));
                assert!(!colors::native_caption(&w));
                let snap = restored.window().take_snapshot().unwrap();
                std::fs::write("restored.rgba", snap.as_bytes()).unwrap();
                report.push_str(" startup_icon=ok");
                if let Ok(p) = w.window().take_snapshot() {
                    report.push_str(&format!(" after_resize={}", colors::verify_frame(&w)));
                    report.push_str(&format!(" resized={}x{}", p.width(), p.height()));
                    std::fs::write("large.rgba", p.as_bytes()).unwrap();
                }
                report.push_str(" mac_frame=ok");
                std::fs::write("test-result.txt", report).unwrap();
                slint::quit_event_loop().unwrap();
            });
        });
    });
}
