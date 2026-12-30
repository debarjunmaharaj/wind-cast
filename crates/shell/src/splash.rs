//! Sleek translucent startup splash card shown briefly while `Wind-cast` initializes.
//! Uses WinRT Composition + the triangle + title-bar emblem with an animated shimmer bar.
use wind_cast_compose::{Align, Gfx, Layer, TextStyle};
use wind_cast_core::color::{rgb, Color};
use wind_cast_core::rect;
use wind_cast_platform::util::{hwnd, id, monitors};
use std::rc::Rc;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::WinRT::Composition::ICompositorDesktopInterop;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::UI::Composition::Desktop::DesktopWindowTarget;
use windows_numerics::Vector3;

const W: f32 = 340.0;
const H: f32 = 176.0;

pub struct Splash {
    hwnd: isize,
    _target: DesktopWindowTarget,
    _layer: Layer,
    shown_at: Instant,
}

impl Splash {
    pub fn show(gfx: &Rc<Gfx>) -> Option<Splash> {
        let m = monitors().into_iter().next()?;
        let scale = m.scale.max(1.0);
        let pw = (W * scale).round() as i32;
        let ph = (H * scale).round() as i32;
        let x = m.x + (m.w - pw) / 2;
        let y = m.y + (m.h - ph) / 2;

        let h = unsafe {
            let hi = GetModuleHandleW(None).ok()?;
            let ex = WS_EX_NOREDIRECTIONBITMAP | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TOPMOST | WS_EX_LAYERED;
            let hw = CreateWindowExW(ex, crate::win::CLASS, w!("wind-cast splash"), WS_POPUP, x, y, pw, ph, None, None, Some(hi.into()), None).ok()?;
            let _ = SetLayeredWindowAttributes(hw, COLORREF(0), 255, LWA_ALPHA);
            id(hw)
        };

        let c = &gfx.compositor;
        let target = unsafe { c.cast::<ICompositorDesktopInterop>().ok()?.CreateDesktopWindowTarget(hwnd(h), true).ok()? };
        let root = c.CreateContainerVisual().ok()?;
        let layer = gfx.layer().ok()?;
        let accent = rgb(0x5ce0fa);

        layer
            .paint(W, H, scale, |p| {
                // Dark frosted card with crisp specular rim
                let card = rect(2.0, 2.0, W - 4.0, H - 4.0);
                p.fill_gradient(card, 22.0, &[(0.0, rgb(0x131d28).alpha(0.95)), (1.0, rgb(0x0c131c).alpha(0.97))], false);
                p.stroke(card, 22.0, 1.2, rgb(0x82d2fa).alpha(0.38));

                // Wind-cast triangle prism + floating title-bar emblem
                let cx = W * 0.5;
                p.polygon(cx, 54.0, 24.0, 3, -90.0, 3.0, accent, Some(accent.alpha(0.16)));
                p.fill(rect(cx - 22.0, 74.0, 44.0, 5.0), 2.5, Color::WHITE.alpha(0.92));
                p.circle(cx - 17.5, 76.5, 2.2, accent);

                // Title & brand URL
                p.text(
                    wind_cast_core::APP,
                    rect(0.0, 88.0, W, 32.0),
                    TextStyle { size: 22.0, weight: 600, align: Align::Center, color: Color::WHITE.alpha(0.96), wrap: false },
                );
                p.text(
                    wind_cast_core::BRAND_DOMAIN,
                    rect(0.0, 118.0, W, 20.0),
                    TextStyle { size: 12.0, weight: 400, align: Align::Center, color: Color::WHITE.alpha(0.55), wrap: false },
                );

                // Track background for shimmer progress bar
                p.fill(rect(64.0, 148.0, W - 128.0, 4.0), 2.0, Color::WHITE.alpha(0.12));
            })
            .ok()?;

        // Compositor-driven progress bar sweep
        let bar = c.CreateSpriteVisual().ok()?;
        bar.SetBrush(&c.CreateColorBrushWithColor(wind_cast_compose::glass::ui_color(accent)).ok()?).ok()?;
        bar.SetSize(windows_numerics::Vector2 { X: 84.0 * scale, Y: 4.0 * scale }).ok()?;
        bar.SetOffset(Vector3 { X: 64.0 * scale, Y: 148.0 * scale, Z: 0.0 }).ok()?;
        let anim = c.CreateScalarKeyFrameAnimation().ok()?;
        anim.InsertKeyFrame(0.0, 64.0 * scale).ok()?;
        anim.InsertKeyFrame(1.0, (W - 64.0 - 84.0) * scale).ok()?;
        anim.SetDuration(wind_cast_compose::glass::span(Duration::from_millis(900))).ok()?;
        anim.SetIterationBehavior(windows::UI::Composition::AnimationIterationBehavior::Forever).ok()?;
        bar.StartAnimation(h!("Offset.X"), &anim).ok()?;

        root.Children().ok()?.InsertAtTop(&layer.visual).ok()?;
        root.Children().ok()?.InsertAtTop(&bar).ok()?;
        target.SetRoot(&root).ok()?;
        crate::win::visible(h, true);
        let _ = wind_cast_compose::glass::fade(&root, Some(0.0), 1.0, Duration::from_millis(160), Duration::ZERO);

        Some(Splash { hwnd: h, _target: target, _layer: layer, shown_at: Instant::now() })
    }

    /// True once the splash card has been visible long enough (~750 ms) to feel intentional.
    pub fn ready_to_close(&self) -> bool {
        self.shown_at.elapsed() >= Duration::from_millis(750)
    }
}

impl Drop for Splash {
    fn drop(&mut self) {
        crate::win::destroy(self.hwnd);
    }
}
