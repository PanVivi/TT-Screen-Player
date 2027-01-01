use super::*;
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use tray_icon::{
    MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent,
    menu::{Menu, MenuEvent, MenuItem},
};
#[link(name = "user32")]
unsafe extern "system" {
    fn ShowWindow(h: isize, cmd: i32) -> i32;
    fn IsWindowVisible(h: isize) -> i32;
    fn IsIconic(h: isize) -> i32;
    fn SetForegroundWindow(h: isize) -> i32;
}
fn show(h: isize) {
    unsafe {
        ShowWindow(h, 9);
        SetForegroundWindow(h);
    }
}
pub struct Controls {
    _icon: TrayIcon,
    h: isize,
    pub quit: Arc<AtomicBool>,
}
impl Controls {
    pub fn visible(&self) -> bool {
        unsafe { IsWindowVisible(self.h) != 0 && IsIconic(self.h) == 0 }
    }
    pub fn hide(&self) {
        unsafe {
            ShowWindow(self.h, 0);
        }
    }
    pub fn new(cc: &eframe::CreationContext<'_>) -> Option<Self> {
        let RawWindowHandle::Win32(w) = cc.window_handle().ok()?.as_raw() else {
            return None;
        };
        let h = w.hwnd.get();
        let menu = Menu::new();
        let open = MenuItem::new("打开 TT 副屏播放器", true, None);
        let exit = MenuItem::new("退出并停止投屏", true, None);
        menu.append(&open).ok()?;
        menu.append(&exit).ok()?;
        let mut bytes = vec![];
        for y in 0..32 {
            for x in 0..32 {
                let edge = (4..28).contains(&x)
                    && (5..24).contains(&y)
                    && (!(7..25).contains(&x) || !(8..21).contains(&y));
                let stand = (10..22).contains(&x) && (25..28).contains(&y);
                bytes.extend(if edge || stand {
                    [66, 245, 206, 255]
                } else if (5..27).contains(&x) && (6..23).contains(&y) {
                    [13, 27, 39, 255]
                } else {
                    [0, 0, 0, 0]
                });
            }
        }
        let icon = TrayIconBuilder::new()
            .with_icon(tray_icon::Icon::from_rgba(bytes, 32, 32).ok()?)
            .with_tooltip("TT 副屏播放器 · TT Screen Player")
            .with_menu(Box::new(menu))
            .with_menu_on_left_click(false)
            .build()
            .ok()?;
        let quit = Arc::new(AtomicBool::new(false));
        let q = quit.clone();
        let ctx = cc.egui_ctx.clone();
        let exit_id = exit.id().clone();
        MenuEvent::set_event_handler(Some(move |e: MenuEvent| {
            if e.id == exit_id {
                q.store(true, Ordering::Relaxed);
            }
            show(h);
            ctx.request_repaint();
        }));
        let ctx = cc.egui_ctx.clone();
        TrayIconEvent::set_event_handler(Some(move |e: TrayIconEvent| {
            if matches!(
                e,
                TrayIconEvent::Click {
                    button: MouseButton::Left,
                    button_state: MouseButtonState::Up,
                    ..
                }
            ) {
                show(h);
                ctx.request_repaint();
            }
        }));
        Some(Self {
            _icon: icon,
            h,
            quit,
        })
    }
}
