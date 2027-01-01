use super::*;
use egui::{Color32, RichText, Vec2};
use library::Library;
const MINT: Color32 = Color32::from_rgb(90, 232, 201);
pub fn sample() -> String {
    r"C:\Program Files\Tt\TT RGB PLUS\Images\Default\MP4\1110x540\Pixel Game.mp4".into()
}
struct App {
    tray: Option<tray::Controls>,
    exiting: bool,
    lib: Library,
    drag: Option<usize>,
    error: String,
    shared: Arc<Shared>,
    thread: Option<std::thread::JoinHandle<()>>,
    tex: Option<egui::TextureHandle>,
    pending: Option<bool>,
    live: bool,
}
impl App {
    fn queue(&mut self, mode: Option<bool>) {
        self.pending = mode;
        self.shared.stop.store(true, Ordering::Relaxed);
        *self.shared.status.lock().unwrap() = if mode.is_some() {
            "正在加载…"
        } else {
            "已停止"
        }
        .into();
    }
    fn library(&mut self, u: &mut egui::Ui) {
        u.horizontal(|u| {
            u.strong(format!("视频库  ·  {}", self.lib.videos.len()));
            if u.button("＋  批量导入").clicked()
                && let Some(paths) = rfd::FileDialog::new()
                    .add_filter(
                        "视频",
                        &[
                            "mp4", "mov", "mkv", "avi", "webm", "gif", "m4v", "ts", "wmv", "flv",
                        ],
                    )
                    .pick_files()
            {
                let group = self
                    .lib
                    .videos
                    .get(self.lib.selected)
                    .map(|v| v.group.clone())
                    .filter(|g| g != "原厂示例")
                    .unwrap_or("默认".into());
                let mut first = None;
                for p in paths {
                    self.lib.insert(p.display().to_string(), group.clone());
                    first.get_or_insert(self.lib.selected);
                }
                if let Some(i) = first {
                    self.lib.selected = i;
                    self.queue(Some(false))
                }
            }
        });
        u.weak("拖动左侧手柄排序，双击视频预览");
        let current = self.shared.current.lock().unwrap().clone();
        let mut target = None;
        let mut pick = None;
        egui::ScrollArea::vertical()
            .id_salt("items")
            .max_height((u.available_height() - 265.).max(140.))
            .auto_shrink([false, false])
            .show(u, |u| {
                for (i, v) in self.lib.videos.iter().enumerate() {
                    let row = u.horizontal(|u| {
                        let h = u
                            .add(egui::Label::new("☰").sense(egui::Sense::drag()))
                            .on_hover_cursor(egui::CursorIcon::Grab);
                        if h.drag_started() {
                            self.drag = Some(i)
                        }
                        let name = if v.path == current && self.thread.is_some() {
                            format!("▶  {}", v.name)
                        } else {
                            v.name.clone()
                        };
                        u.vertical(|u| {
                            let r = u
                                .add(
                                    egui::Button::new(RichText::new(name).color(
                                        if self.lib.selected == i {
                                            MINT
                                        } else {
                                            Color32::WHITE
                                        },
                                    ))
                                    .truncate()
                                    .frame(false),
                                )
                                .on_hover_text(&v.path);
                            if r.clicked() || r.double_clicked() {
                                pick = Some((i, r.double_clicked()))
                            }
                            u.add(
                                egui::Label::new(
                                    RichText::new(format!("{}   /   {}", i + 1, v.group))
                                        .size(13.)
                                        .weak(),
                                )
                                .truncate(),
                            );
                        });
                    });
                    if self.drag.is_some()
                        && u.input(|i| i.pointer.hover_pos())
                            .is_some_and(|p| row.response.rect.expand(4.).contains(p))
                    {
                        target = Some(i);
                        u.painter().hline(
                            row.response.rect.x_range(),
                            row.response.rect.bottom(),
                            (2., MINT),
                        );
                    }
                    u.separator();
                }
            });
        if u.input(|i| i.pointer.any_released())
            && let Some(i) = self.drag.take()
            && let Some(j) = target
        {
            self.lib.reorder(i, j)
        }
        if let Some((i, preview)) = pick {
            self.lib.selected = i;
            if preview {
                self.queue(Some(false))
            }
        }
        u.separator();
        let i = self.lib.selected;
        let groups = self
            .lib
            .videos
            .iter()
            .map(|v| v.group.clone())
            .collect::<std::collections::BTreeSet<_>>();
        if let Some(v) = self.lib.videos.get_mut(i) {
            u.label("显示名称");
            u.text_edit_singleline(&mut v.name);
            u.horizontal(|u| {
                u.label("分组");
                egui::ComboBox::from_id_salt("group")
                    .selected_text("选择已有组")
                    .show_ui(u, |u| {
                        for g in groups {
                            u.selectable_value(&mut v.group, g.clone(), g);
                        }
                    });
            });
            u.add(egui::TextEdit::singleline(&mut v.group).hint_text("输入新组名即可创建"));
            u.horizontal(|u| {
                if u.button("上移").clicked() && i > 0 {
                    self.lib.reorder(i, i - 1)
                }
                if u.button("下移").clicked() && i + 1 < self.lib.videos.len() {
                    self.lib.reorder(i, i + 1)
                }
                if u.button("移出列表")
                    .on_hover_text("保留磁盘上的视频文件")
                    .clicked()
                {
                    self.lib.videos.remove(i);
                    self.lib.selected = i.min(self.lib.videos.len().saturating_sub(1));
                    self.tex = None;
                    self.queue(None)
                }
            });
        }
        u.weak("修改列表后点播放或预览应用新顺序");
    }
}
impl Drop for App {
    fn drop(&mut self) {
        self.queue(None);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}
impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        if let Some(tray) = &self.tray {
            if tray.quit.load(Ordering::Relaxed) {
                self.exiting = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close)
            }
            if !self.exiting && ctx.input(|i| i.viewport().close_requested()) {
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                tray.hide()
            }
        }
        if self.thread.as_ref().is_some_and(|t| t.is_finished()) {
            self.thread = None
        }
        if self.thread.is_none()
            && let Some(live) = self.pending.take()
        {
            self.live = live;
            self.shared = Default::default();
            let s = self.shared.clone();
            let c = ctx.clone();
            let files = self.lib.list();
            let fit = self.lib.fit;
            *s.style.lock().unwrap() = self.lib.look;
            self.thread = Some(std::thread::spawn(move || {
                if let Err(e) = play(files, fit, live, s.clone(), Some(c.clone())) {
                    *s.status.lock().unwrap() = format!("播放失败   {e}");
                    c.request_repaint();
                }
            }))
        }
        ctx.request_repaint_after(Duration::from_millis(250));
        let hidden = self.tray.as_ref().is_some_and(|tray| !tray.visible());
        self.shared.hide_preview.store(hidden, Ordering::Relaxed);
        // Do not hold the mailbox lock during GPU texture updates.
        let image = self.shared.frame.lock().unwrap().take();
        if let Some(img) = image.filter(|_| !hidden) {
            self.shared.timing.preview.mark();
            if let Some(t) = &mut self.tex {
                t.set(img, Default::default())
            } else {
                self.tex = Some(ctx.load_texture("video", img, Default::default()))
            }
        }
        let old = self.lib.clone();
        egui::SidePanel::left("library")
            .default_width(295.)
            .width_range(265.0..=420.0)
            .frame(
                egui::Frame::new()
                    .fill(Color32::from_rgb(24, 32, 44))
                    .inner_margin(16),
            )
            .show(ctx, |u| {
                u.spacing_mut().item_spacing = Vec2::new(7., 9.);
                self.library(u)
            });
        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(Color32::from_rgb(13, 19, 28))
                    .inner_margin(18),
            )
            .show(ctx, |u| {
                egui::ScrollArea::vertical().show(u, |u| {
                    u.spacing_mut().item_spacing = Vec2::new(8., 9.);
                    u.horizontal(|u| {
                        u.label(
                            RichText::new("TT 副屏播放器")
                                .size(23.)
                                .strong()
                                .color(MINT),
                        );
                        u.label("1110 × 540");
                        u.with_layout(egui::Layout::right_to_left(egui::Align::Center), |u| {
                            if u.button("退出程序").clicked() {
                                self.exiting = true;
                                ctx.send_viewport_cmd(egui::ViewportCommand::Close)
                            }
                            u.weak("× 收到托盘");
                        });
                    });
                    let w = u
                        .available_width()
                        .min((ctx.screen_rect().height() - 380.).max(240.) * 1110. / 540.);
                    let size = Vec2::new(w, w * 540. / 1110.);
                    u.vertical_centered(|u| {
                        if let Some(t) = &self.tex {
                            u.image((t.id(), size));
                        } else {
                            u.allocate_ui_with_layout(
                                size,
                                egui::Layout::centered_and_justified(egui::Direction::TopDown),
                                |u| {
                                    u.label("请从左侧导入本地视频");
                                },
                            );
                        }
                    });
                    u.label(
                        RichText::new(self.shared.status.lock().unwrap().clone())
                            .color(MINT)
                            .size(14.),
                    );
                    let now = self.shared.current.lock().unwrap().clone();
                    if let Some(v) = self.lib.videos.iter().find(|v| v.path == now) {
                        u.add(
                            egui::Label::new(format!("当前    {}   /   {}", v.group, v.name))
                                .truncate(),
                        );
                    }
                    u.horizontal_wrapped(|u| {
                        if u.add_enabled(
                            !self.lib.videos.is_empty(),
                            egui::Button::new(RichText::new("播放到机箱屏").color(Color32::BLACK))
                                .fill(MINT),
                        )
                        .clicked()
                        {
                            self.queue(Some(true))
                        }
                        if u.add_enabled(!self.lib.videos.is_empty(), egui::Button::new("预览"))
                            .clicked()
                        {
                            self.queue(Some(false))
                        }
                        if u.button("停止").clicked() {
                            self.queue(None)
                        }
                        u.separator();
                        u.selectable_value(&mut self.lib.cycle, false, "单片循环");
                        u.selectable_value(&mut self.lib.cycle, true, "组内循环");
                    });
                    u.separator();
                    u.horizontal_wrapped(|u| {
                        u.label("画面适配");
                        for (i, n) in ["居中裁切", "完整显示", "拉伸铺满", "原尺寸居中"]
                            .iter()
                            .enumerate()
                        {
                            u.selectable_value(&mut self.lib.fit, i, *n);
                        }
                    });
                    u.horizontal_wrapped(|u| {
                        u.label("监控位置");
                        for (i, n) in ["顶部", "底部", "竖排靠左", "竖排靠右", "隐藏"]
                            .iter()
                            .enumerate()
                        {
                            u.selectable_value(&mut self.lib.look.pos, i, *n);
                        }
                    });
                    u.horizontal_wrapped(|u| {
                        u.label("文字颜色");
                        u.checkbox(&mut self.lib.look.auto, "自适应")
                            .on_hover_text("根据每组文字下的视频亮度切换深浅色");
                        for c in [
                            [255, 255, 255],
                            [15, 18, 25],
                            [120, 229, 255],
                            [74, 248, 193],
                            [255, 202, 92],
                            [255, 130, 152],
                            [193, 160, 255],
                        ] {
                            if u.add(
                                egui::Button::new("")
                                    .fill(Color32::from_rgb(c[0], c[1], c[2]))
                                    .min_size(Vec2::splat(24.)),
                            )
                            .clicked()
                            {
                                self.lib.look.auto = false;
                                self.lib.look.color = c
                            }
                        }
                        u.label("自选");
                        if u.color_edit_button_srgb(&mut self.lib.look.color).changed() {
                            self.lib.look.auto = false
                        }
                    });
                    u.horizontal_wrapped(|u| {
                        u.spacing_mut().slider_width = 80.;
                        for (i, name) in ["CPU", "GPU", "RAM"].iter().enumerate() {
                            u.label(*name);
                            u.add(
                                egui::Slider::new(&mut self.lib.look.scale[i], 50..=145)
                                    .suffix("%"),
                            );
                        }
                        if u.button("还原").clicked() {
                            self.lib.look = Default::default()
                        }
                    });
                    if !self.error.is_empty() {
                        u.colored_label(Color32::LIGHT_RED, &self.error);
                    }
                });
            });
        if old != self.lib {
            *self.shared.style.lock().unwrap() = self.lib.look;
            if (old.fit != self.lib.fit || old.cycle != self.lib.cycle) && self.thread.is_some() {
                self.queue(Some(self.live))
            }
            self.error = self
                .lib
                .persist()
                .err()
                .map(|e| format!("保存失败 {e}"))
                .unwrap_or_default();
        }
    }
}
pub fn launch() -> R<()> {
    let opt = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1190., 800.])
            .with_min_inner_size([1000., 670.]),
        ..Default::default()
    };
    let ui_font = runtime::ui_font()?;
    let result = eframe::run_native(
        "TT 副屏播放器  /  TT Screen Player",
        opt,
        Box::new(move |cc| {
            let mut fonts = egui::FontDefinitions::default();
            fonts
                .font_data
                .insert("zh".into(), egui::FontData::from_owned(ui_font).into());
            fonts
                .families
                .get_mut(&egui::FontFamily::Proportional)
                .unwrap()
                .insert(0, "zh".into());
            cc.egui_ctx.set_fonts(fonts);
            cc.egui_ctx.style_mut(|s| {
                s.spacing.button_padding = Vec2::new(10., 6.);
                s.override_font_id = Some(egui::FontId::proportional(15.));
                s.visuals.selection.bg_fill = Color32::from_rgb(19, 97, 99);
            });
            let lib = Library::load()?;
            let start = !lib.videos.is_empty();
            Ok(Box::new(App {
                tray: tray::Controls::new(cc),
                exiting: false,
                lib,
                drag: None,
                error: String::new(),
                shared: Default::default(),
                thread: None,
                tex: None,
                pending: start.then(|| std::env::args().any(|x| x == "--live")),
                live: false,
            }))
        }),
    );
    if let Err(e) = result {
        let _ = save("error.log", e.to_string().as_bytes());
        return Err(e.to_string().into());
    }
    Ok(())
}
