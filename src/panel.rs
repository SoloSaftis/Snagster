//! The capture panel: a compact window (opened from the tray icon) with Screenshot, Record and
//! Live tabs, what to capture, an effect, where to send it, a few switches and a big
//! Capture button.

use crate::app::{accent, SnagApp, ribbon::RibbonTab};
use crate::theme::pal;
use crate::capture::{CaptureKind, CutShape, PickPurpose};
use crate::effects::Effect;
use crate::settings::{Action, PanelSelection, PanelSettings, PanelShare, Preset, PresetMode};
use eframe::egui::{self, Align2, Color32, CornerRadius, FontId, Pos2, Rect, RichText, Sense, Stroke, StrokeKind, Vec2, pos2, vec2};

pub const PANEL_SIZE: Vec2 = Vec2::new(780.0, 236.0);

/// Shrink the panel footprint on scaled Linux displays. Menus and fonts
/// retain the same pixels per point as the rest of the application.
pub fn compact_scale(native: f32) -> f32 {
    if cfg!(target_os = "linux") { (1.15 / native.max(1.0)).clamp(0.8, 1.0) } else { 1.0 }
}

/// Whether Windows draws the window's corners round (Windows 11, once asked by
/// `round_window_corners`); the panel then paints square ones inside them.
static SYSTEM_ROUNDS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// The corner radius the panel paints: none when the system rounds the window itself (Windows
/// 11 draws 8 px corners, a border and a shadow), else 12.
fn painted_corner(system_rounds: bool) -> u8 {
    if system_rounds { 0 } else { 12 }
}

/// Ask Windows 11 to round the main window's corners (Microsoft's guidance for windows without
/// a title bar, which the compact panel and the recording bar are; a framed window is round
/// already). Windows 10 says no and keeps square corners. Other systems: nothing to do.
#[cfg(windows)]
pub fn round_window_corners(window: &impl raw_window_handle::HasWindowHandle) {
    use raw_window_handle::RawWindowHandle;
    use windows_sys::Win32::Graphics::Dwm::{DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND, DwmSetWindowAttribute};
    let Ok(handle) = window.window_handle() else { return };
    let RawWindowHandle::Win32(h) = handle.as_raw() else { return };
    let pref = DWMWCP_ROUND;
    let hr = unsafe {
        DwmSetWindowAttribute(h.hwnd.get() as _, DWMWA_WINDOW_CORNER_PREFERENCE as u32, (&pref as *const i32).cast(), std::mem::size_of_val(&pref) as u32)
    };
    SYSTEM_ROUNDS.store(hr == 0, std::sync::atomic::Ordering::Relaxed);
}

#[cfg(not(windows))]
pub fn round_window_corners<T>(_window: &T) {}
const CAPTURE_RED: Color32 = Color32::from_rgb(200, 44, 52);

/// A small on/off switch.
fn switch(ui: &mut egui::Ui, on: &mut bool) -> egui::Response {
    let (rect, mut resp) = ui.allocate_exact_size(vec2(40.0, 22.0), Sense::click());
    if resp.clicked() {
        *on = !*on;
        resp.mark_changed();
    }
    let t = ui.ctx().animate_bool_responsive(resp.id, *on);
    let p = pal();
    let bg = p.border.lerp_to_gamma(p.accent, t);
    ui.painter().rect_filled(rect, CornerRadius::same(11), bg);
    let x = egui::lerp((rect.left() + 11.0)..=(rect.right() - 11.0), t);
    let knob = if *on { p.on_accent } else { p.panel };
    ui.painter().circle_filled(pos2(x, rect.center().y), 8.0, knob);
    resp
}

fn tab_icon(p: &egui::Painter, c: Pos2, tab: u8, color: Color32) {
    match tab {
        1 => {
            let r = Rect::from_center_size(c, vec2(18.0, 13.0));
            p.rect_filled(r, CornerRadius::same(3), color);
            p.circle_filled(c, 3.5, pal().bg);
            p.rect_filled(Rect::from_min_size(r.min + vec2(3.0, -3.0), vec2(6.0, 3.0)), CornerRadius::same(1), color);
        }
        3 => {
            p.text(c, Align2::CENTER_CENTER, crate::look::ph::BROADCAST, FontId::new(20.0, crate::look::icons()), color);
        }
        _ => {
            let r = Rect::from_min_size(c - vec2(10.0, 6.0), vec2(13.0, 12.0));
            p.rect_filled(r, CornerRadius::same(3), color);
            p.add(egui::Shape::convex_polygon(
                vec![pos2(r.max.x + 1.0, c.y), pos2(r.max.x + 7.0, c.y - 5.0), pos2(r.max.x + 7.0, c.y + 5.0)],
                color,
                Stroke::NONE,
            ));
        }
    }
}

const PANEL_TABS: [RibbonTab; 3] = [RibbonTab::Tools, RibbonTab::Record, RibbonTab::Studio];

impl SnagApp {
    pub(crate) fn open_snagster(&mut self, ctx: &egui::Context) {
        if self.panel_open {
            let tab = PANEL_TABS[usize::from(self.settings.panel.tab.clamp(1, 3) - 1)];
            self.leave_panel(ctx);
            self.switch_tab(ctx, tab);
        }
        self.show_window(ctx);
    }

    pub(crate) fn panel_ui(&mut self, ui: &mut egui::Ui) {
        // The panel is laid out to fixed places: its text keeps its size (see fonts::fixed_family).
        crate::fonts::use_fixed_fonts(ui);
        let ctx = ui.ctx().clone();
        let full = ui.max_rect();
        let compact = full.width() < 740.0;
        let footer = if compact { 38.0 } else { 44.0 };
        let tabs = if compact { 86.0 } else { 92.0 };
        let controls = if compact { 172.0 } else { 200.0 };
        let action_width = if compact { 100.0 } else { 120.0 };
        let switches = full.right() - action_width - controls - 8.0;
        let left = full.left() + tabs + if compact { 9.0 } else { 16.0 };
        let fields = (switches - left - 85.0).clamp(152.0, 230.0);
        let gap = if compact { 7.0 } else { 14.0 };
        // Leave room for a button and the popup frame. Tall lists scroll.
        let popup = (full.height() - 58.0).max(80.0);
        ui.spacing_mut().combo_height = popup;
        // Drag the panel by any empty spot.
        let bg = ui.interact(full, ui.scope_id().with("panel-bg"), Sense::click_and_drag());
        if bg.drag_started() {
            ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
        }
        if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.hide_panel(&ctx);
            return;
        }
        let tab = self.settings.panel.tab.clamp(1, 3);
        let mut go_live = false;
        let mut capture_now = false;
        let mut open_editor = false;
        let mut reset = false;
        let mut close = false;

        // ---- left: tabs ----
        let tabs_rect = Rect::from_min_size(full.min, vec2(tabs, full.height() - footer));
        let corner = painted_corner(SYSTEM_ROUNDS.load(std::sync::atomic::Ordering::Relaxed));
        ui.painter().rect_filled(tabs_rect, CornerRadius { nw: corner, ne: 0, sw: 0, se: 0 }, pal().bg);
        let tab_h = tabs_rect.height() / 3.0;
        for (i, destination) in PANEL_TABS.iter().enumerate() {
            let r = Rect::from_min_size(tabs_rect.min + vec2(0.0, i as f32 * tab_h), vec2(tabs, tab_h));
            let resp = ui.interact(r, ui.scope_id().with(("tab", i)), Sense::click());
            let id = i as u8 + 1;
            let sel = tab == id;
            if sel {
                ui.painter().rect_filled(r.shrink(4.0), CornerRadius::same(8), pal().panel_hi);
            } else if resp.hovered() {
                ui.painter().rect_filled(r.shrink(4.0), CornerRadius::same(8), pal().hover);
            }
            let col = if sel { pal().strong } else { pal().text };
            if sel {
                let marker = Rect::from_center_size(pos2(r.left() + 6.0, r.center().y), vec2(3.0, tab_h * 0.55));
                ui.painter().rect_filled(marker, CornerRadius::same(2), accent());
            }
            tab_icon(ui.painter(), r.center() - vec2(0.0, 7.0), id, col);
            ui.painter().text(r.center() + vec2(0.0, 13.0), Align2::CENTER_CENTER, destination.title(), FontId::new(12.0, crate::fonts::fixed_family()), col);
            if resp.clicked() {
                self.settings.panel.tab = id;
            }
        }

        // ---- middle: what, effect, where ----
        let mid = Rect::from_min_max(pos2(left, full.top() + gap + 4.0), pos2(switches - 6.0, full.bottom() - footer));
        let mut centers = [mid.top() + 12.0, mid.top() + 38.0 + gap];
        ui.scope_builder(egui::UiBuilder::new().max_rect(mid), |ui| {
            if tab == 3 {
                self.panel_stream_grid(ui, fields, gap);
                return;
            }
            egui::Grid::new("panel-grid").num_columns(2).spacing(vec2(gap, gap + 2.0)).show(ui, |ui| {
                centers[0] = ui.label(RichText::new(crate::i18n::t("Selection:")).color(pal().strong)).rect.center().y;
                ui.horizontal(|ui| {
                    let p = &mut self.settings.panel;
                    let list: &[PanelSelection] = if tab == 1 { &PanelSelection::IMAGE } else { &PanelSelection::VIDEO };
                    let cur = if tab == 1 { &mut p.selection } else { &mut p.video_selection };
                    if !list.contains(cur) {
                        *cur = list[0];
                    }
                    egui::ComboBox::from_id_salt("p-sel").width(fields - 34.0).truncate().selected_text(cur.label()).show_ui(ui, |ui| {
                        for s in list {
                            ui.selectable_value(cur, *s, s.label());
                        }
                    });
                    let fixed = tab == 1 && p.selection == PanelSelection::FixedSize;
                    ui.menu_button("...", |ui| {
                        egui::ScrollArea::vertical().max_height(full.height() - 28.0).show(ui, |ui| {
                            ui.label(RichText::new(crate::i18n::t("Picking on the screen")).strong());
                            ui.checkbox(&mut self.settings.detect_objects, crate::i18n::t("Snap to buttons and menus"));
                            ui.checkbox(&mut self.settings.show_magnifier, crate::i18n::t("Magnifier"));
                            ui.checkbox(&mut self.settings.show_crosshair, crate::i18n::t("Crosshair"));
                            if fixed {
                                ui.separator();
                                ui.horizontal(|ui| {
                                    ui.label(crate::i18n::t("Size"));
                                    ui.add(egui::DragValue::new(&mut self.settings.panel.fixed_w).range(16..=8000));
                                    ui.label("x");
                                    ui.add(egui::DragValue::new(&mut self.settings.panel.fixed_h).range(16..=8000));
                                });
                            }
                            if tab == 2 {
                                ui.separator();
                                if self.settings.rec_format == crate::video::VideoFormat::Gif {
                                    ui.add(egui::Slider::new(&mut self.settings.gif_fps, 2..=30).text("frames per second"));
                                    ui.add(egui::Slider::new(&mut self.settings.gif_max_s, 5..=300).suffix(" s").text("longest"));
                                } else {
                                    ui.add(egui::Slider::new(&mut self.settings.video_fps, 1..=120).text("frames per second"));
                                    ui.checkbox(&mut self.settings.video_hardware, crate::i18n::t("Use the graphics chip to encode"));
                                }
                            }
                        });
                    })
                    .response
                    .on_hover_text(crate::i18n::t("More choices"));
                });
                ui.end_row();

                if tab == 2 {
                    centers[1] = ui.label(RichText::new(crate::i18n::t("Format:")).color(pal().strong)).rect.center().y;
                    let f = &mut self.settings.rec_format;
                    egui::ComboBox::from_id_salt("p-format").width(fields).truncate().selected_text(f.label()).show_ui(ui, |ui| {
                        for v in crate::video::VideoFormat::ALL {
                            if v.available() {
                                ui.selectable_value(f, v, v.label());
                            }
                        }
                    });
                    ui.end_row();
                    return;
                }
                centers[1] = ui.label(RichText::new(crate::i18n::t("Effects:")).color(pal().strong)).rect.center().y;
                let p = &mut self.settings.panel;
                let shown = p.effect.map(|e| e.label()).unwrap_or("None");
                egui::ComboBox::from_id_salt("p-fx").width(fields).truncate().selected_text(shown).show_ui(ui, |ui| {
                    ui.selectable_value(&mut p.effect, None, crate::i18n::t("None"));
                    for e in Effect::ALL {
                        ui.selectable_value(&mut p.effect, Some(e), e.label());
                    }
                });
                ui.end_row();

                ui.label(RichText::new(crate::i18n::t("Share:")).color(pal().strong));
                egui::ComboBox::from_id_salt("p-share").width(fields).truncate().selected_text(p.share.label()).show_ui(ui, |ui| {
                    for s in PanelShare::ALL {
                        ui.selectable_value(&mut p.share, s, s.label());
                    }
                });
                ui.end_row();
                if p.delay_on {
                    ui.label(crate::i18n::t("Delay"));
                    ui.horizontal(|ui| {
                        ui.add(egui::DragValue::new(&mut p.delay_s).range(1..=120));
                        ui.label(RichText::new(crate::i18n::t("seconds")).color(pal().dim));
                    });
                    ui.end_row();
                }
            });
        });

        // ---- right: switches ----
        // Match the selection and format baselines even under fractional scaling.
        let top = centers[0] - 11.0;
        let sw = Rect::from_min_max(pos2(switches, top), pos2(switches + controls, full.bottom() - footer));
        ui.scope_builder(egui::UiBuilder::new().max_rect(sw), |ui| {
            ui.spacing_mut().item_spacing.y = (centers[1] - centers[0] - 22.0).clamp(4.0, 18.0);
            let row = |ui: &mut egui::Ui, label: &str, on: &mut bool| {
                ui.horizontal(|ui| {
                    ui.set_width(controls - 4.0);
                    ui.allocate_ui_with_layout(vec2(controls - 56.0, 22.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                        ui.add(egui::Label::new(RichText::new(label).color(pal().strong)).truncate());
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        switch(ui, on);
                    });
                });
            };
            if tab == 3 {
                row(ui, crate::i18n::t("Show the pointer"), &mut self.settings.stream.cursor);
                row(ui, crate::i18n::t("Record a copy"), &mut self.settings.stream.record_copy);
                return;
            }
            if tab == 2 {
                row(ui, "Preview in Editor", &mut self.settings.after_show_editor);
                row(ui, "Show the pointer", &mut self.settings.gif_cursor);
            } else {
                row(ui, "Preview in Editor", &mut self.settings.after_show_editor);
                row(ui, "Copy to Clipboard", &mut self.settings.after_copy);
                row(ui, "Capture Cursor", &mut self.settings.include_cursor);
            }
            row(ui, "Time Delay", &mut self.settings.panel.delay_on);
            if tab == 2 && self.settings.panel.delay_on {
                ui.horizontal(|ui| {
                    ui.add_space(if compact { 36.0 } else { 70.0 });
                    ui.add(egui::DragValue::new(&mut self.settings.panel.delay_s).range(1..=120));
                    ui.label(RichText::new(crate::i18n::t("seconds")).color(pal().dim));
                });
            }
        });

        // ---- far right: reset, close and the big button ----
        let reset_r = Rect::from_center_size(pos2(full.max.x - 46.0, full.min.y + 20.0), vec2(22.0, 22.0));
        let rr = ui.interact(reset_r, ui.scope_id().with("reset"), Sense::click()).on_hover_text(crate::i18n::t("Reset the panel's choices"));
        let rc = if rr.hovered() { pal().strong } else { pal().dim };
        let arc: Vec<Pos2> = (0..=20)
            .map(|i| {
                let a = -0.6 + i as f32 / 20.0 * 5.0;
                reset_r.center() + vec2(a.cos(), a.sin()) * 7.0
            })
            .collect();
        let end = *arc.last().unwrap();
        ui.painter().add(egui::Shape::line(arc, Stroke::new(2.0, rc)));
        ui.painter().add(egui::Shape::convex_polygon(vec![end + vec2(-4.0, -3.0), end + vec2(3.0, -4.0), end + vec2(1.0, 3.0)], rc, Stroke::NONE));
        if rr.clicked() {
            reset = true;
        }
        let close_r = Rect::from_center_size(pos2(full.max.x - 18.0, full.min.y + 20.0), vec2(22.0, 22.0));
        let cr = ui.interact(close_r, ui.scope_id().with("close"), Sense::click()).on_hover_text(crate::i18n::t("Hide the panel (Esc)"));
        let cc = if cr.hovered() { pal().strong } else { pal().dim };
        ui.painter().line_segment([close_r.center() - vec2(5.0, 5.0), close_r.center() + vec2(5.0, 5.0)], Stroke::new(2.0, cc));
        ui.painter().line_segment([close_r.center() + vec2(-5.0, 5.0), close_r.center() + vec2(5.0, -5.0)], Stroke::new(2.0, cc));
        if cr.clicked() {
            close = true;
        }
        let radius = if compact { 41.0 } else { 50.0 };
        let big = Rect::from_center_size(pos2(full.right() - action_width / 2.0, full.top() + if compact { 88.0 } else { 100.0 }), Vec2::splat(radius * 2.0));
        let br = ui.interact(big, ui.scope_id().with("big"), Sense::click());
        // Reds that keep the white label readable (4.5:1); hover and press go darker.
        let fill = if tab == 3 && self.x.stream.snap.on_air() {
            Color32::from_rgb(150, 30, 38)
        } else if br.is_pointer_button_down_on() {
            Color32::from_rgb(150, 30, 38)
        } else if br.hovered() {
            Color32::from_rgb(176, 36, 44)
        } else {
            CAPTURE_RED
        };
        ui.painter().circle_filled(big.center() + vec2(0.0, 3.0), radius, Color32::from_black_alpha(70));
        ui.painter().circle_filled(big.center(), radius, fill);
        let label = match tab {
            3 if self.x.stream.snap.phase != crate::stream::live::Phase::Idle => crate::i18n::t("Stop"),
            3 => crate::i18n::t("Go live"),
            2 if self.is_recording() => "Stop",
            2 => "Record",
            _ => "Capture",
        };
        ui.painter().text(big.center(), Align2::CENTER_CENTER, label, FontId::new(if compact { 15.0 } else { 17.0 }, crate::fonts::fixed_family()), Color32::WHITE);
        let tip = if tab == 3 { crate::i18n::t("Start or stop the live stream") } else { label };
        if br.on_hover_text(tip).clicked() {
            if tab == 3 {
                go_live = true;
            } else {
                capture_now = true;
            }
        }

        // ---- bottom row ----
        let bottom = Rect::from_min_max(pos2(full.min.x, full.max.y - footer), full.max);
        ui.painter().line_segment([bottom.left_top(), bottom.right_top()], Stroke::new(1.0, pal().line));
        ui.scope_builder(egui::UiBuilder::new().max_rect(bottom.shrink2(vec2(10.0, 6.0))), |ui| {
            ui.horizontal_centered(|ui| {
                let mut run = None;
                ui.menu_button(crate::i18n::t("Presets"), |ui| {
                    egui::ScrollArea::vertical().max_height(full.height() - 28.0).show(ui, |ui| {
                        if self.settings.presets.is_empty() {
                            ui.label(RichText::new(crate::i18n::t("No presets yet")).color(pal().dim));
                        }
                        for (i, p) in self.settings.presets.iter().enumerate() {
                            let keys = if p.combo.is_set() { p.combo.label() } else { String::new() };
                            if ui.add(egui::Button::new(&p.name).shortcut_text(keys)).clicked() {
                                run = Some(i);
                                ui.close();
                            }
                        }
                        ui.separator();
                        if ui.button(crate::i18n::t("Edit presets…")).clicked() {
                            self.settings_open = true;
                            self.settings_tab = crate::app::SettingsTab::Presets;
                            ui.close();
                        }
                    });
                });
                if ui.button(RichText::new(crate::look::ph::FLOPPY_DISK).font(FontId::new(17.0, crate::look::icons()))).on_hover_text(crate::i18n::t("Save these choices as a preset")).clicked() {
                    let preset = self.panel_as_preset();
                    self.status = crate::i18n::tf("Saved the preset \"{name}\".", &[("name", &preset.name)]);
                    self.settings.presets.push(preset);
                }
                if let Some(i) = run {
                    self.leave_panel(&ctx);
                    self.run_preset(&ctx, i);
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button(crate::i18n::t("Settings")).clicked() {
                        self.settings_open = true;
                    }
                    if ui.button(crate::tray::open_snagster_label()).clicked() {
                        open_editor = true;
                    }
                    ui.add(egui::Label::new(RichText::new(crate::i18n::tr(&self.status)).color(pal().dim).size(12.0)).truncate());
                    let snap = self.x.stream.snap.clone();
                    if snap.on_air() && crate::app::stream_ui::live_badge(ui, &snap).clicked() {
                        self.settings.panel.tab = 3;
                    }
                    // Something is wrong with the stream: its icon beside the badge (laid out
                    // right to left, so it lands on the badge's left).
                    if let Some(l) = self.x.stream.health_line.clone().filter(|_| snap.on_air()) {
                        let (icon, color) = crate::app::stream_ui::health_icon(l.bad);
                        ui.label(RichText::new(icon).color(color)).on_hover_text(&l.advice);
                    }
                });
            });
        });

        if reset {
            self.settings.panel = Default::default();
            self.settings.after_show_editor = true;
            self.settings.after_copy = false;
            self.settings.include_cursor = false;
        }
        if close {
            self.hide_panel(&ctx);
        } else if open_editor {
            self.open_snagster(&ctx);
        } else if capture_now {
            self.panel_capture(&ctx);
        } else if go_live {
            self.toggle_stream(&ctx);
        }
    }

    /// The Stream tab's choices: what goes out and where.
    fn panel_stream_grid(&mut self, ui: &mut egui::Ui, fields: f32, gap: f32) {
        use crate::app::stream_ui::service_name;
        use crate::i18n::t;
        use crate::stream::Source;
        let idle = self.x.stream.snap.phase == crate::stream::live::Phase::Idle;
        egui::Grid::new("panel-stream-grid").num_columns(2).spacing(vec2(gap, gap + 2.0)).show(ui, |ui| {
            ui.label(RichText::new(t("Selection:")).color(pal().strong));
            let src = self.settings.stream.source.clone();
            let shown = match &src {
                Source::Window(w) if !w.is_empty() => w.clone(),
                s => t(s.label()).to_string(),
            };
            let mut pick_area = false;
            ui.add_enabled_ui(idle, |ui| {
                egui::ComboBox::from_id_salt("p-stream-src").width(fields).truncate().selected_text(shown).show_ui(ui, |ui| {
                    ui.selectable_value(&mut self.settings.stream.source, Source::Screen, t("Whole screen"));
                    if ui.selectable_label(matches!(src, Source::Area(..)), t("Pick an area…")).clicked() {
                        pick_area = true;
                    }
                    ui.selectable_value(&mut self.settings.stream.source, Source::Studio, t("Studio scene"));
                    ui.separator();
                    ui.label(RichText::new(t("A window")).color(pal().dim));
                    let ctx = ui.ctx().clone();
                    self.win_cache.get(Some(&ctx), crate::capture::list_windows);
                    for w in self.win_cache.items() {
                        ui.selectable_value(&mut self.settings.stream.source, Source::Window(w.label.clone()), &w.label);
                    }
                });
            });
            if pick_area {
                let ctx = ui.ctx().clone();
                self.pick_stream_area(&ctx, false);
            }
            ui.end_row();
            ui.label(RichText::new(t("Service:")).color(pal().strong));
            ui.add_enabled_ui(idle, |ui| {
                egui::ComboBox::from_id_salt("p-stream-service").width(fields).truncate().selected_text(service_name(self.settings.stream.service)).show_ui(ui, |ui| self.service_menu(ui));
            });
            ui.end_row();
            ui.label(RichText::new(t("Status:")).color(pal().strong));
            let snap = self.x.stream.snap.clone();
            ui.horizontal(|ui| {
                match &self.x.stream.health_line {
                    Some(l) => {
                        let size = egui::TextStyle::Body.resolve(ui.style()).size;
                        crate::app::stream_ui::health_label(ui, l, size);
                    }
                    None => {
                        ui.label(RichText::new(crate::app::stream_ui::state_label(&snap)).color(pal().dim));
                    }
                }
                if ui.small_button(t("Stream settings…")).clicked() {
                    self.settings_open = true;
                    self.settings_tab = crate::app::SettingsTab::Streaming;
                }
            });
            ui.end_row();
        });
    }

    pub(crate) fn panel_as_preset(&self) -> Preset {
        preset_from_panel(&self.settings.panel, self.settings.after_copy)
    }
}

/// The panel's choices as a preset (`after_copy`: the "copy after capture" switch).
fn preset_from_panel(p: &PanelSettings, after_copy: bool) -> Preset {
    let mode = match p.selection {
        PanelSelection::Window | PanelSelection::Menu => PresetMode::Window,
        PanelSelection::Screen => PresetMode::Screen,
        PanelSelection::AllScreens => PresetMode::AllScreens,
        PanelSelection::Scrolling | PanelSelection::Panorama => PresetMode::Scrolling,
        PanelSelection::Circle => PresetMode::Circle,
        PanelSelection::Freehand | PanelSelection::Polygon => PresetMode::Freehand,
        PanelSelection::Star => PresetMode::Star,
        PanelSelection::Heart => PresetMode::Heart,
        PanelSelection::FixedSize => PresetMode::FixedSize,
        _ => PresetMode::Area,
    };
    let name = format!(
        "{}{}",
        p.selection.label(),
        p.effect.map(|e| format!(" + {}", e.label())).unwrap_or_default()
    );
    Preset {
        name,
        mode,
        delay_s: if p.delay_on { p.delay_s } else { 0 },
        width: p.fixed_w,
        height: p.fixed_h,
        effects: p.effect.into_iter().collect(),
        copy: after_copy || p.share == PanelShare::Clipboard,
        save: p.share == PanelShare::SaveFolder,
        pin: p.share == PanelShare::Pin,
        combo: Default::default(),
    }
}

impl SnagApp {
    fn panel_capture(&mut self, ctx: &egui::Context) {
        let p = self.settings.panel.clone();
        self.settings.delay_s = if p.delay_on { p.delay_s } else { 0 };
        // Text extraction has no picture to edit. Keep the compact host for the result.
        if p.tab != 2 && p.selection == PanelSelection::GrabText {
            self.pending_panel = None;
            self.do_action(ctx, Action::GrabText);
            return;
        }
        self.leave_panel(ctx);
        if p.tab == 2 {
            if self.is_recording() {
                self.stop_job();
                return;
            }
            match p.video_selection {
                PanelSelection::Screen => {
                    let at = crate::capture::cursor_pos().unwrap_or((0, 0));
                    let mons = crate::capture::monitors();
                    if let Some(m) = mons
                        .iter()
                        .find(|m| at.0 >= m.x && at.1 >= m.y && at.0 < m.x + m.width as i32 && at.1 < m.y + m.height as i32)
                        .or(mons.first())
                    {
                        let r = (m.x, m.y, m.width, m.height);
                        self.start_record(ctx, r);
                    }
                }
                _ => self.start_capture(ctx, CaptureKind::Pick(CutShape::Rect, PickPurpose::RecordGif)),
            }
            return;
        }
        self.pending_panel = Some((p.effect, p.share));
        let pick = |s| CaptureKind::Pick(s, PickPurpose::Capture);
        match p.selection {
            PanelSelection::Region => self.start_capture(ctx, pick(CutShape::Rect)),
            PanelSelection::Window | PanelSelection::Menu => self.start_capture(ctx, CaptureKind::WindowPick),
            PanelSelection::Screen => self.start_capture(ctx, CaptureKind::Screen),
            PanelSelection::AllScreens => self.start_capture(ctx, CaptureKind::AllScreens),
            PanelSelection::Scrolling => self.do_action(ctx, Action::Scrolling),
            PanelSelection::Panorama => self.do_action(ctx, Action::Panorama),
            PanelSelection::Circle => self.start_capture(ctx, pick(CutShape::Ellipse)),
            PanelSelection::Freehand => self.start_capture(ctx, pick(CutShape::Freehand)),
            PanelSelection::Polygon => self.start_capture(ctx, pick(CutShape::Polygon)),
            PanelSelection::Star => self.start_capture(ctx, pick(CutShape::Star)),
            PanelSelection::Heart => self.start_capture(ctx, pick(CutShape::Heart)),
            PanelSelection::FixedSize => self.start_capture(ctx, CaptureKind::Fixed(p.fixed_w.max(8), p.fixed_h.max(8))),
            PanelSelection::Multi => self.do_action(ctx, Action::MultiArea),
            PanelSelection::MenuDelayed => self.do_action(ctx, Action::MenuCapture),
            PanelSelection::ScrollYourself => self.do_action(ctx, Action::ManualScroll),
            PanelSelection::GrabText => unreachable!("handled before leaving the panel"),
        }
    }

    /// Draw the panel's outline (the window has no frame of its own while it shows).
    pub(crate) fn panel_frame() -> egui::Frame {
        let system = SYSTEM_ROUNDS.load(std::sync::atomic::Ordering::Relaxed);
        // The outline stays: over Remote Desktop Windows says yes but draws no border.
        egui::Frame::new().fill(pal().panel).stroke(Stroke::new(1.0, pal().border)).corner_radius(CornerRadius::same(painted_corner(system)))
    }
}

#[allow(dead_code)]
fn unused(_: StrokeKind) {}

#[cfg(test)]
mod tests {
    #[test]
    fn the_capture_button_label_reads_on_every_red() {
        use crate::theme::contrast;
        use eframe::egui::Color32;
        for red in [super::CAPTURE_RED, Color32::from_rgb(176, 36, 44), Color32::from_rgb(150, 30, 38), crate::app::stream_ui::LIVE_RED] {
            assert!(contrast(Color32::WHITE, red) >= 4.5, "{red:?}");
        }
    }

    use super::*;

    #[test]
    fn the_panel_paints_round_corners_only_where_windows_does_not() {
        assert_eq!(painted_corner(true), 0, "Windows 11 rounds the window itself");
        assert_eq!(painted_corner(false), 12);
    }

    fn image_tab(selection: PanelSelection) -> PanelSettings {
        PanelSettings { tab: 1, selection, ..Default::default() }
    }

    #[test]
    fn legacy_tab_uses_the_selected_image_preset() {
        let p = PanelSettings { tab: 0, selection: PanelSelection::Star, ..Default::default() };
        let pr = preset_from_panel(&p, false);
        assert_eq!(pr.mode, PresetMode::Star);
        assert_eq!(pr.name, PanelSelection::Star.label());
    }

    #[test]
    fn every_selection_maps_to_a_preset_mode() {
        use PanelSelection as S;
        use PresetMode as M;
        let want = [
            (S::Region, M::Area),
            (S::Window, M::Window),
            (S::Menu, M::Window),
            (S::Screen, M::Screen),
            (S::AllScreens, M::AllScreens),
            (S::Scrolling, M::Scrolling),
            (S::Panorama, M::Scrolling),
            (S::Circle, M::Circle),
            (S::Freehand, M::Freehand),
            (S::Polygon, M::Freehand),
            (S::Star, M::Star),
            (S::Heart, M::Heart),
            (S::FixedSize, M::FixedSize),
            (S::Multi, M::Area),
            (S::MenuDelayed, M::Area),
            (S::ScrollYourself, M::Area),
            (S::GrabText, M::Area),
        ];
        assert_eq!(want.len(), PanelSelection::IMAGE.len());
        for (sel, mode) in want {
            let pr = preset_from_panel(&image_tab(sel), false);
            assert_eq!(pr.mode, mode, "{sel:?}");
            assert_eq!(pr.name, sel.label());
        }
    }

    #[test]
    fn the_effect_is_named_and_kept() {
        let p = PanelSettings { effect: Some(Effect::Border), ..image_tab(PanelSelection::Window) };
        let pr = preset_from_panel(&p, false);
        assert_eq!(pr.effects, vec![Effect::Border]);
        assert_eq!(pr.name, format!("Window + {}", Effect::Border.label()));
        assert!(preset_from_panel(&image_tab(PanelSelection::Window), false).effects.is_empty());
    }

    #[test]
    fn delay_counts_only_when_switched_on() {
        let mut p = PanelSettings { delay_s: 7, ..image_tab(PanelSelection::Region) };
        assert_eq!(preset_from_panel(&p, false).delay_s, 0);
        p.delay_on = true;
        assert_eq!(preset_from_panel(&p, false).delay_s, 7);
    }

    #[test]
    fn fixed_size_is_carried() {
        let p = PanelSettings { fixed_w: 640, fixed_h: 480, ..image_tab(PanelSelection::FixedSize) };
        let pr = preset_from_panel(&p, false);
        assert_eq!((pr.width, pr.height), (640, 480));
    }

    #[test]
    fn where_it_goes_sets_copy_save_and_pin() {
        let go = |share, after_copy| {
            let pr = preset_from_panel(&PanelSettings { share, ..image_tab(PanelSelection::Region) }, after_copy);
            (pr.copy, pr.save, pr.pin)
        };
        assert_eq!(go(PanelShare::None, false), (false, false, false));
        assert_eq!(go(PanelShare::Clipboard, false), (true, false, false));
        assert_eq!(go(PanelShare::SaveFolder, false), (false, true, false));
        assert_eq!(go(PanelShare::Pin, false), (false, false, true));
        assert_eq!(go(PanelShare::OpenWith, false), (false, false, false));
        // "Copy after capture" copies whatever else happens.
        assert_eq!(go(PanelShare::SaveFolder, true), (true, true, false));
    }

    #[test]
    fn a_preset_from_the_panel_has_no_hotkey() {
        let pr = preset_from_panel(&PanelSettings::default(), true);
        assert_eq!(pr.combo, Preset::default().combo);
    }
}

#[cfg(target_os = "linux")]
#[test]
fn compact_panel_preserves_native_size_at_one_and_bounds_fractional_scaling() {
    assert_eq!(compact_scale(1.0), 1.0);
    assert_eq!(compact_scale(1.45), 0.8);
    assert_eq!(compact_scale(2.0), 0.8);
}
