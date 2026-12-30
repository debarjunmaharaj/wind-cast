//! Desktop-pinned widget layer (sits directly above the wallpaper, below normal windows).
//! Uses compact per-widget Direct2D layers (~0.78 MB total on 1080p vs ~8.3 MB full-screen;
//! ~42x smaller on 4K) and only repaints a widget when its data signature changes.
//! Empty space outside active widgets is clipped out via window regions so desktop icons
//! remain 100% clickable. In edit mode, dragging moves widgets with magnetic snap guides.
use crate::state::{Act, State};
use crate::ui::{Ctx, Spot, Ui};
use crate::views::skins;
use crate::win;
use wind_cast_compose::{Gfx, Layer};
use wind_cast_core::rect;
use wind_cast_core::skins::{widget_rect, WidgetKind};
use wind_cast_platform::util::{hwnd, id, Monitor};
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::rc::Rc;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::Graphics::Gdi::{CreateRectRgn, SetWindowRgn};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::WinRT::Composition::ICompositorDesktopInterop;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::UI::Composition::Desktop::DesktopWindowTarget;
use windows::UI::Composition::ContainerVisual;
use windows_numerics::Vector3;

struct WidgetSlot {
    layer: Layer,
    spots: Vec<Spot>,
    sig: u64,
    last_rect: (i32, i32, i32, i32),
}

pub struct DesktopLayer {
    pub m: Monitor,
    pub hwnd: isize,
    pub scale: f32,
    _target: DesktopWindowTarget,
    root: ContainerVisual,
    slots: [Option<WidgetSlot>; 5],
    imported: Option<(Layer, Vec<Spot>, u64)>,
    edit_layer: Option<Layer>,
    last_region: Vec<(i32, i32, i32, i32, i32)>,
    pub guides: (Option<f32>, Option<f32>),
}

fn kind_index(k: WidgetKind) -> usize {
    match k {
        WidgetKind::WebLinks => 0,
        WidgetKind::WatermarkClock => 1,
        WidgetKind::PolyMeters => 2,
        WidgetKind::MiniPlayer => 3,
        WidgetKind::FolderDock => 4,
    }
}

fn hash_widget(st: &State, kind: WidgetKind) -> u64 {
    let mut h = DefaultHasher::new();
    let sk = &st.skins;
    (sk.preset as u8, sk.opacity.to_bits(), sk.shadow, sk.polygon_sides, st.pal.dark).hash(&mut h);
    let pl = sk.placement(kind);
    (pl.scale.to_bits(), pl.anchor as u8).hash(&mut h);
    match kind {
        WidgetKind::WebLinks => {
            for l in &sk.web_links {
                (&l.label, &l.target).hash(&mut h);
            }
        }
        WidgetKind::FolderDock => {
            for l in &sk.folder_links {
                (&l.label, &l.target).hash(&mut h);
            }
        }
        WidgetKind::WatermarkClock => {
            (st.now / 60, st.cfg.general.clock as u8, st.look.h24).hash(&mut h);
        }
        WidgetKind::PolyMeters => {
            let cpu = (st.stats.cpu * 100.0).round() as u32;
            let ram = if st.stats.mem_total > 0 { (st.stats.mem_used as f32 / st.stats.mem_total as f32 * 100.0).round() as u32 } else { 0 };
            (cpu, ram, st.stats.recycle_bin).hash(&mut h);
        }
        WidgetKind::MiniPlayer => {
            if let Some(t) = &st.track {
                (&t.title, &t.artist, t.playing, t.now().round() as u64, t.duration.round() as u64).hash(&mut h);
            } else {
                0u8.hash(&mut h);
            }
        }
    }
    h.finish()
}

fn hash_imported(st: &State) -> u64 {
    let mut h = DefaultHasher::new();
    let sk = &st.skins;
    (sk.opacity.to_bits(), sk.shadow, st.now / 60).hash(&mut h);
    let cpu = (st.stats.cpu * 100.0).round() as u32;
    let ram = if st.stats.mem_total > 0 { (st.stats.mem_used as f32 / st.stats.mem_total as f32 * 100.0).round() as u32 } else { 0 };
    (cpu, ram, st.stats.recycle_bin).hash(&mut h);
    if let Some(t) = &st.track {
        (&t.title, &t.artist).hash(&mut h);
    }
    for s in sk.imported.iter().filter(|s| s.enabled) {
        (&s.name, s.x.to_bits(), s.y.to_bits(), s.meters.len()).hash(&mut h);
        for m in &s.meters {
            (&m.text, m.x.to_bits(), m.y.to_bits(), m.font_size.to_bits(), &m.color, &m.action).hash(&mut h);
        }
    }
    h.finish()
}

impl DesktopLayer {
    pub fn new(gfx: &Rc<Gfx>, m: &Monitor, scale: f32) -> Result<DesktopLayer> {
        let h = create_window(m.x, m.y, m.w, m.h)?;
        let c = &gfx.compositor;
        let target = unsafe { c.cast::<ICompositorDesktopInterop>()?.CreateDesktopWindowTarget(hwnd(h), false)? };
        let root = c.CreateContainerVisual()?;
        target.SetRoot(&root)?;
        win::visible(h, true);
        unsafe {
            let _ = SetWindowPos(hwnd(h), Some(HWND_BOTTOM), m.x, m.y, m.w, m.h, SWP_NOACTIVATE | SWP_NOOWNERZORDER);
        }
        Ok(DesktopLayer {
            m: m.clone(),
            hwnd: h,
            scale,
            _target: target,
            root,
            slots: [None, None, None, None, None],
            imported: None,
            edit_layer: None,
            last_region: vec![],
            guides: (None, None),
        })
    }

    pub fn repaint(&mut self, gfx: &Rc<Gfx>, st: &State) -> Result<()> {
        let sw = self.m.w as f32 / self.scale;
        let sh = self.m.h as f32 / self.scale;
        if !st.skins.enabled {
            self.guides = (None, None);
            for slot in &mut self.slots {
                if let Some(s) = slot.take() {
                    let _ = self.root.Children()?.Remove(&s.layer.visual);
                }
            }
            if let Some((l, _, _)) = self.imported.take() {
                let _ = self.root.Children()?.Remove(&l.visual);
            }
            if let Some(l) = self.edit_layer.take() {
                let _ = self.root.Children()?.Remove(&l.visual);
            }
            win::visible(self.hwnd, false);
            return Ok(());
        }
        win::visible(self.hwnd, true);
        let ctx = Ctx { apps: 0, monitor: self.m.id, w: sw, h: sh };
        let mut boxes = Vec::new();
        let kids = self.root.Children()?;

        // Compact per-widget layers — only repaint when visual data signature actually changed.
        for kind in WidgetKind::ALL {
            let idx = kind_index(kind);
            let pl = st.skins.placement(kind);
            if !pl.enabled {
                if let Some(s) = self.slots[idx].take() {
                    let _ = kids.Remove(&s.layer.visual);
                }
                continue;
            }
            let r = widget_rect(kind, pl, sw, sh);
            let px_x = (r.x * self.scale).floor() as i32;
            let px_y = (r.y * self.scale).floor() as i32;
            let px_w = (r.w * self.scale).ceil() as i32;
            let px_h = (r.h * self.scale).ceil() as i32;
            boxes.push((self.m.x + px_x, self.m.y + px_y, self.m.x + px_x + px_w, self.m.y + px_y + px_h, 12));

            let sig = hash_widget(st, kind);
            let rect_key = (px_x, px_y, px_w, px_h);
            if let Some(slot) = &mut self.slots[idx] {
                if slot.last_rect != rect_key {
                    let _ = slot.layer.visual.SetOffset(Vector3 { X: px_x as f32, Y: px_y as f32, Z: 0.0 });
                    slot.last_rect = rect_key;
                }
                if slot.sig == sig {
                    continue;
                }
            } else {
                let layer = gfx.layer()?;
                let _ = layer.visual.SetOffset(Vector3 { X: px_x as f32, Y: px_y as f32, Z: 0.0 });
                let _ = kids.InsertAtTop(&layer.visual);
                self.slots[idx] = Some(WidgetSlot { layer, spots: vec![], sig: 0, last_rect: rect_key });
            }

            if let Some(slot) = &mut self.slots[idx] {
                if slot.sig != sig {
                    let mut spots = Vec::new();
                    let local_r = rect(0.0, 0.0, r.w, r.h);
                    slot.layer.paint(r.w, r.h, self.scale, |p| {
                        let mut ui = Ui::new(p, st, ctx);
                        skins::draw_widget(&mut ui, kind, local_r);
                        spots = ui.out.spots;
                    })?;
                    // Shift hit spots back into screen logical coordinates.
                    for sp in &mut spots {
                        sp.r = sp.r.offset(r.x, r.y);
                    }
                    slot.spots = spots;
                    slot.sig = sig;
                }
            }
        }

        // Optional Rainmeter imported layer (allocated only when at least one skin is active).
        let has_imported = st.skins.imported.iter().any(|s| s.enabled);
        if has_imported {
            let isig = hash_imported(st);
            let needs_paint = self.imported.as_ref().is_none_or(|(_, _, s)| *s != isig);
            if self.imported.is_none() {
                let layer = gfx.layer()?;
                let _ = kids.InsertAtTop(&layer.visual);
                self.imported = Some((layer, vec![], 0));
            }
            if needs_paint {
                if let Some((layer, spots, sig)) = &mut self.imported {
                    let mut new_spots = Vec::new();
                    layer.paint(sw, sh, self.scale, |p| {
                        let mut ui = Ui::new(p, st, ctx);
                        skins::draw_imported_only(&mut ui);
                        new_spots = ui.out.spots;
                    })?;
                    *spots = new_spots;
                    *sig = isig;
                }
            }
        } else if let Some((l, _, _)) = self.imported.take() {
            let _ = kids.Remove(&l.visual);
        }

        // Edit-mode overlay layer exists ONLY while edit mode is active (0 RAM when off).
        if st.skin_edit {
            let el = match self.edit_layer.take() {
                Some(l) => l,
                None => {
                    let l = gfx.layer()?;
                    let _ = kids.InsertAtTop(&l.visual);
                    l
                }
            };
            let guides = self.guides;
            el.paint(sw, sh, self.scale, |p| {
                let mut ui = Ui::new(p, st, ctx);
                skins::draw_edit_overlay(&mut ui, sw, sh, guides);
            })?;
            self.edit_layer = Some(el);
            boxes = vec![(self.m.x, self.m.y, self.m.x + self.m.w, self.m.y + self.m.h, 0)];
        } else if let Some(l) = self.edit_layer.take() {
            let _ = kids.Remove(&l.visual);
        }

        if boxes != self.last_region {
            win::region(self.hwnd, (self.m.x, self.m.y), &boxes);
            self.last_region = boxes;
        }
        unsafe {
            let _ = SetWindowPos(hwnd(self.hwnd), Some(HWND_BOTTOM), self.m.x, self.m.y, self.m.w, self.m.h, SWP_NOACTIVATE | SWP_NOOWNERZORDER);
        }
        Ok(())
    }

    /// Logical canvas size `(w, h)` for this monitor.
    pub fn logical_size(&self) -> (f32, f32) {
        (self.m.w as f32 / self.scale, self.m.h as f32 / self.scale)
    }

    /// Convert desktop pixels to logical widget coordinates.
    pub fn local(&self, sx: i32, sy: i32) -> (f32, f32) {
        ((sx - self.m.x) as f32 / self.scale, (sy - self.m.y) as f32 / self.scale)
    }

    /// Return the action at desktop coordinates `(sx, sy)`, if any widget spot was hit.
    pub fn hit(&self, sx: i32, sy: i32) -> Option<(Act, wind_cast_core::Rect)> {
        let (px, py) = self.local(sx, sy);
        if let Some((_, spots, _)) = &self.imported {
            if let Some(s) = spots.iter().rev().find(|s| s.r.contains(px, py)) {
                return Some((s.act.clone(), s.r));
            }
        }
        for slot in self.slots.iter().rev().flatten() {
            if let Some(s) = slot.spots.iter().rev().find(|s| s.r.contains(px, py)) {
                return Some((s.act.clone(), s.r));
            }
        }
        None
    }

    /// Find which enabled widget bounding box contains `(sx, sy)` (for drag-to-reposition edit mode).
    pub fn hit_widget(&self, st: &State, sx: i32, sy: i32) -> Option<(WidgetKind, wind_cast_core::Rect)> {
        let (sw, sh) = self.logical_size();
        let (px, py) = self.local(sx, sy);
        WidgetKind::ALL.into_iter().rev().find_map(|k| {
            let pl = st.skins.placement(k);
            if !pl.enabled {
                return None;
            }
            let r = widget_rect(k, pl, sw, sh);
            r.contains(px, py).then_some((k, r))
        })
    }
}

impl Drop for DesktopLayer {
    fn drop(&mut self) {
        win::destroy(self.hwnd);
    }
}

fn create_window(x: i32, y: i32, w: i32, h: i32) -> Result<isize> {
    unsafe {
        let hi = GetModuleHandleW(None)?;
        let ex = WS_EX_NOREDIRECTIONBITMAP | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_LAYERED;
        let hw = CreateWindowExW(ex, crate::win::CLASS, w!("wind-cast desktop"), WS_POPUP, x, y, w, h, None, None, Some(hi.into()), None)?;
        let _ = SetLayeredWindowAttributes(hw, COLORREF(0), 255, LWA_ALPHA);
        let _ = SetPropW(hw, w!("NonRudeHWND"), Some(HANDLE(1 as _)));
        let on = BOOL(1);
        let _ = DwmSetWindowAttribute(hw, DWMWA_EXCLUDED_FROM_PEEK, &on as *const _ as _, 4);
        let _ = SetWindowRgn(hw, Some(CreateRectRgn(0, 0, 0, 0)), false);
        Ok(id(hw))
    }
}
