use crate::config::{
    configure_subprocess_env, find_cli_binary, find_in_path, next_mode, parse_status_output,
    profile_by_key, read_saved_mode, state_mtime_signature, DspStatus, APP_ID, APP_TITLE, PROFILES,
    SERVICE_NAME,
};
use crate::icons::{IconState, ProfileIcon};
use gtk::gdk;
use gtk::gio;
use gtk::glib;
use gtk::prelude::*;
use gtk::{
    Align, Application, ApplicationWindow, Box as GtkBox, Button, CssProvider, Grid, HeaderBar,
    Label, Orientation, ReliefStyle, Settings, StyleContext, WindowPosition,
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
    min-height: 36px;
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
    dsp_status: RefCell<DspStatus>,
    last_sig: Cell<u64>,
    apply_seq: Arc<AtomicU64>,
    tx: glib::Sender<UiMsg>,

    status_dot: Label,
    profile_buttons: HashMap<&'static str, Button>,
    profile_icons: HashMap<&'static str, ProfileIcon>,
    offline_bar: GtkBox,
    offline_lbl: Label,
    start_btn: Button,
}

impl AppState {
    fn sync_ui(&self) {
        let cur_mode = self.current_mode.borrow().clone();
        let profile = profile_by_key(&cur_mode).unwrap_or(&PROFILES[0]);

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

        self.update_status_indicator();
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
            let mut cmd = Command::new(&cli);
            configure_subprocess_env(&mut cmd);
            cmd.args(["set", &mode_owned]).env("DELL5323_QUIET", "1");

            let (ok, err) = match cmd.output() {
                Ok(out) => {
                    let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
                    let stdout = String::from_utf8_lossy(&out.stdout).trim().to_string();
                    let msg = if !stderr.is_empty() { stderr } else { stdout };
                    (out.status.success(), msg)
                }
                Err(e) => (false, e.to_string()),
            };
            let _ = tx.send(UiMsg::ApplyDone { seq, ok, err });
        });
    }

    fn refresh_status(&self) {
        let Some(cli) = self.cli_bin.clone() else {
            self.update_status_indicator();
            return;
        };
        let tx = self.tx.clone();

        thread::spawn(move || {
            let fallback_mode = read_saved_mode();
            let mut cmd = Command::new(&cli);
            configure_subprocess_env(&mut cmd);
            cmd.arg("status");

            let st = match cmd.output() {
                Ok(out) => {
                    let stdout = String::from_utf8_lossy(&out.stdout);
                    parse_status_output(&stdout, &fallback_mode)
                }
                Err(e) => {
                    let mut st = DspStatus::initial(fallback_mode);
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
            let mut cmd = Command::new("systemctl");
            configure_subprocess_env(&mut cmd);
            let _ = cmd.args(["--user", "restart", SERVICE_NAME]).output();
            let _ = tx.send(UiMsg::ServiceRestarted);
        });
    }

    fn reload_from_disk_and_refresh(&self) {
        *self.current_mode.borrow_mut() = read_saved_mode();
        self.last_sig.set(state_mtime_signature());
        self.sync_ui();
        self.refresh_status();
    }
}

fn build_window(app: &Application) -> Rc<AppState> {
    let window = ApplicationWindow::builder()
        .application(app)
        .title(APP_TITLE)
        .default_width(356)
        .resizable(false)
        .window_position(WindowPosition::Center)
        .icon_name("dell5323-maxxaudio")
        .build();
    window.style_context().add_class("maxx-mini-window");

    // Ultra-minimal HeaderBar: status dot + title + close button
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

    // Inline offline/error alert (hidden unless PipeWire DSP is offline or switch fails)
    let offline_bar = GtkBox::new(Orientation::Horizontal, 8);
    offline_bar.style_context().add_class("maxx-offline-bar");
    offline_bar.set_no_show_all(true);

    let offline_lbl = Label::new(Some("PipeWire DSP offline"));
    offline_lbl.set_xalign(0.0);
    offline_lbl.set_line_wrap(true);
    offline_lbl.style_context().add_class("maxx-offline-text");
    offline_bar.pack_start(&offline_lbl, true, true, 0);

    let start_btn = Button::with_label("Start");
    start_btn.style_context().add_class("maxx-mini-action");
    offline_bar.pack_end(&start_btn, false, false, 0);

    root.pack_start(&offline_bar, false, false, 0);
    window.add(&root);

    let initial_mode = read_saved_mode();

    #[allow(deprecated)]
    let (tx, rx) = glib::MainContext::channel::<UiMsg>(glib::Priority::DEFAULT);

    let state = Rc::new(AppState {
        window: window.clone(),
        cli_bin: find_cli_binary(),
        current_mode: RefCell::new(initial_mode.clone()),
        dsp_status: RefCell::new(DspStatus::initial(initial_mode)),
        last_sig: Cell::new(state_mtime_signature()),
        apply_seq: Arc::new(AtomicU64::new(0)),
        tx,
        status_dot,
        profile_buttons,
        profile_icons,
        offline_bar,
        offline_lbl,
        start_btn: start_btn.clone(),
    });

    // Receive worker thread messages on the GTK main loop
    let weak_rx = Rc::downgrade(&state);
    rx.attach(None, move |msg| {
        let Some(st_rx) = weak_rx.upgrade() else {
            return glib::ControlFlow::Break;
        };
        match msg {
            UiMsg::ApplyDone { seq, ok, err } => {
                if seq == st_rx.apply_seq.load(Ordering::SeqCst) {
                    st_rx.last_sig.set(state_mtime_signature());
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
                    if !ok {
                        *st_rx.current_mode.borrow_mut() = read_saved_mode();
                    }
                    st_rx.sync_ui();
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

    // Connect profile tile clicks (weak Rc prevents reference cycles)
    for (&key, btn) in &state.profile_buttons {
        let weak_st = Rc::downgrade(&state);
        btn.connect_clicked(move |_| {
            if let Some(st) = weak_st.upgrade() {
                st.apply_mode(key);
            }
        });
    }

    {
        let weak_st = Rc::downgrade(&state);
        start_btn.connect_clicked(move |_| {
            if let Some(st) = weak_st.upgrade() {
                st.restart_service();
            }
        });
    }

    // Keyboard shortcuts: 1-6 profiles, C cycle, R refresh, Esc / Ctrl+Q / Ctrl+W close
    {
        let weak_st = Rc::downgrade(&state);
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

            let Some(st) = weak_st.upgrade() else {
                return glib::Propagation::Proceed;
            };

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
            if *st.current_mode.borrow() != disk_mode {
                *st.current_mode.borrow_mut() = disk_mode;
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
