use crate::config::{
    clamp_preamp_db, find_cli_binary, find_in_path, format_db, next_mode, parse_status_output,
    profile_by_key, read_saved_mode, read_saved_preamp, state_mtime_signature, DspStatus, APP_ID,
    APP_TITLE, PREAMP_MAX_DB, PREAMP_MIN_DB, PROFILES, SERVICE_NAME,
};
use crate::icons::{IconState, ProfileIcon};
use gtk::gdk;
use gtk::gio;
use gtk::glib;
use gtk::prelude::*;
use gtk::{
    Align, Application, ApplicationWindow, Box as GtkBox, Button, CssProvider, Grid, HeaderBar,
    Label, Orientation, ReliefStyle, Scale, Settings, StyleContext, Switch, WindowPosition,
    STYLE_PROVIDER_PRIORITY_APPLICATION,
};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::path::PathBuf;
use std::process::Command;
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::thread;
use std::time::Duration;

const APP_CSS: &str = r#"
window.maxx-mini-window {
    background-color: #14171f;
    color: #edf1f7;
}

headerbar.maxx-mini-header {
    background-color: #181c26;
    background-image: none;
    border-bottom: 1px solid rgba(255, 255, 255, 0.07);
    min-height: 38px;
    padding: 0 8px;
}

headerbar.maxx-mini-header .title {
    color: #f8fafc;
    font-weight: 700;
    font-size: 10pt;
}

.maxx-mini-root {
    background-color: #14171f;
    padding: 12px 14px 12px 14px;
}

.maxx-dot {
    font-size: 9pt;
    padding-left: 4px;
}

.maxx-dot-active {
    color: #4ade80;
}

.maxx-dot-bypass {
    color: #fbbf24;
}

.maxx-dot-offline {
    color: #f87171;
}

.maxx-tile {
    background-color: #1c212e;
    background-image: none;
    border: 1px solid rgba(255, 255, 255, 0.07);
    border-radius: 10px;
    padding: 10px 8px;
    color: #cbd5e1;
    box-shadow: none;
    transition: background-color 120ms ease, border-color 120ms ease;
}

.maxx-tile:hover {
    background-color: #232a3a;
    border-color: rgba(96, 165, 250, 0.45);
}

.maxx-tile.active {
    background-color: #172d4a;
    border: 1.5px solid #3b9eff;
    color: #ffffff;
}

.maxx-tile.active-bypass {
    background-color: #2c2317;
    border: 1.5px solid #f59e0b;
    color: #fde68a;
}

.maxx-tile-label {
    font-size: 9pt;
    font-weight: 600;
}

.maxx-tile.active .maxx-tile-label {
    color: #ffffff;
}

.maxx-tile.active-bypass .maxx-tile-label {
    color: #fcd34d;
}

.maxx-preamp-row {
    background-color: #181c26;
    border: 1px solid rgba(255, 255, 255, 0.06);
    border-radius: 10px;
    padding: 6px 10px;
}

.maxx-muted {
    color: #8f9bb0;
    font-size: 8.5pt;
    font-weight: 600;
}

.maxx-val-btn {
    background-color: transparent;
    background-image: none;
    border: 1px solid transparent;
    border-radius: 6px;
    padding: 2px 6px;
    color: #60b4ff;
    font-size: 8.8pt;
    font-weight: 700;
    box-shadow: none;
    min-width: 52px;
}

.maxx-val-btn:hover {
    background-color: rgba(59, 158, 255, 0.14);
    border-color: rgba(59, 158, 255, 0.30);
}

scale.maxx-mini-scale trough {
    min-height: 5px;
    border-radius: 3px;
    border: none;
    background-color: #272f40;
}

scale.maxx-mini-scale highlight {
    border-radius: 3px;
    border: none;
    background-color: #3b9eff;
}

scale.maxx-mini-scale slider {
    min-width: 14px;
    min-height: 14px;
    border-radius: 999px;
    background-color: #f8fafc;
    border: 2px solid #3b9eff;
    box-shadow: none;
}

switch.maxx-mini-switch {
    background-color: #2a3244;
    border: 1px solid rgba(255, 255, 255, 0.10);
}

switch.maxx-mini-switch:checked {
    background-color: #2563eb;
    border-color: #60a5fa;
}

.maxx-offline-bar {
    background-color: rgba(239, 68, 68, 0.12);
    border: 1px solid rgba(239, 68, 68, 0.30);
    border-radius: 8px;
    padding: 5px 9px;
}

.maxx-offline-text {
    color: #fca5a5;
    font-size: 8.3pt;
    font-weight: 600;
}

.maxx-mini-action {
    background-color: #252d3f;
    background-image: none;
    color: #f1f5f9;
    border: 1px solid rgba(255, 255, 255, 0.12);
    border-radius: 6px;
    padding: 2px 9px;
    font-size: 8.3pt;
    font-weight: 600;
    box-shadow: none;
}

.maxx-mini-action:hover {
    background-color: #323c52;
}
"#;

enum UiMsg {
    ApplyDone { seq: u64, ok: bool, err: String },
    StatusRefreshed(DspStatus),
    ServiceRestarted,
}

struct AppState {
    window: ApplicationWindow,
    cli_bin: Option<PathBuf>,
    current_mode: RefCell<String>,
    last_active_mode: RefCell<String>,
    preamp_db: Cell<f64>,
    dsp_status: RefCell<DspStatus>,
    updating: Cell<bool>,
    last_sig: Cell<(u64, u64)>,
    apply_seq: Arc<AtomicU64>,
    preamp_timer: RefCell<Option<glib::SourceId>>,
    tx: glib::Sender<UiMsg>,

    status_dot: Label,
    power_switch: Switch,
    profile_buttons: HashMap<&'static str, Button>,
    profile_icons: HashMap<&'static str, ProfileIcon>,
    preamp_scale: Scale,
    preamp_btn: Button,
    offline_bar: GtkBox,
    offline_lbl: Label,
    start_btn: Button,
}

impl AppState {
    fn sync_ui(&self) {
        self.updating.set(true);

        let cur_mode = self.current_mode.borrow().clone();
        let profile = profile_by_key(&cur_mode).unwrap_or(&PROFILES[0]);
        if !profile.is_bypass {
            *self.last_active_mode.borrow_mut() = profile.key.to_string();
        }

        for (&key, btn) in &self.profile_buttons {
            let ctx = btn.style_context();
            ctx.remove_class("active");
            ctx.remove_class("active-bypass");
            if let Some(icon) = self.profile_icons.get(key) {
                if key == profile.key {
                    if profile.is_bypass {
                        ctx.add_class("active-bypass");
                        icon.set_state(IconState::Bypass);
                    } else {
                        ctx.add_class("active");
                        icon.set_state(IconState::Active);
                    }
                } else {
                    icon.set_state(IconState::Idle);
                }
            }
        }

        let preamp = self.preamp_db.get();
        self.power_switch.set_active(!profile.is_bypass);
        self.preamp_scale.set_value(preamp);
        self.preamp_scale.set_sensitive(!profile.is_bypass);
        self.preamp_btn.set_sensitive(!profile.is_bypass);
        self.preamp_btn.set_label(&format_db(preamp));
        self.update_status_indicator();

        self.updating.set(false);
    }

    fn update_status_indicator(&self) {
        let ctx = self.status_dot.style_context();
        ctx.remove_class("maxx-dot-active");
        ctx.remove_class("maxx-dot-bypass");
        ctx.remove_class("maxx-dot-offline");

        let cur_mode = self.current_mode.borrow().clone();
        let st = self.dsp_status.borrow();

        if self.cli_bin.is_none() {
            ctx.add_class("maxx-dot-offline");
            self.status_dot
                .set_tooltip_text(Some("dell5323-audio-mode not installed"));
            self.show_offline("dell5323-audio-mode not found", false);
        } else if !st.pipewire_ok {
            ctx.add_class("maxx-dot-offline");
            self.status_dot
                .set_tooltip_text(Some("PipeWire DSP offline"));
            let msg = if st.error.is_empty() {
                "PipeWire DSP offline"
            } else {
                &st.error
            };
            self.show_offline(msg, true);
        } else if cur_mode == "off" {
            ctx.add_class("maxx-dot-bypass");
            self.status_dot.set_tooltip_text(Some("DSP bypassed"));
            self.offline_bar.hide();
        } else {
            ctx.add_class("maxx-dot-active");
            self.status_dot.set_tooltip_text(Some("PipeWire DSP active"));
            self.offline_bar.hide();
        }
    }

    fn show_offline(&self, text: &str, allow_start: bool) {
        self.offline_lbl.set_text(text);
        self.start_btn.set_visible(allow_start);
        self.offline_bar.show();
        self.offline_lbl.show();
        if allow_start {
            self.start_btn.show();
        }
    }

    fn apply_mode(&self, mode: &str) {
        if profile_by_key(mode).is_none() {
            return;
        }
        *self.current_mode.borrow_mut() = mode.to_string();
        self.sync_ui();

        let Some(cli) = self.cli_bin.clone() else {
            return;
        };

        let seq = self.apply_seq.fetch_add(1, Ordering::SeqCst) + 1;
        let mode_owned = mode.to_string();
        let tx = self.tx.clone();

        thread::spawn(move || {
            let result = Command::new(&cli)
                .args(["set", &mode_owned])
                .env("DELL5323_QUIET", "1")
                .output();
            let (ok, err) = match result {
                Ok(out) => (
                    out.status.success(),
                    String::from_utf8_lossy(&out.stderr).trim().to_string(),
                ),
                Err(e) => (false, e.to_string()),
            };
            let _ = tx.send(UiMsg::ApplyDone { seq, ok, err });
        });
    }

    fn apply_preamp(&self, db_val: f64) {
        let Some(cli) = self.cli_bin.clone() else {
            return;
        };

        let seq = self.apply_seq.fetch_add(1, Ordering::SeqCst) + 1;
        let db_str = format!("{:.2}", db_val);
        let tx = self.tx.clone();

        thread::spawn(move || {
            let result = Command::new(&cli)
                .args(["preamp", &db_str])
                .env("DELL5323_QUIET", "1")
                .output();
            let (ok, err) = match result {
                Ok(out) => (
                    out.status.success(),
                    String::from_utf8_lossy(&out.stderr).trim().to_string(),
                ),
                Err(e) => (false, e.to_string()),
            };
            let _ = tx.send(UiMsg::ApplyDone { seq, ok, err });
        });
    }

    fn set_preamp_immediate(&self, val: f64) {
        if let Some(id) = self.preamp_timer.borrow_mut().take() {
            id.remove();
        }
        let clamped = clamp_preamp_db(val);
        self.preamp_db.set(clamped);
        self.sync_ui();
        self.apply_preamp(clamped);
    }

    fn refresh_status(&self) {
        let Some(cli) = self.cli_bin.clone() else {
            self.update_status_indicator();
            return;
        };
        let tx = self.tx.clone();

        thread::spawn(move || {
            let fallback_mode = read_saved_mode();
            let fallback_preamp = read_saved_preamp();
            let st = match Command::new(&cli).arg("status").output() {
                Ok(out) => {
                    let stdout = String::from_utf8_lossy(&out.stdout);
                    parse_status_output(&stdout, &fallback_mode, fallback_preamp)
                }
                Err(e) => {
                    let mut st = DspStatus::initial(fallback_mode, fallback_preamp);
                    st.error = e.to_string();
                    st
                }
            };
            let _ = tx.send(UiMsg::StatusRefreshed(st));
        });
    }

    fn restart_service(&self) {
        if find_in_path("systemctl").is_none() {
            return;
        }
        self.start_btn.set_sensitive(false);
        let tx = self.tx.clone();

        thread::spawn(move || {
            let _ = Command::new("systemctl")
                .args(["--user", "restart", SERVICE_NAME])
                .output();
            let _ = tx.send(UiMsg::ServiceRestarted);
        });
    }

    fn reload_from_disk_and_refresh(&self) {
        *self.current_mode.borrow_mut() = read_saved_mode();
        self.preamp_db.set(read_saved_preamp());
        self.last_sig.set(state_mtime_signature());
        self.sync_ui();
        self.refresh_status();
    }
}

fn build_window(app: &Application) -> Rc<AppState> {
    let window = ApplicationWindow::builder()
        .application(app)
        .title(APP_TITLE)
        .default_width(364)
        .resizable(false)
        .window_position(WindowPosition::Center)
        .icon_name("dell5323-maxxaudio")
        .build();
    window.style_context().add_class("maxx-mini-window");

    // Minimal HeaderBar
    let hb = HeaderBar::new();
    hb.set_show_close_button(true);
    hb.set_decoration_layout(Some(":close"));
    hb.set_title(Some(APP_TITLE));
    hb.style_context().add_class("maxx-mini-header");

    let status_dot = Label::new(Some("●"));
    status_dot.set_valign(Align::Center);
    status_dot.set_tooltip_text(Some("Checking PipeWire DSP…"));
    status_dot.style_context().add_class("maxx-dot");
    status_dot.style_context().add_class("maxx-dot-offline");
    hb.pack_start(&status_dot);

    let power_switch = Switch::new();
    power_switch.set_valign(Align::Center);
    power_switch.set_tooltip_text(Some("Toggle MaxxAudio DSP on / off"));
    power_switch.style_context().add_class("maxx-mini-switch");
    hb.pack_end(&power_switch);

    window.set_titlebar(Some(&hb));

    let root = GtkBox::new(Orientation::Vertical, 10);
    root.style_context().add_class("maxx-mini-root");

    // 2x3 compact profile tiles
    let grid = Grid::new();
    grid.set_row_spacing(8);
    grid.set_column_spacing(8);
    grid.set_column_homogeneous(true);
    grid.set_row_homogeneous(true);

    let mut profile_buttons = HashMap::new();
    let mut profile_icons = HashMap::new();

    for (idx, profile) in PROFILES.iter().enumerate() {
        let btn = Button::new();
        btn.set_relief(ReliefStyle::None);
        btn.set_size_request(104, 64);
        btn.style_context().add_class("maxx-tile");
        btn.set_tooltip_text(Some(&format!("{} (Key {})", profile.name, profile.shortcut)));

        let vbox = GtkBox::new(Orientation::Vertical, 5);
        vbox.set_halign(Align::Center);
        vbox.set_valign(Align::Center);

        let icon = ProfileIcon::new(profile.key);
        vbox.pack_start(&icon.widget, false, false, 0);

        let lbl = Label::new(Some(profile.name));
        lbl.style_context().add_class("maxx-tile-label");
        vbox.pack_start(&lbl, false, false, 0);

        btn.add(&vbox);
        grid.attach(&btn, (idx % 3) as i32, (idx / 3) as i32, 1, 1);

        profile_buttons.insert(profile.key, btn);
        profile_icons.insert(profile.key, icon);
    }
    root.pack_start(&grid, false, false, 0);

    // Slim single-row Preamp bar
    let preamp_row = GtkBox::new(Orientation::Horizontal, 8);
    preamp_row.style_context().add_class("maxx-preamp-row");

    let preamp_lbl = Label::new(Some("Preamp"));
    preamp_lbl.style_context().add_class("maxx-muted");
    preamp_row.pack_start(&preamp_lbl, false, false, 0);

    let preamp_scale = Scale::with_range(Orientation::Horizontal, PREAMP_MIN_DB, PREAMP_MAX_DB, 0.5);
    preamp_scale.set_draw_value(false);
    preamp_scale.set_hexpand(true);
    preamp_scale.style_context().add_class("maxx-mini-scale");
    preamp_row.pack_start(&preamp_scale, true, true, 0);

    let preamp_btn = Button::with_label("0.0 dB");
    preamp_btn.set_relief(ReliefStyle::None);
    preamp_btn.set_tooltip_text(Some("Click to reset preamp to 0.0 dB"));
    preamp_btn.style_context().add_class("maxx-val-btn");
    preamp_row.pack_end(&preamp_btn, false, false, 0);

    root.pack_start(&preamp_row, false, false, 0);

    // Inline offline alert (hidden unless needed)
    let offline_bar = GtkBox::new(Orientation::Horizontal, 8);
    offline_bar.style_context().add_class("maxx-offline-bar");
    offline_bar.set_no_show_all(true);

    let offline_lbl = Label::new(Some("PipeWire DSP offline"));
    offline_lbl.set_xalign(0.0);
    offline_lbl.style_context().add_class("maxx-offline-text");
    offline_bar.pack_start(&offline_lbl, true, true, 0);

    let start_btn = Button::with_label("Start");
    start_btn.style_context().add_class("maxx-mini-action");
    offline_bar.pack_end(&start_btn, false, false, 0);

    root.pack_start(&offline_bar, false, false, 0);
    window.add(&root);

    let initial_mode = read_saved_mode();
    let initial_last = if initial_mode == "off" {
        "maxxsense".to_string()
    } else {
        initial_mode.clone()
    };
    let initial_preamp = read_saved_preamp();

    #[allow(deprecated)]
    let (tx, rx) = glib::MainContext::channel::<UiMsg>(glib::Priority::DEFAULT);

    let state = Rc::new(AppState {
        window: window.clone(),
        cli_bin: find_cli_binary(),
        current_mode: RefCell::new(initial_mode.clone()),
        last_active_mode: RefCell::new(initial_last),
        preamp_db: Cell::new(initial_preamp),
        dsp_status: RefCell::new(DspStatus::initial(initial_mode, initial_preamp)),
        updating: Cell::new(false),
        last_sig: Cell::new(state_mtime_signature()),
        apply_seq: Arc::new(AtomicU64::new(0)),
        preamp_timer: RefCell::new(None),
        tx,
        status_dot,
        power_switch: power_switch.clone(),
        profile_buttons,
        profile_icons,
        preamp_scale: preamp_scale.clone(),
        preamp_btn: preamp_btn.clone(),
        offline_bar,
        offline_lbl,
        start_btn: start_btn.clone(),
    });

    // Receive worker thread messages on the GTK main loop
    let st_rx = Rc::clone(&state);
    rx.attach(None, move |msg| {
        match msg {
            UiMsg::ApplyDone { seq, ok, err } => {
                if seq == st_rx.apply_seq.load(Ordering::SeqCst) {
                    {
                        let mut st = st_rx.dsp_status.borrow_mut();
                        st.pipewire_ok = ok;
                        st.error = if ok {
                            String::new()
                        } else if err.is_empty() {
                            "Could not update PipeWire DSP".to_string()
                        } else {
                            err
                        };
                    }
                    st_rx.update_status_indicator();
                }
            }
            UiMsg::StatusRefreshed(new_st) => {
                *st_rx.dsp_status.borrow_mut() = new_st;
                st_rx.update_status_indicator();
            }
            UiMsg::ServiceRestarted => {
                st_rx.start_btn.set_sensitive(true);
                let cur = st_rx.current_mode.borrow().clone();
                st_rx.apply_mode(&cur);
            }
        }
        glib::ControlFlow::Continue
    });

    // Connect profile tile clicks
    for (&key, btn) in &state.profile_buttons {
        let st = Rc::clone(&state);
        btn.connect_clicked(move |_| {
            st.apply_mode(key);
        });
    }

    // Connect DSP on/off switch
    {
        let st = Rc::clone(&state);
        power_switch.connect_active_notify(move |sw| {
            if st.updating.get() {
                return;
            }
            if sw.is_active() {
                let target = st.last_active_mode.borrow().clone();
                st.apply_mode(&target);
            } else {
                st.apply_mode("off");
            }
        });
    }

    // Connect Preamp slider (debounced 120ms) & reset button
    {
        let st = Rc::clone(&state);
        preamp_scale.connect_value_changed(move |sc| {
            if st.updating.get() {
                return;
            }
            let snapped = clamp_preamp_db((sc.value() * 2.0).round() / 2.0);
            st.preamp_db.set(snapped);
            st.preamp_btn.set_label(&format_db(snapped));

            if let Some(old_id) = st.preamp_timer.borrow_mut().take() {
                old_id.remove();
            }
            let st_commit = Rc::clone(&st);
            let id = glib::timeout_add_local_once(Duration::from_millis(120), move || {
                st_commit.preamp_timer.borrow_mut().take();
                st_commit.apply_preamp(st_commit.preamp_db.get());
            });
            *st.preamp_timer.borrow_mut() = Some(id);
        });
    }

    {
        let st = Rc::clone(&state);
        preamp_btn.connect_clicked(move |_| {
            st.set_preamp_immediate(0.0);
        });
    }

    {
        let st = Rc::clone(&state);
        start_btn.connect_clicked(move |_| {
            st.restart_service();
        });
    }

    // Keyboard shortcuts: 1-6 profiles, C cycle, R refresh, Esc / Ctrl+Q / Ctrl+W close
    {
        let st = Rc::clone(&state);
        window.connect_key_press_event(move |win, event| {
            let key = event.keyval();
            let mods = event.state();

            if key == gdk::keys::constants::Escape {
                win.close();
                return glib::Propagation::Stop;
            }

            if mods.contains(gdk::ModifierType::CONTROL_MASK)
                && matches!(
                    key,
                    gdk::keys::constants::q
                        | gdk::keys::constants::Q
                        | gdk::keys::constants::w
                        | gdk::keys::constants::W
                )
            {
                win.close();
                return glib::Propagation::Stop;
            }

            if mods.intersects(gdk::ModifierType::CONTROL_MASK | gdk::ModifierType::MOD1_MASK) {
                return glib::Propagation::Proceed;
            }

            let mode_opt = match key {
                gdk::keys::constants::_1 => Some("maxxsense"),
                gdk::keys::constants::_2 => Some("music"),
                gdk::keys::constants::_3 => Some("movies"),
                gdk::keys::constants::_4 => Some("voice"),
                gdk::keys::constants::_5 => Some("gaming"),
                gdk::keys::constants::_6 => Some("off"),
                _ => None,
            };
            if let Some(mode) = mode_opt {
                st.apply_mode(mode);
                return glib::Propagation::Stop;
            }
            if matches!(key, gdk::keys::constants::c | gdk::keys::constants::C) {
                let nxt = next_mode(&st.current_mode.borrow());
                st.apply_mode(nxt);
                return glib::Propagation::Stop;
            }
            if matches!(key, gdk::keys::constants::r | gdk::keys::constants::R) {
                st.refresh_status();
                return glib::Propagation::Stop;
            }
            glib::Propagation::Proceed
        });
    }

    // Lightweight 1.5s poll to sync external CLI changes
    let weak_st = Rc::downgrade(&state);
    glib::timeout_add_local(Duration::from_millis(1500), move || {
        let Some(st) = weak_st.upgrade() else {
            return glib::ControlFlow::Break;
        };
        let sig = state_mtime_signature();
        if sig != st.last_sig.get() {
            st.last_sig.set(sig);
            let disk_mode = read_saved_mode();
            let disk_preamp = read_saved_preamp();
            let mode_changed = *st.current_mode.borrow() != disk_mode;
            let preamp_changed = (st.preamp_db.get() - disk_preamp).abs() > 0.01;
            if mode_changed || preamp_changed {
                *st.current_mode.borrow_mut() = disk_mode;
                st.preamp_db.set(disk_preamp);
                st.sync_ui();
            }
        }
        glib::ControlFlow::Continue
    });

    state.sync_ui();
    window.show_all();
    state.refresh_status();
    state
}

pub fn run_gui(toggle_mode: bool) -> i32 {
    let app = Application::builder()
        .application_id(APP_ID)
        .flags(gio::ApplicationFlags::HANDLES_COMMAND_LINE)
        .build();

    let win_slot: Rc<RefCell<Option<Rc<AppState>>>> = Rc::new(RefCell::new(None));

    app.connect_startup(|_| {
        if let Some(settings) = Settings::default() {
            settings.set_gtk_application_prefer_dark_theme(true);
        }
        let provider = CssProvider::new();
        let _ = provider.load_from_data(APP_CSS.as_bytes());
        if let Some(screen) = gdk::Screen::default() {
            StyleContext::add_provider_for_screen(
                &screen,
                &provider,
                STYLE_PROVIDER_PRIORITY_APPLICATION,
            );
        }
    });

    {
        let win_slot = Rc::clone(&win_slot);
        app.connect_command_line(move |app, cmd_line| {
            let args = cmd_line.arguments();
            let want_toggle = args.iter().skip(1).any(|a| {
                let s = a.to_string_lossy();
                s == "--toggle" || s == "-t"
            });

            if want_toggle {
                if let Some(st) = win_slot.borrow_mut().take() {
                    if st.window.is_visible() {
                        st.window.close();
                        return 0;
                    }
                    *win_slot.borrow_mut() = Some(st);
                }
            }

            app.activate();
            0
        });
    }

    {
        let win_slot = Rc::clone(&win_slot);
        app.connect_activate(move |app| {
            let existing = win_slot.borrow().clone();
            if let Some(st) = existing {
                st.reload_from_disk_and_refresh();
                st.window.present();
                return;
            }

            let st = build_window(app);
            let slot_destroy = Rc::clone(&win_slot);
            st.window.connect_destroy(move |_| {
                *slot_destroy.borrow_mut() = None;
            });
            st.window.present();
            *win_slot.borrow_mut() = Some(st);
        });
    }

    let mut run_args = vec!["dell5323-maxxaudio-app".to_string()];
    if toggle_mode {
        run_args.push("--toggle".to_string());
    }
    app.run_with_args(&run_args).value()
}
