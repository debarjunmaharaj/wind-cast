//! Doing what was asked for.
use crate::app::{App, Tick};
use crate::jobs;
use crate::overlay::{grows_from, panel_owner, Slot};
use crate::state::*;
use crate::surface::{Poke, STEP};
use crate::views::topic;
use wind_cast_core::edit::TextBox;
use wind_cast_core::i18n::tr;
use wind_cast_core::removal::Remove;
use wind_cast_core::stash::StashKind;
use wind_cast_core::store::{OwnEvent, Todo};
use wind_cast_core::{quickadd, Rect};
use wind_cast_platform::{apps, audio, clipboard, media, net, notify, power, taskbar, tray, util, wallpaper, wins};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::RECT;

/// Where an action was started.
#[derive(Clone, Copy)]
pub struct At {
    pub monitor: isize,
    pub slot: Slot,
    pub from: Rect,
    pub x: f32,
    pub y: f32,
}

impl App {
    pub fn show_desktop(&mut self) {
        self.close(false);
        if !taskbar::toggle_desktop() {
            self.say(tr("Show desktop"), tr("That did not work"));
        }
    }
    /// Handle keypad/keyboard input for the built-in Quick Settings calculator.
    pub fn calc_key(&mut self, ch: char) {
        match ch {
            'C' => {
                self.st.calc_expr.clear();
                self.st.calc_result = "0".into();
            }
            '<' => {
                self.st.calc_expr.pop();
                self.calc_eval_live();
            }
            '=' => {
                if let Some(v) = wind_cast_core::calc::eval(&self.st.calc_expr, false) {
                    let out = wind_cast_core::calc::show(v);
                    self.st.calc_result = out.clone();
                    self.st.calc_expr = out;
                }
            }
            'c' => {
                let res = self.st.calc_result.clone();
                if self.copy(&res) {
                    self.say(tr("Copied"), &res);
                }
            }
            d if d.is_ascii_digit() || matches!(d, '.' | '+' | '-' | '*' | '/' | '(' | ')' | '%') => {
                if self.st.calc_expr.len() < 64 {
                    self.st.calc_expr.push(d);
                    self.calc_eval_live();
                }
            }
            _ => {}
        }
        self.dirty |= topic::VIEW;
    }
    fn calc_eval_live(&mut self) {
        let e = self.st.calc_expr.trim();
        if e.is_empty() {
            self.st.calc_result = "0".into();
        } else if let Some(v) = wind_cast_core::calc::eval(e, false) {
            self.st.calc_result = wind_cast_core::calc::show(v);
        } else if e.parse::<f64>().is_ok() {
            self.st.calc_result = e.to_string();
        }
    }
    pub fn act(&mut self, a: Act, at: At) {
        // A menu is gone once something was chosen from it.
        if at.slot == Slot::Menu {
            self.close_menu();
        }
        match a {
            Act::None | Act::Slide(_) => {}
            Act::Open(What::Menu(m)) => {
                // A menu of the bar has nothing to do with the panel that is open next to it.
                if matches!(at.slot, Slot::Bar(i) if self.panel().is_some_and(|p| grows_from(&self.st, p) != Some(i))) {
                    self.close(false);
                }
                self.open_menu(What::Menu(m), at.monitor, at.x, at.y)
            }
            // It must not take the keyboard from whatever the screenshot is for.
            Act::Open(What::Shot) => self.open_soft(What::Shot, at.monitor, at.from),
            Act::Open(w) => {
                let from = matches!(w, What::Windows(_)).then_some(at.from);
                self.open(w, Some(at.monitor), from)
            }
            Act::Toggle(w) => {
                if self.is_open(&w, at.monitor) && !self.soft {
                    self.close(true)
                } else {
                    let from = (self.st.cfg.bar.floating_panels && panel_owner(&w).is_some() || matches!(w, What::Widget(wind_cast_core::config::Island::Apps))).then_some(at.from);
                    self.open(w, Some(at.monitor), from)
                }
            }
            Act::Close => self.close(true),

            Act::App(id) => self.app(&id, at.monitor),
            Act::Windows(id) => self.open(What::Windows(id), Some(at.monitor), Some(at.from)),
            Act::Launch(id) => self.launch(id, false),
            Act::Admin(id) => self.launch(id, true),
            Act::NewWindow(id) => self.launch(id, false),
            Act::Pin(id) => {
                let mut v = self.st.pins().to_vec();
                if !v.contains(&id) {
                    v.push(id);
                }
                self.set(|c| c.bar.pins = Some(v));
            }
            Act::Unpin(id) => {
                let mut v = self.st.pins().to_vec();
                v.retain(|p| *p != id);
                self.set(|c| c.bar.pins = Some(v));
            }
            Act::StartPin(id, on) => {
                let mut v = crate::views::start::pinned(&self.st);
                v.retain(|p| *p != id);
                if on {
                    v.push(id);
                }
                self.set(|c| c.bar.start_pins = Some(v));
            }
            Act::Uninstall(id) => {
                self.expect();
                self.close(false);
                if let Some(a) = self.st.app(&id).cloned() {
                    if matches!(a.remove, Remove::Package(_)) {
                        self.say(&tr("Uninstalling {}").replace("{}", &a.name), "");
                    }
                    jobs::uninstall(&self.link, a);
                }
            }
            Act::HideApp(id) => self.set(|c| c.bar.hidden_apps.push(id)),
            Act::ChooseIcon(id) => {
                self.close(false);
                jobs::choose_icon(&self.link, id);
            }
            Act::ResetIcon(id) => self.set(|c| {
                c.bar.icons.remove(&id);
            }),
            Act::CloseApp(id) => {
                for h in self.windows_of(&id, at.monitor) {
                    wins::close(h);
                }
            }
            Act::EndTask(id) => {
                let mut pids: Vec<u32> = self.st.wins.iter().filter(|w| self.st.owner.get(&w.hwnd) == Some(&id)).map(|w| w.pid).collect();
                pids.sort_unstable();
                pids.dedup();
                let failed = pids.into_iter().filter(|p| !wins::end_task(*p)).count();
                if failed > 0 {
                    self.say(tr("Windows did not allow it"), &self.st.app_name(&id));
                }
            }
            Act::EndProcess(pid) => {
                if !wins::end_task(pid) {
                    self.say(tr("Windows did not allow it"), "");
                }
            }
            Act::Window(h) => {
                self.close(false);
                wins::activate(h);
            }
            Act::ShowDesktop => self.show_desktop(),
            Act::CloseWindow(h) => {
                wins::close(h);
                self.st.wins.retain(|x| x.hwnd != h);
                self.st.switch.retain(|x| *x != h);
                self.switch_all.retain(|x| *x != h);
                self.st.selected = self.st.selected.min(self.st.switch.len().saturating_sub(1));
                self.dirty |= topic::ALL;
                self.after(Tick::Windows, 200);
            }

            Act::Media(c) => {
                if c == media::Cmd::Toggle {
                    // Do not wait for the player to answer.
                    if let Some(t) = &mut self.st.track {
                        (t.position, t.at, t.playing) = (t.now(), Instant::now(), !t.playing);
                        self.dirty |= topic::MEDIA;
                    }
                }
                let _ = self.to.media.send(c);
            }
            Act::Timer(s) => self.timer(s, false),
            Act::Focus => self.timer(self.st.cfg.home.focus_minutes * 60, true),
            Act::TimerPause => {
                if let Some(t) = &mut self.st.timer {
                    match t.paused.take() {
                        Some(left) => t.ends = Instant::now() + left,
                        None => t.paused = Some(t.left()),
                    }
                }
                self.cancel(Tick::Second);
                self.dirty |= topic::TIMER;
            }
            Act::TimerStop => {
                self.st.timer = None;
                self.cancel(Tick::Second);
                self.dirty |= topic::TIMER;
            }

            Act::Tab(t) => {
                self.set_field(None);
                self.st.tab = t;
                self.dirty |= topic::VIEW;
            }
            Act::Paste(id) => self.paste(id),
            Act::StashCopy(id) => self.copy_item(id),
            Act::Sort(s) => self.sort_clips(s),
            Act::Edit(p) => self.draw_on(p),
            Act::StashPin(id) => {
                if let Some(i) = self.st.stash.items.iter_mut().find(|i| i.id == id) {
                    i.pinned ^= true;
                }
                self.forget_pictures(vec![]);
            }
            Act::StashDelete(id) => {
                let gone = self.st.stash.remove(id);
                self.forget_pictures(gone);
            }
            Act::StashClear => {
                let gone = self.st.stash.clear();
                self.forget_pictures(gone);
            }
            Act::TodoDone(i) => {
                if let Some(t) = self.st.todos.get_mut(i) {
                    t.done ^= true;
                }
                self.todos_changed();
            }
            Act::TodoDelete(i) => {
                if i < self.st.todos.len() {
                    self.st.todos.remove(i);
                }
                self.todos_changed();
            }
            Act::Agent(id) => {
                if self.st.toast.as_ref().is_some_and(|t| t.to == To::Thread(id.clone())) {
                    self.st.toast = None;
                    self.dirty |= topic::NOTES;
                }
                if let Some(link) = wind_cast_platform::agents::root().and_then(|r| wind_cast_platform::agents::link(&r, &id)) {
                    self.act(Act::Url(link), at);
                }
            }
            Act::NoteOpen(id) => {
                let note = self.st.notes.iter().find(|n| n.id == id).or(self.st.toast.as_ref().map(|t| &t.note)).cloned();
                self.dismiss(id);
                match note {
                    Some(notify::Note { link: Some(l), .. }) => self.act(Act::Url(l), at),
                    Some(n) if !n.aumid.is_empty() => self.show(&self.st.sender(&n)),
                    _ => {}
                }
            }
            Act::NoteDismiss(id) => self.dismiss(id),
            Act::NotesClear => {
                self.to.notes(notify::Cmd::Clear);
                self.st.notes.clear();
                self.st.toast = None;
                self.dirty |= topic::NOTES;
            }
            Act::CopyCode => {
                if let Some(c) = self.st.code.clone() {
                    if self.copy(&c.digits) {
                        self.st.code = Some(Code { copied: true, until: Instant::now() + Duration::from_millis(1800), ..c });
                        self.dirty |= topic::PILL;
                    }
                }
            }

            Act::Day(d) => {
                self.st.day = d;
                self.dirty |= topic::VIEW;
            }
            Act::Month => {
                self.st.month ^= true;
                self.dirty |= topic::VIEW;
            }
            Act::EventDelete(i) => {
                if i < self.st.own.len() {
                    self.st.own.remove(i);
                }
                self.events_changed();
            }
            Act::Field(f) => self.set_field(Some(f)),
            Act::Submit(f) => self.submit(f),
            Act::Result(i) => {
                if let Some(h) = self.st.results.get(i).cloned() {
                    self.act(h.act, at);
                }
            }

            Act::Session(s) => {
                self.close(false);
                self.save();
                match s {
                    Session::Lock => util::session::lock(),
                    Session::Sleep => util::session::sleep(),
                    Session::SignOut => util::session::sign_out(),
                    Session::Restart => util::session::restart(),
                    Session::ShutDown => util::session::shut_down(),
                }
            }

            Act::Wifi(on) => {
                self.st.net.wifi = Some(on);
                let _ = self.to.net.send(net::Cmd::WifiPower(on));
                if on {
                    self.after(Tick::Rescan, 0);
                }
                self.dirty |= topic::NET;
            }
            Act::RefreshWifi => self.after(Tick::Rescan, 0),
            Act::Bluetooth(on) => {
                self.st.net.bluetooth = Some(on);
                let _ = self.to.net.send(net::Cmd::BluetoothPower(on));
                self.dirty |= topic::NET;
            }
            Act::Connect(ssid, ask) => {
                if ask {
                    self.st.drafts.insert(Field::WifiPassword, TextBox::default());
                    self.st.wifi_ask = Some(ssid);
                    self.set_field(Some(Field::WifiPassword));
                    self.dirty |= topic::VIEW;
                } else {
                    self.st.wifi_ask = None;
                    let _ = self.to.net.send(net::Cmd::Connect(ssid, None));
                }
            }
            Act::Disconnect => {
                let _ = self.to.net.send(net::Cmd::Disconnect);
            }
            Act::Output(id) => {
                self.st.sound.device.clone_from(&id);
                let _ = self.to.audio.send(audio::Cmd::Device(id));
                self.dirty |= topic::SOUND;
            }
            Act::Mixer => {
                self.st.mixer ^= true;
                let _ = self.to.audio.send(audio::Cmd::Watch(self.st.mixer));
                self.dirty |= topic::SOUND;
            }
            Act::Mute => {
                self.st.sound.muted ^= true;
                let _ = self.to.audio.send(audio::Cmd::ToggleMute);
                self.dirty |= topic::SOUND;
            }
            Act::MuteApp(exe, on) => {
                for s in self.st.sound.sessions.iter_mut().filter(|s| s.exe == exe) {
                    s.muted = on;
                }
                let _ = self.to.audio.send(audio::Cmd::SessionMute(exe, on));
                self.dirty |= topic::SOUND;
            }
            Act::Mode(m) => {
                self.st.mode = Some(m);
                let _ = self.to.power.send(power::Pick::Mode(m));
                self.dirty |= topic::POWER;
            }
            Act::Plan(id) => {
                self.st.plans.iter_mut().for_each(|p| p.active = p.id == id);
                let _ = self.to.power.send(power::Pick::Plan(id));
                self.dirty |= topic::POWER;
            }

            Act::Tray(i) => {
                let again = self.tray_click.take().is_some_and(|(k, t)| k == i && t.elapsed() < tray::double_click_time());
                if !again {
                    self.tray_click = Some((i, Instant::now()));
                    self.later(Tick::TrayClick, tray::double_click_time().as_millis() as u64);
                }
                self.tray_icon(i, at, if again { tray::Click::Double } else { tray::Click::Left });
            }
            Act::TrayMenu(i) => self.tray_icon(i, at, tray::Click::Right),

            Act::Wallpaper(p) => util::thread("set wallpaper", move || {
                wallpaper::set(&p);
            }),
            Act::ScreenDay(d) => {
                self.st.screen_day = d.clamp(-59, 0);
                self.dirty |= topic::VIEW | topic::SCREEN;
            }
            Act::Url(u) => {
                self.expect();
                self.close(false);
                let shot = u.starts_with("ms-screenclip:");
                util::thread("open", move || {
                    if shot {
                        // Our own panel should not be in the picture.
                        std::thread::sleep(Duration::from_millis(350));
                    }
                    util::open(&u);
                });
            }
            Act::Reveal(p) => {
                self.expect();
                self.close(false);
                util::thread("open", move || util::reveal(&p));
            }
            Act::Copy(t) => {
                if self.copy(&t) {
                    self.close(true);
                    self.say(tr("Copied"), &t);
                }
            }
            Act::Town(t) => {
                self.st.drafts.insert(Field::Town, TextBox::default());
                self.set_field(None);
                self.set(|c| c.weather.town = Some(t));
            }
            Act::Set(f) => self.set(|c| f(c)),
            Act::SetSkin(f) => {
                f(&mut self.st.skins);
                self.st.skins.repair();
                self.unsaved.skins = true;
                self.dirty |= topic::SKINS | topic::VIEW;
                self.after(Tick::Save, 400);
            }
            Act::SkinEdit(on) => {
                self.st.skin_edit = on;
                for d in &mut self.desktop {
                    d.guides = (None, None);
                }
                self.dirty |= topic::SKINS | topic::VIEW;
                if on {
                    self.close(false);
                }
            }
            Act::EditSkins => {
                let p = crate::app::file("skins.toml");
                if !p.exists() {
                    let _ = self.st.skins.save(&p);
                }
                let path = p.to_string_lossy().into_owned();
                self.close(false);
                util::thread("open", move || {
                    if !util::edit(&path) {
                        util::open(&path);
                    }
                });
            }
            Act::ReloadSkins => {
                self.st.skins = wind_cast_core::skins::SkinsConfig::load(&crate::app::file("skins.toml"));
                self.dirty |= topic::SKINS | topic::VIEW;
            }
            Act::ImportRainmeter => {
                self.close(false);
                jobs::import_rainmeter(&self.link);
            }
            Act::ToggleImportedSkin(idx) => {
                if let Some(s) = self.st.skins.imported.get_mut(idx) {
                    s.enabled ^= true;
                    self.unsaved.skins = true;
                    self.dirty |= topic::SKINS | topic::VIEW;
                    self.after(Tick::Save, 400);
                }
            }
            Act::RemoveImportedSkin(idx) => {
                if idx < self.st.skins.imported.len() {
                    self.st.skins.imported.remove(idx);
                    self.unsaved.skins = true;
                    self.dirty |= topic::SKINS | topic::VIEW;
                    self.after(Tick::Save, 400);
                }
            }
            Act::ToggleRecord => {
                if let Some(rec) = self.recorder.take() {
                    let path = rec.stop();
                    self.st.recording = None;
                    self.st.rec_audio = false;
                    let full = path.to_string_lossy().into_owned();
                    if !full.is_empty() {
                        self.st.last_recording = Some(full);
                    }
                    self.dirty |= topic::PILL | topic::VIEW;
                    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                    self.say(tr("Recording saved"), &format!("{name} · ready in Studio"));
                    let folder = path.parent().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default();
                    if !folder.is_empty() {
                        util::thread("open-rec", move || {
                            let _ = util::open(&folder);
                        });
                    }
                } else {
                    let m = self.screens.iter().find(|s| s.m.id == at.monitor).or(self.screens.first()).map(|s| s.m.clone());
                    if let Some(m) = m {
                        let d = wind_cast_core::date::Date::of(self.st.now);
                        let mins = wind_cast_core::date::minutes(self.st.now);
                        let secs = self.st.now.rem_euclid(60);
                        let stamp = format!("{:04}{:02}{:02}-{:02}{:02}{:02}", d.y, d.m, d.d, mins / 60, mins % 60, secs);
                        self.close(false);
                        match wind_cast_platform::record::Recorder::start(&self.st.cfg.recording, m.x, m.y, m.w, m.h, &stamp) {
                            Ok(rec) => {
                                self.st.recording = Some(rec.started);
                                self.st.rec_audio = rec.has_audio;
                                self.recorder = Some(rec);
                                self.dirty |= topic::PILL | topic::VIEW;
                                self.after(Tick::Second, 1000);
                            }
                            Err(e) => self.say(tr("Recording failed"), &e),
                        }
                    }
                }
            }
            Act::PickRecordDir => jobs::pick_record_dir(&self.link),
            Act::OpenRecordDir => {
                let dir = wind_cast_platform::record::output_dir(&self.st.cfg.recording);
                let _ = std::fs::create_dir_all(&dir);
                let path = dir.to_string_lossy().into_owned();
                util::thread("open-rec", move || {
                    let _ = util::open(&path);
                });
            }
            Act::PickFfmpeg => jobs::pick_ffmpeg(&self.link),
            Act::CalcKey(ch) => self.calc_key(ch),
            Act::LaunchStudio => {
                let beside = std::env::current_exe().ok().and_then(|p| p.parent().map(|d| d.join("wind-cast-studio.exe"))).filter(|p| p.is_file());
                if let Some(exe) = beside {
                    self.close(false);
                    let last = self.st.last_recording.clone();
                    util::thread("launch-studio", move || {
                        let mut cmd = std::process::Command::new(exe);
                        if let Some(p) = last.filter(|s| std::path::Path::new(s).is_file()) {
                            cmd.args(["--open", &p]);
                        }
                        let _ = cmd.spawn();
                    });
                } else {
                    self.open(What::Studio, Some(at.monitor), None);
                }
            }
            Act::StudioAddVideo => {
                let owners = self.studio_owners(at.monitor);
                jobs::pick_studio_video(&self.link, self.st.cfg.recording.ffmpeg_path.clone(), owners);
            }
            Act::StudioAddAudio => {
                let owners = self.studio_owners(at.monitor);
                jobs::pick_studio_audio(&self.link, owners);
            }
            Act::StudioAddLastRec => {
                if let Some(p) = self.st.last_recording.clone() {
                    jobs::load_studio_clip(&self.link, self.st.cfg.recording.ffmpeg_path.clone(), p);
                }
            }
            Act::StudioImportSrt => {
                let owners = self.studio_owners(at.monitor);
                jobs::pick_studio_srt(&self.link, owners);
            }
            Act::StudioExportSrt => {
                let srt = self.st.studio.export_srt();
                if srt.is_empty() {
                    self.st.studio.status = "No captions to export".into();
                } else {
                    let dir = wind_cast_platform::record::output_dir(&self.st.cfg.recording);
                    let _ = std::fs::create_dir_all(&dir);
                    let path = dir.join("wind-cast-captions.srt");
                    match std::fs::write(&path, srt) {
                        Ok(()) => self.st.studio.status = format!("Saved {}", path.file_name().unwrap().to_string_lossy()),
                        Err(e) => self.st.studio.status = format!("SRT save failed: {e}"),
                    }
                }
                self.dirty |= topic::VIEW;
            }
            Act::StudioLibraryAdd(i) => {
                self.st.studio.add_from_library(i);
                self.refresh_studio_frame();
                self.dirty |= topic::VIEW;
            }
            Act::StudioRemoveAudio(i) => {
                if i < self.st.studio.audio_tracks.len() {
                    self.st.studio.push_undo();
                    self.st.studio.audio_tracks.remove(i);
                    self.st.studio.selected_audio = if self.st.studio.audio_tracks.is_empty() { None } else { Some(0) };
                    self.st.studio.status = "Audio track removed".into();
                    self.dirty |= topic::VIEW;
                }
            }
            Act::StudioSelectAudio(i) => {
                if i < self.st.studio.audio_tracks.len() {
                    self.st.studio.selected_audio = Some(i);
                    self.dirty |= topic::VIEW;
                }
            }
            Act::StudioClearAudio => {
                self.st.studio.push_undo();
                self.st.studio.audio_tracks.clear();
                self.st.studio.selected_audio = None;
                self.st.studio.status = "Background audio removed".into();
                self.dirty |= topic::VIEW;
            }
            Act::StudioSelect(i) => {
                if i < self.st.studio.clips.len() {
                    self.stop_studio_play();
                    self.st.studio.selected = Some(i);
                    self.st.studio.playhead = self.st.studio.clips[i].timeline_pos;
                    self.refresh_studio_frame();
                    self.dirty |= topic::VIEW;
                }
            }
            Act::StudioScrub(sec) => {
                let was_playing = self.st.studio.playing;
                self.stop_studio_play();
                let s = self.st.studio.snap_time(sec, None);
                self.st.studio.playhead = s;
                self.st.studio.clamp_playhead();
                if was_playing {
                    self.start_studio_play();
                } else {
                    self.refresh_studio_frame();
                }
                self.dirty |= topic::VIEW;
            }
            Act::StudioPlayPause => {
                if self.st.studio.playing {
                    self.stop_studio_play();
                } else if self.st.studio.total_duration() > 0.1 {
                    if self.st.studio.playhead >= self.st.studio.total_duration() - 0.1 {
                        self.st.studio.playhead = 0.0;
                    }
                    self.start_studio_play();
                }
                self.dirty |= topic::VIEW;
            }
            Act::StudioPlayExternal(fs) => {
                self.stop_studio_play();
                if let Some((idx, src_t)) = self.st.studio.clip_at(self.st.studio.playhead).or_else(|| self.st.studio.selected.map(|i| (i, self.st.studio.clips[i].start_sec))) {
                    if let Some(c) = self.st.studio.clips.get(idx) {
                        if let Err(e) = wind_cast_platform::editor::play_ffplay(&self.st.cfg.recording.ffmpeg_path, &c.path, src_t, fs) {
                            self.st.studio.status = e;
                            self.dirty |= topic::VIEW;
                        }
                    }
                }
            }
            Act::StudioSplit => {
                self.st.studio.split_at_playhead();
                self.refresh_studio_frame();
                self.dirty |= topic::VIEW;
            }
            Act::StudioTrimStart(d) => {
                if let Some(i) = self.st.studio.selected {
                    self.st.studio.push_undo();
                    self.st.studio.trim_start_by(i, d);
                    self.refresh_studio_frame();
                    self.dirty |= topic::VIEW;
                }
            }
            Act::StudioTrimEnd(d) => {
                if let Some(i) = self.st.studio.selected {
                    self.st.studio.push_undo();
                    self.st.studio.trim_end_by(i, d);
                    self.refresh_studio_frame();
                    self.dirty |= topic::VIEW;
                }
            }
            Act::StudioSpeed => {
                self.st.studio.cycle_speed();
                self.dirty |= topic::VIEW;
            }
            Act::StudioFreeze => {
                self.st.studio.toggle_freeze();
                self.dirty |= topic::VIEW;
            }
            Act::StudioRotate => {
                self.st.studio.rotate_selected();
                self.sync_studio_preview();
                self.dirty |= topic::VIEW;
            }
            Act::StudioFlip => {
                self.st.studio.toggle_flip();
                self.sync_studio_preview();
                self.dirty |= topic::VIEW;
            }
            Act::StudioMute => {
                self.st.studio.toggle_mute();
                self.sync_studio_preview();
                self.dirty |= topic::VIEW;
            }
            Act::StudioDenoise => {
                if let Some(c) = self.st.studio.selected.and_then(|i| self.st.studio.clips.get_mut(i)) {
                    c.denoise ^= true;
                    self.dirty |= topic::VIEW;
                }
            }
            Act::StudioStabilize => {
                if let Some(c) = self.st.studio.selected.and_then(|i| self.st.studio.clips.get_mut(i)) {
                    c.stabilize ^= true;
                    self.dirty |= topic::VIEW;
                }
            }
            Act::StudioToggleLayer => {
                self.st.studio.toggle_layer();
                self.dirty |= topic::VIEW;
            }
            Act::StudioTogglePip => {
                if let Some(c) = self.st.studio.selected.and_then(|i| self.st.studio.clips.get_mut(i)) {
                    c.pip = if c.pip.is_some() { None } else { Some((0.64, 0.06, 0.30)) };
                    if c.pip.is_some() {
                        c.track = 1;
                    }
                    self.dirty |= topic::VIEW;
                }
            }
            Act::StudioChromaToggle => {
                if let Some(c) = self.st.studio.selected.and_then(|i| self.st.studio.clips.get_mut(i)) {
                    c.chroma.enabled ^= true;
                    self.dirty |= topic::VIEW;
                }
            }
            Act::StudioChromaColor(hex) => {
                if let Some(c) = self.st.studio.selected.and_then(|i| self.st.studio.clips.get_mut(i)) {
                    c.chroma.hex = hex;
                    c.chroma.enabled = true;
                    self.dirty |= topic::VIEW;
                }
            }
            Act::StudioMask(m) => {
                if let Some(c) = self.st.studio.selected.and_then(|i| self.st.studio.clips.get_mut(i)) {
                    c.mask = m;
                    self.dirty |= topic::VIEW;
                }
            }
            Act::StudioEffect(fx) => {
                if let Some(c) = self.st.studio.selected.and_then(|i| self.st.studio.clips.get_mut(i)) {
                    c.effect = fx;
                    self.sync_studio_preview();
                    self.dirty |= topic::VIEW;
                }
            }
            Act::StudioTransition(tr_) => {
                if let Some(c) = self.st.studio.selected.and_then(|i| self.st.studio.clips.get_mut(i)) {
                    c.transition = tr_;
                    self.dirty |= topic::VIEW;
                }
            }
            Act::StudioAudioFx(fx) => {
                if let Some(c) = self.st.studio.selected.and_then(|i| self.st.studio.clips.get_mut(i)) {
                    c.audio_fx = fx;
                    self.dirty |= topic::VIEW;
                }
            }
            Act::StudioColorReset => {
                if let Some(c) = self.st.studio.selected.and_then(|i| self.st.studio.clips.get_mut(i)) {
                    c.color = wind_cast_core::editor::ColorGrading::default();
                    self.sync_studio_preview();
                    self.dirty |= topic::VIEW;
                }
            }
            Act::StudioKeyframeAdd => {
                self.st.studio.add_keyframe_at_playhead();
                self.dirty |= topic::VIEW;
            }
            Act::StudioKeyframeClear => {
                if let Some(c) = self.st.studio.selected.and_then(|i| self.st.studio.clips.get_mut(i)) {
                    c.keyframes.clear();
                    self.st.studio.status = "Cleared keyframes".into();
                    self.dirty |= topic::VIEW;
                }
            }
            Act::StudioAddText(is_cap) => {
                let txt = self.st.draft(Field::StudioText).to_string();
                self.st.studio.add_text(txt, is_cap);
                self.st.drafts.insert(Field::StudioText, TextBox::default());
                self.dirty |= topic::VIEW | topic::EDIT;
            }
            Act::StudioDeleteText(i) => {
                if i < self.st.studio.texts.len() {
                    self.st.studio.push_undo();
                    self.st.studio.texts.remove(i);
                    self.dirty |= topic::VIEW;
                }
            }
            Act::StudioTextBoxToggle(i) => {
                if let Some(t) = self.st.studio.texts.get_mut(i) {
                    t.bg_box ^= true;
                    self.dirty |= topic::VIEW;
                }
            }
            Act::StudioMarkerAdd => {
                self.st.studio.add_marker(String::new());
                self.dirty |= topic::VIEW;
            }
            Act::StudioMarkerJump(fwd) => {
                self.st.studio.jump_marker(fwd);
                self.refresh_studio_frame();
                self.dirty |= topic::VIEW;
            }
            Act::StudioEditMode(m) => {
                self.st.studio.edit_mode = m;
                self.dirty |= topic::VIEW;
            }
            Act::StudioSnapToggle => {
                self.st.studio.snap ^= true;
                self.st.studio.snap_guide = None;
                self.dirty |= topic::VIEW;
            }
            Act::StudioZoom(factor) => {
                self.st.studio.zoom = (self.st.studio.zoom * factor).clamp(0.5, 8.0);
                self.dirty |= topic::VIEW;
            }
            Act::StudioPreset(p) => {
                self.st.studio.preset = p;
                self.dirty |= topic::VIEW;
            }
            Act::StudioTab(t) => {
                self.st.studio.tab = t;
                self.dirty |= topic::VIEW;
            }
            Act::StudioFullscreenToggle => {
                self.st.studio.fullscreen ^= true;
                self.dirty |= topic::VIEW;
            }
            Act::StudioUndo => {
                self.st.studio.undo();
                self.refresh_studio_frame();
                self.dirty |= topic::VIEW;
            }
            Act::StudioRedo => {
                self.st.studio.redo();
                self.refresh_studio_frame();
                self.dirty |= topic::VIEW;
            }
            Act::StudioCopy => {
                self.st.studio.copy_selected();
                self.dirty |= topic::VIEW;
            }
            Act::StudioPaste => {
                self.st.studio.paste_at_playhead();
                self.dirty |= topic::VIEW;
            }
            Act::StudioDuplicate => {
                self.st.studio.duplicate_selected();
                self.dirty |= topic::VIEW;
            }
            Act::StudioMove(delta) => {
                self.st.studio.move_selected(delta);
                self.dirty |= topic::VIEW;
            }
            Act::StudioDelete(ripple) => {
                self.st.studio.delete_selected(ripple);
                self.refresh_studio_frame();
                self.dirty |= topic::VIEW;
            }
            Act::StudioFormat(fmt) => {
                self.st.studio.format = fmt;
                self.dirty |= topic::VIEW;
            }
            Act::StudioExport => {
                if !self.st.studio.exporting && !self.st.studio.clips.is_empty() {
                    let dir = wind_cast_platform::record::output_dir(&self.st.cfg.recording);
                    let d = wind_cast_core::date::Date::of(self.st.now);
                    let mins = wind_cast_core::date::minutes(self.st.now);
                    let secs = self.st.now.rem_euclid(60);
                    let ext = match self.st.studio.format {
                        wind_cast_core::config::RecordFormat::Mp4 => "mp4",
                        wind_cast_core::config::RecordFormat::Mkv => "mkv",
                        wind_cast_core::config::RecordFormat::Webm => "webm",
                    };
                    let out = dir.join(format!("wind-cast-edit-{:04}{:02}{:02}-{:02}{:02}{:02}.{ext}", d.y, d.m, d.d, mins / 60, mins % 60, secs));
                    self.st.studio.exporting = true;
                    self.st.studio.status = "Exporting with ffmpeg…".into();
                    self.dirty |= topic::VIEW;
                    jobs::export_studio(&self.link, self.st.cfg.recording.ffmpeg_path.clone(), self.st.studio.clone(), out.to_string_lossy().into_owned());
                }
            }
            Act::StudioOpenOutput => {
                if let Some(p) = self.st.studio.last_output.clone() {
                    util::thread("open-edit", move || {
                        util::reveal(&p);
                    });
                }
            }
            Act::EmojiTab(t) => {
                self.st.emoji_tab = t.min(1);
                self.dirty |= topic::VIEW;
            }
            Act::ResetSkins => {
                self.st.skins = wind_cast_core::skins::SkinsConfig::default();
                self.st.skin_edit = false;
                self.unsaved.skins = true;
                self.dirty |= topic::SKINS | topic::VIEW;
                self.after(Tick::Save, 400);
            }
            Act::Autostart(on) => {
                if let Err(e) = crate::install::set_autostart(on) {
                    self.say(tr("That did not work"), &e.message());
                }
                self.st.autostart = crate::install::autostart();
                self.dirty |= topic::VIEW;
            }
            Act::Claude(to) => {
                let done = if to == Claude::Code { crate::install::claude_setup() } else { crate::install::claude_undo() };
                match &done {
                    Ok(()) if to == Claude::Code => self.say("Claude Code", tr("Connected. The limits appear after its next answer.")),
                    Ok(()) => {}
                    Err(e) => self.say(tr("That did not work"), e),
                }
                if done.is_ok() || to == Claude::Off {
                    self.set(|c| c.ai.claude = to != Claude::Off);
                }
                self.after(Tick::Limits, 0);
                self.st.claude_ready = crate::install::claude_ready();
                self.dirty |= topic::VIEW | topic::LIMITS;
            }
            Act::LookForUpdate => self.look_for_update(),
            Act::Update => {
                if let (Some(r), false) = (self.st.update.newer().cloned(), self.st.update.busy()) {
                    self.st.update.stage = Stage::Fetching(0.0);
                    self.dirty |= topic::UPDATE;
                    crate::update::fetch(&self.link, r, self.run.trial);
                }
            }
            Act::ColorPicker => {
                self.close(false);
                crate::pick::colour(&self.link);
            }
            Act::Quit => self.quit(),
            Act::RestartExplorer => util::thread("explorer", || {
                let mut pids: Vec<u32> = taskbar::explorer_bars().into_iter().map(wins::pid).collect();
                pids.dedup();
                for p in pids {
                    wins::end(p);
                }
                // Windows usually starts it again by itself.
                std::thread::sleep(Duration::from_secs(3));
                if taskbar::explorer_bars().is_empty() {
                    util::run("explorer.exe", "", false);
                }
            }),
        }
    }

    fn windows_of(&self, id: &str, monitor: isize) -> Vec<isize> {
        self.st.windows_on(id, monitor).iter().map(|w| w.hwnd).collect()
    }
    /// A click on an app: start it, bring it forward, put it away, or go to its next window.
    fn app(&mut self, id: &str, monitor: isize) {
        let w = self.windows_of(id, monitor);
        let front = w.iter().position(|h| *h == self.st.active);
        let away = front.is_some_and(|i| self.st.wins.iter().any(|x| x.hwnd == w[i] && x.minimized));
        let Some(first) = w.first().copied() else {
            return self.launch(id.to_string(), false);
        };
        match front.filter(|_| !away) {
            Some(i) if w.len() == 1 => {
                self.close(false);
                self.poke(id, Poke::Dip);
                wins::minimize(w[i]);
            }
            Some(_) => {
                self.close(false);
                self.poke(id, Poke::Hop(STEP));
                // The one at the very back comes next, so clicking again goes through all of them.
                wins::activate(*w.last().unwrap());
            }
            None => {
                self.close(false);
                self.poke(id, Poke::Hop(STEP));
                wins::activate(first);
            }
        }
    }
    /// A click on something an app said: bring it forward. Unlike a click on its icon, this never puts it away.
    fn show(&mut self, id: &str) {
        // On whatever screen it is.
        let all: Vec<isize> = self.st.wins.iter().filter(|w| self.st.owner.get(&w.hwnd).is_some_and(|o| o == id)).map(|w| w.hwnd).collect();
        let Some(w) = wind_cast_core::tasks::to_show(&all, self.st.active) else {
            return self.launch(id.to_string(), false);
        };
        self.close(false);
        self.poke(id, Poke::Hop(STEP));
        wins::activate(w);
    }
    fn launch(&mut self, id: String, admin: bool) {
        self.expect();
        self.close(false);
        self.starts(&id);
        util::thread("launch", move || {
            apps::launch(&id, admin);
        });
    }
    fn timer(&mut self, secs: i64, focus: bool) {
        self.st.timer = Some(Timer { total: secs, ends: Instant::now() + Duration::from_secs(secs.max(1) as u64), paused: None, focus });
        self.cancel(Tick::Second);
        self.dirty |= topic::TIMER;
        if self.panel() == Some(&What::Start) {
            self.close(true);
        }
    }
    fn dismiss(&mut self, id: u32) {
        if id != 0 {
            self.to.notes(notify::Cmd::Remove(id));
            self.st.notes.retain(|n| n.id != id);
        }
        if self.st.toast.as_ref().is_some_and(|t| t.note.id == id) {
            self.st.toast = None;
        }
        self.dirty |= topic::NOTES;
    }
    fn tray_icon(&mut self, i: usize, at: At, c: tray::Click) {
        // Keyboard users can have their pointer on an entirely different monitor.
        if let (Some(t), Some(screen)) = (self.st.tray.get(i).cloned(), self.screen(at.monitor)) {
            let point = |x: f32, y: f32| (screen.m.x + (x * screen.scale).round() as i32, screen.m.y + (y * screen.scale).round() as i32);
            let (x, y) = point(at.x, at.y);
            let ((left, top), (right, bottom)) = (point(at.from.x, at.from.y), point(at.from.right(), at.from.bottom()));
            // Some programs open their menu with the left button too.
            if c == tray::Click::Right || self.shown.panel.is_none() {
                self.begin_tray_menu(screen.input, t.hwnd, tray::owner_pid(&t));
            }
            tray::click(&t, c, x, y, RECT { left, top, right, bottom });
        }
    }
    pub fn copy(&self, t: &str) -> bool {
        // Automatic checks leave the user's clipboard alone.
        if self.run.hands_off {
            return true;
        }
        clipboard::write(self.link_host(), &clipboard::Clip::Text(t.into()))
    }
    fn todos_changed(&mut self) {
        self.unsaved.todos = true;
        self.after(Tick::Save, 500);
        self.dirty |= topic::LISTS;
    }
    fn events_changed(&mut self) {
        self.unsaved.own = true;
        self.after(Tick::Save, 500);
        self.dirty |= topic::AGENDA;
    }

    /// Enter in a field, or the button next to it.
    pub fn submit(&mut self, f: Field) {
        let text = self.st.draft(f).trim().to_string();
        let clear = |a: &mut App| {
            a.st.drafts.insert(f, TextBox::default());
            a.dirty |= topic::EDIT;
        };
        match f {
            Field::Search | Field::Filter | Field::Clips | Field::Emoji | Field::StudioText => {}
            Field::Todo | Field::Agenda => {
                let today = self.st.today();
                // On another day's page a day has to be named only to mean a different one.
                let page = if f == Field::Agenda { self.st.day } else { today };
                let Some(e) = quickadd::parse(&text, today, page) else { return };
                let day = e.day;
                match (f, e.minutes) {
                    (Field::Todo, None) => {
                        self.st.todos.push(Todo { text: e.title, done: false, day });
                        self.todos_changed();
                    }
                    (_, m) => {
                        self.st.own.push(OwnEvent { title: e.title, start: day.at(m.unwrap_or(0)) });
                        self.events_changed();
                        if f == Field::Todo {
                            self.st.day = day;
                        }
                    }
                }
                clear(self);
            }
            Field::Timer => {
                if let Some(s) = quickadd::duration(&text) {
                    clear(self);
                    self.set_field(None);
                    self.timer(s, false);
                }
            }
            Field::WifiPassword => {
                if let Some(ssid) = self.st.wifi_ask.take() {
                    let _ = self.to.net.send(net::Cmd::Connect(ssid, Some(self.st.draft(f).to_string())));
                }
                clear(self);
                self.set_field(None);
                self.dirty |= topic::VIEW;
            }
            Field::Town => {
                if let Some(t) = self.st.towns.first().cloned() {
                    clear(self);
                    self.set_field(None);
                    self.set(|c| c.weather.town = Some(t));
                }
            }
            Field::Calendar => {
                let url = text.replacen("webcal://", "https://", 1);
                if url.starts_with("http://") {
                    self.say(tr("Only addresses that start with https:// work"), "");
                } else if url.starts_with("https://") {
                    clear(self);
                    self.set_field(None);
                    self.set(|c| {
                        if !c.feeds.calendars.contains(&url) {
                            c.feeds.calendars.push(url)
                        }
                    });
                }
            }
            Field::Limits => {
                // Explorer copies paths in quotes.
                let from = text.trim().trim_matches('"').to_string();
                if from.starts_with("http://") {
                    self.say(tr("Only addresses that start with https:// work"), "");
                } else if from.starts_with("https://") || std::path::Path::new(&from).is_file() {
                    clear(self);
                    self.set_field(None);
                    self.set(|c| {
                        if !c.ai.sources.contains(&from) {
                            c.ai.sources.push(from)
                        }
                    });
                } else if !from.is_empty() {
                    self.say(tr("There is no such file"), &from);
                }
            }
            Field::Name | Field::Font | Field::Github => self.set_field(None),
        }
    }
    /// Fields that hold a setting take effect when they are left.
    pub fn commit_field(&mut self) {
        let Some(f) = self.st.field else { return };
        let t = self.st.draft(f).trim().to_string();
        match f {
            Field::Name => self.set(|c| c.general.name = t),
            Field::Font => self.set(|c| c.look.font = t),
            Field::Github => {
                // A pasted address of the profile is fine too.
                let name = t.trim_end_matches('/').rsplit(['/', '@']).next().unwrap_or("").to_string();
                self.set(|c| c.feeds.github = name)
            }
            _ => {}
        }
    }

    /// The colour under the pointer, and the click that takes it.
    pub fn picked(&mut self, p: Option<(wind_cast_core::color::Color, i32, i32, bool)>) {
        self.shown.picker = None;
        self.dirty |= topic::VIEW;
        let Some((c, x, y, taken)) = p else { return };
        let hex = c.hex();
        if taken {
            self.copy(&hex);
            self.keep(StashKind::Text(hex.clone()));
            self.say(tr("Copied"), &hex);
        } else {
            self.cursor_tip(hex, x, y);
        }
    }

    pub fn studio_owners(&self, monitor: isize) -> (isize, isize) {
        self.screens.iter().find(|s| s.m.id == monitor).or(self.screens.first()).map_or((0, 0), |s| (s.show, s.input))
    }
    pub fn stop_studio_play(&mut self) {
        if let Some(mut p) = self.studio_player.take() {
            p.stop();
        }
        self.st.studio.playing = false;
        self.cancel(Tick::StudioPlay);
    }
    pub fn start_studio_play(&mut self) {
        self.stop_studio_play();
        let tl = &self.st.studio;
        let hit = tl
            .clip_at(tl.playhead)
            .or_else(|| {
                tl.clips
                    .iter()
                    .enumerate()
                    .filter(|(_, c)| c.track == 0 && c.timeline_pos >= tl.playhead - 0.05)
                    .min_by(|a, b| a.1.timeline_pos.total_cmp(&b.1.timeline_pos))
                    .map(|(i, c)| (i, c.start_sec))
            })
            .or_else(|| tl.selected.map(|i| (i, tl.clips[i].start_sec)));
        let Some((idx, src_start)) = hit else { return };
        let Some(c) = tl.clips.get(idx) else { return };
        let start_tl = if tl.playhead >= c.timeline_pos && tl.playhead < c.timeline_end() { tl.playhead } else { c.timeline_pos };
        let rem_tl = (c.timeline_end() - start_tl).max(0.1);
        let vf = wind_cast_core::editor::preview_filter(c, wind_cast_platform::editor::PREVIEW_W, wind_cast_platform::editor::PREVIEW_H, wind_cast_platform::editor::PREVIEW_FPS);
        let atempo = wind_cast_core::editor::atempo_chain(c.speed);
        // Play clip audio when available & unmuted; otherwise fall back to first BGM soundtrack track.
        let audio_owned: Option<(String, f64, f64, u32, String)> = if c.has_audio && !c.mute_audio && tl.orig_volume > 0.01 && c.volume > 0.01 {
            let vol = (tl.orig_volume * c.volume * 100.0).round().clamp(0.0, 100.0) as u32;
            Some((c.path.clone(), src_start, rem_tl, vol, atempo))
        } else if let Some(bg) = tl.audio_tracks.iter().find(|a| start_tl + rem_tl > a.start_sec) {
            let vol = (bg.volume * 100.0).round().clamp(0.0, 100.0) as u32;
            Some((bg.path.clone(), (start_tl - bg.start_sec).max(0.0), rem_tl, vol, String::new()))
        } else {
            None
        };
        let audio_ref = audio_owned.as_ref().map(|(p, st, d, v, af)| (p.as_str(), *st, *d, *v, af.as_str()));
        let link = self.link.clone();
        let on_frame = std::sync::Arc::new(move || link.send(crate::jobs::Msg::StudioFrameReady));
        match wind_cast_platform::editor::StudioPlayer::start(
            &self.st.cfg.recording.ffmpeg_path,
            &c.path,
            src_start,
            rem_tl,
            &vf,
            audio_ref,
            idx,
            start_tl,
            c.timeline_end(),
            on_frame,
        ) {
            Ok(p) => {
                self.st.studio.playhead = start_tl;
                self.st.studio.playing = true;
                self.studio_player = Some(p);
                self.after(Tick::StudioPlay, 42);
            }
            Err(e) => {
                self.st.studio.status = e;
            }
        }
    }
    pub fn sync_studio_preview(&mut self) {
        if self.st.studio.playing {
            self.start_studio_play();
        } else {
            self.refresh_studio_frame();
        }
    }
    pub fn refresh_studio_frame(&mut self) {
        let Some((idx, src_t)) = self.st.studio.clip_at(self.st.studio.playhead).or_else(|| self.st.studio.selected.map(|i| (i, self.st.studio.clips[i].start_sec))) else {
            return;
        };
        let Some(c) = self.st.studio.clips.get(idx) else { return };
        let vf = wind_cast_core::editor::preview_filter(c, wind_cast_platform::editor::PREVIEW_W, wind_cast_platform::editor::PREVIEW_H, 0);
        self.studio_scrubber.request(self.st.cfg.recording.ffmpeg_path.clone(), c.path.clone(), src_t, vf);
    }

    /// To-dos ticked off before today have done their duty.
    pub fn tidy(&mut self) {
        let today = self.st.today();
        self.st.todos.retain(|t| !(t.done && t.day < today));
        let old = self.st.now - 90 * 86400;
        self.st.own.retain(|e| e.start > old);
    }
}
