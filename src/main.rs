//! Command line and background recorder. Deliberately does not link GTK.
use sanos_clip::*;
use std::{fs, io::*, os::unix::net::*, os::unix::process::CommandExt, process::*, thread};
use std::sync::{atomic::{AtomicBool, Ordering}, mpsc};
use std::time::{Duration, Instant};

const MODES: [&str; 2] = ["record", "replay"];
static QUIT: AtomicBool = AtomicBool::new(false);
extern "C" fn quit(_: i32) { QUIT.store(true, Ordering::SeqCst); }

enum Event { Client(UnixStream), Saved(String) }

fn signal(child: &Child, sig: i32) { unsafe { libc::kill(child.id() as i32, sig); } }

struct Daemon { procs: [Option<Child>; 2], message: String, events: mpsc::Sender<Event> }

impl Daemon {
    fn say(&mut self, text: String) {
        if let Ok(mut c) = Command::new("notify-send").args(["-a", NAME, "-i", APP_ID, NAME, &text]).spawn() {
            thread::spawn(move || c.wait());
        }
        self.message = text;
    }

    fn start(&mut self, mode: usize) -> Result<()> {
        let c = load_config();
        let text = |k: &str| c[k].as_str().unwrap_or("").to_string();
        let number = |k: &str| (c[k].as_f64().unwrap_or(60.0) as u64).to_string();
        let folder = match text("folder").strip_prefix("~/") {
            Some(rest) => home().join(rest),
            None => text("folder").into(),
        };
        fs::create_dir_all(&folder)?;
        fs::create_dir_all(cache_dir())?;
        let mut cmd = Command::new(GSR);
        cmd.args(["-w", &text("source"), "-f", &number("fps"), "-q", &text("quality"),
                  "-k", &text("codec"), "-c", &text("container")]);
        let tracks: Vec<String> = ["desktop", "mic"].iter().map(|k| text(k)).filter(|t| !t.is_empty()).collect();
        if !tracks.is_empty() { cmd.args(["-a", &tracks.join("|")]); }
        if text("source") == "portal" {
            fs::create_dir_all(config_dir())?;
            cmd.args(["-restore-portal-session", "yes", "-portal-session-token-filepath"])
               .arg(config_dir().join(format!("token-{}", MODES[mode])));
        }
        if mode == 1 {
            cmd.args(["-r", &number("seconds")]);
            if text("storage") == "disk" { cmd.args(["-replay-storage", "disk"]); }
            cmd.arg("-o").arg(&folder);
        } else {
            let mut t = [0u8; 64];
            let n = unsafe {
                let now = libc::time(std::ptr::null_mut());
                let mut tm: libc::tm = std::mem::zeroed();
                libc::localtime_r(&now, &mut tm);
                libc::strftime(t.as_mut_ptr().cast(), t.len(), c"Video_%Y-%m-%d_%H-%M-%S".as_ptr(), &tm)
            };
            let name = format!("{}.{}", String::from_utf8_lossy(&t[..n]), text("container"));
            cmd.arg("-o").arg(folder.join(name));
        }
        cmd.stdout(Stdio::piped()).stderr(fs::File::create(cache_dir().join(format!("{}.log", MODES[mode])))?);
        // If this process dies, the recorder still gets told to finish its file.
        unsafe { cmd.pre_exec(|| { libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGINT); Ok(()) }); }
        let mut child = cmd.spawn()?;
        let (out, tx) = (child.stdout.take().unwrap(), self.events.clone());
        thread::spawn(move || {
            for line in BufReader::new(out).lines().map_while(Result::ok) {
                if line.starts_with('/') { let _ = tx.send(Event::Saved(line)); }
            }
        });
        self.procs[mode] = Some(child);
        Ok(())
    }

    fn run(&mut self, cmd: &str) {
        match cmd {
            "record" | "replay" => {
                let mode = usize::from(cmd == "replay");
                let title = ["Recording", "Replay buffer"][mode];
                if let Some(p) = &self.procs[mode] {
                    signal(p, libc::SIGINT);
                    self.message = "Stopping…".into();
                } else {
                    match self.start(mode) {
                        Ok(()) => self.say(format!("{title} started")),
                        Err(e) => self.say(format!("{title} could not start: {e}")),
                    }
                }
            }
            "save" => match &self.procs[1] {
                Some(p) => signal(p, libc::SIGUSR1),
                None => self.say("Start the replay buffer first".into()),
            },
            "pause" => if let Some(p) = &self.procs[0] {
                signal(p, libc::SIGUSR2);
                self.say("Pause toggled".into());
            },
            "stop" => self.procs.iter().flatten().for_each(|p| signal(p, libc::SIGINT)),
            _ => {}
        }
    }

    fn reap(&mut self) {
        for mode in 0..2 {
            let Some(status) = self.procs[mode].as_mut().and_then(|p| p.try_wait().ok().flatten()) else { continue };
            self.procs[mode] = None;
            if status.success() {
                self.message = "Stopped".into();
            } else {
                let log = fs::read(cache_dir().join(format!("{}.log", MODES[mode]))).unwrap_or_default();
                let log = String::from_utf8_lossy(&log);
                let mut tail: Vec<_> = log.lines().rev().take(4).collect();
                tail.reverse();
                self.say(format!("{} failed ({status}):\n{}", MODES[mode], tail.join("\n")));
            }
        }
    }
}

fn daemon() -> Result<()> {
    fs::create_dir_all(runtime_dir())?;
    let lock = fs::File::create(runtime_dir().join("sanos-clip.lock"))?;
    use std::os::fd::AsRawFd;
    if unsafe { libc::flock(lock.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } != 0 { return Ok(()); }
    let _ = fs::remove_file(socket());
    let listener = UnixListener::bind(socket())?;
    for s in [libc::SIGINT, libc::SIGTERM, libc::SIGHUP] {
        unsafe { libc::signal(s, quit as extern "C" fn(i32) as libc::sighandler_t); }
    }
    let (tx, rx) = mpsc::channel();
    let clients = tx.clone();
    thread::spawn(move || for s in listener.incoming().flatten() { let _ = clients.send(Event::Client(s)); });
    let mut d = Daemon { procs: [None, None], message: "Ready".into(), events: tx };
    let mut active = Instant::now();
    while !QUIT.load(Ordering::SeqCst) {
        match rx.recv_timeout(Duration::from_millis(200)) {
            Ok(Event::Client(mut s)) => {
                let _ = s.set_read_timeout(Some(Duration::from_secs(1)));
                let mut line = String::new();
                if s.try_clone().and_then(|c| BufReader::new(c).read_line(&mut line)).is_ok() {
                    d.run(line.trim());
                    d.reap();
                    let on = |i: usize| u8::from(d.procs[i].is_some());
                    let _ = write!(s, "{}{}{}", on(0), on(1), d.message);
                }
                active = Instant::now();
            }
            Ok(Event::Saved(path)) => d.say(format!("Saved {path}")),
            Err(_) => {}
        }
        d.reap();
        if d.procs.iter().any(Option::is_some) { active = Instant::now(); }
        if active.elapsed() > Duration::from_secs(5) { break; } // nothing to do: use no memory at all
    }
    let _ = fs::remove_file(socket());
    d.run("stop");
    let deadline = Instant::now() + Duration::from_secs(15);
    for mut p in d.procs.into_iter().flatten() {
        while matches!(p.try_wait(), Ok(None)) {
            if Instant::now() > deadline { let _ = p.kill(); }
            thread::sleep(Duration::from_millis(50));
        }
    }
    Ok(())
}

fn main() {
    let arg = std::env::args().nth(1).unwrap_or_else(|| "show".into());
    match arg.as_str() {
        "daemon" => if let Err(e) = daemon() { eprintln!("{e}"); std::process::exit(1) },
        "show" => { let e = Command::new(sibling("sanos-clip-gui")).exec(); eprintln!("{e}"); }
        "setup-keys" => keys::setup(),
        "remove-keys" => keys::remove(),
        "stop" | "status" => match send(&arg, false) {
            Some((r, p, m)) => println!("recording: {r}, replay: {p}\n{m}"),
            None => println!("Nothing is running."),
        },
        "record" | "replay" | "save" | "pause" => { send(&arg, true); }
        _ => eprintln!("usage: sanos-clip [show|record|replay|save|pause|stop|status]"),
    }
}
