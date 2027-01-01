//! The window. Closing it frees all of its memory; recording carries on without it.
use gtk::{glib, prelude::*};
use sanos_clip::*;
use serde_json::{json, Value};
use std::{cell::RefCell, rc::Rc, time::Duration};

type Config = Rc<RefCell<Value>>;

fn column(spacing: i32) -> gtk::Box {
    let b = gtk::Box::new(gtk::Orientation::Vertical, spacing);
    b.set_margin_top(16); b.set_margin_bottom(16); b.set_margin_start(16); b.set_margin_end(16);
    b
}
fn store(c: &Config, key: &str, v: Value) {
    c.borrow_mut()[key] = v;
    if let Err(e) = save_config(&c.borrow()) { eprintln!("Could not save settings: {e}"); }
}
fn label(text: &str) -> gtk::Label { gtk::Label::builder().label(text).xalign(0.0).hexpand(true).build() }

fn fill_keys(win: &gtk::Window) {
    let (area, grid) = (column(10), gtk::Grid::builder().row_spacing(8).column_spacing(14).build());
    area.append(&grid);
    let current = keys::current();
    for (row, (ident, text, _)) in keys::ACTIONS.into_iter().enumerate() {
        let key = current.iter().find(|k| k.0 == ident).map_or("Not set", |k| k.1.as_str());
        let copy = gtk::Button::from_icon_name("edit-paste-symbolic");
        copy.set_tooltip_text(Some("Copy command to clipboard"));
        let command = format!("{} {ident}", keys::exe());
        copy.connect_clicked(move |b| b.clipboard().set_text(&command));
        grid.attach(&label(text), 0, row as i32, 1, 1);
        grid.attach(&label(key), 1, row as i32, 1, 1);
        grid.attach(&copy, 2, row as i32, 1, 1);
    }
    let change = gtk::Button::with_label("Change keys…");
    change.connect_clicked(|_| if let Some([program, arg]) = keys::settings_command() {
        if let Ok(mut c) = std::process::Command::new(program).arg(arg).spawn() {
            std::thread::spawn(move || c.wait());
        }
    });
    let refresh = gtk::Button::with_label("Refresh");
    let w = win.clone();
    refresh.connect_clicked(move |_| fill_keys(&w));
    area.append(&change);
    area.append(&refresh);
    area.append(&gtk::Label::builder().label(keys::hint()).wrap(true).max_width_chars(60).build());
    win.set_child(Some(&area));
}

fn build(app: &gtk::Application) {
    if let Some(w) = app.active_window() { return w.present(); }
    let cfg: Config = Rc::new(RefCell::new(load_config()));
    let win = gtk::ApplicationWindow::builder().application(app).title(NAME).icon_name(APP_ID)
        .default_width(460).build();
    let (area, grid) = (column(8), gtk::Grid::builder().row_spacing(8).column_spacing(12).build());
    area.append(&grid);
    let mut rows = 0;
    let mut row = |text: &str, w: &gtk::Widget| {
        w.set_hexpand(true);
        grid.attach(&gtk::Label::builder().label(text).xalign(0.0).build(), 0, rows, 1, 1);
        grid.attach(w, 1, rows, 1, 1);
        rows += 1;
    };
    let same = |v: &[&str]| v.iter().map(|s| (s.to_string(), s.to_string())).collect::<Vec<_>>();
    let mut audio = vec![(String::new(), "None".to_string())];
    audio.extend(query("--list-audio-devices"));
    let mut desk = vec![("default_output".to_string(), "Default output".to_string())];
    desk.extend(audio.clone());

    let mut choice = |key: &'static str, text: &str, items: Vec<(String, String)>| {
        let names: Vec<&str> = items.iter().map(|i| i.1.as_str()).collect();
        let w = gtk::DropDown::from_strings(&names);
        let saved = cfg.borrow()[key].as_str().unwrap_or("").to_string();
        if let Some(n) = items.iter().position(|i| i.0 == saved) { w.set_selected(n as u32); }
        let c = cfg.clone();
        let shown = items.get(w.selected() as usize).map(|i| i.0.clone()).unwrap_or_default();
        c.borrow_mut()[key] = json!(shown);
        w.connect_selected_notify(move |w| {
            if let Some(i) = items.get(w.selected() as usize) { store(&c, key, json!(i.0)); }
        });
        row(text, w.upcast_ref());
    };
    choice("source", "Capture", sources());
    choice("desktop", "Desktop audio", desk);
    choice("mic", "Microphone", audio);
    choice("quality", "Quality", same(&["very_high", "ultra", "high", "medium"]));
    choice("codec", "Video codec", same(&["auto", "h264", "hevc", "av1"]));
    choice("container", "Container", same(&["mp4", "mkv"]));
    choice("storage", "Replay buffer in", vec![("ram".into(), "RAM".into()),
        ("disk".into(), "Disk (less RAM, more SSD wear)".into())]);
    for (key, text, lo, hi) in [("fps", "FPS", 1.0, 500.0), ("seconds", "Clip length (s)", 2.0, 3600.0)] {
        let w = gtk::SpinButton::with_range(lo, hi, 1.0);
        w.set_value(cfg.borrow()[key].as_f64().unwrap_or(60.0));
        let c = cfg.clone();
        w.connect_value_changed(move |w| store(&c, key, json!(w.value_as_int())));
        row(text, w.upcast_ref());
    }
    let folder = gtk::Entry::builder().text(cfg.borrow()["folder"].as_str().unwrap_or("")).build();
    let c = cfg.clone();
    folder.connect_changed(move |w| store(&c, "folder", json!(w.text().as_str())));
    row("Save to", folder.upcast_ref());

    let status = gtk::Label::builder().label("Ready").wrap(true).selectable(true).max_width_chars(50).build();
    let buttons: Vec<gtk::Button> = ["Start recording", "Start replay buffer", "Save clip",
        "Pause / resume recording", "Keybindings"].into_iter().map(gtk::Button::with_label).collect();
    let update = {
        let (b, status) = (buttons.clone(), status.clone());
        Rc::new(move |state: Option<(bool, bool, String)>| {
            let running = state.is_some();
            let (record, replay, message) = state.unwrap_or_default();
            b[0].set_label(if record { "Stop recording" } else { "Start recording" });
            b[1].set_label(if replay { "Stop replay buffer" } else { "Start replay buffer" });
            b[2].set_sensitive(replay);
            b[3].set_sensitive(record);
            if running { status.set_text(&message); }
        })
    };
    for (b, cmd) in buttons.iter().zip(["record", "replay", "save", "pause"]) {
        let (c, update) = (cfg.clone(), update.clone());
        b.connect_clicked(move |_| {
            if let Err(e) = save_config(&c.borrow()) { eprintln!("{e}"); }
            update(send(cmd, true));
        });
    }
    let parent = win.clone();
    buttons[4].connect_clicked(move |_| {
        let keys_win = gtk::Window::builder().title("Keybindings").transient_for(&parent)
            .destroy_with_parent(true).default_width(560).build();
        fill_keys(&keys_win);
        keys_win.present();
    });
    for b in &buttons { area.append(b); }
    area.append(&status);
    win.set_child(Some(&area));
    update(send("status", false));
    let weak = win.downgrade();
    glib::timeout_add_local(Duration::from_millis(500), move || {
        if weak.upgrade().is_none() { return glib::ControlFlow::Break; }
        update(send("status", false));
        glib::ControlFlow::Continue
    });
    // A transient keybindings window must not keep the app alive.
    let app = app.clone();
    win.connect_close_request(move |_| { app.quit(); glib::Propagation::Proceed });
    win.present();
}

fn main() -> glib::ExitCode {
    // A small settings window does not need the GPU renderer and its driver memory.
    if std::env::var_os("GSK_RENDERER").is_none() { std::env::set_var("GSK_RENDERER", "cairo"); }
    glib::set_prgname(Some(APP_ID));
    glib::set_application_name(NAME);
    let app = gtk::Application::builder().application_id(APP_ID).build();
    app.connect_activate(build);
    app.run()
}
