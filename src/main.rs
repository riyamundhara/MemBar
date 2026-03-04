// src/main.rs
mod memory;

use eframe::{egui, NativeOptions};
use memory::{get_memory_info, MemoryData};
use tray_icon::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use std::sync::{Arc, Mutex};
use std::sync::atomic::{AtomicBool, Ordering};

fn main() -> Result<(), eframe::Error> {
    let memory_data = Arc::new(Mutex::new(get_memory_info()));
    let memory_data_clone = Arc::clone(&memory_data);
    
    // Start a background thread to update memory data
    std::thread::spawn(move || {
        loop {
            std::thread::sleep(std::time::Duration::from_secs(2));
            if let Some(data) = get_memory_info() {
                *memory_data_clone.lock().unwrap() = Some(data);
            }
        }
    });

    let options = NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_decorations(false) // borderless, dropdown-like
            .with_always_on_top()
            .with_inner_size([360.0, 240.0])
            // Give the hidden window a deterministic initial position so it doesn't
            // first-appear centered before we can move it on click.
            .with_position([1200.0, 28.0])
            .with_transparent(true)
            .with_resizable(false)
            .with_visible(false)
            .with_taskbar(false), // Prevent showing in dock/taskbar
        event_loop_builder: Some(Box::new(|builder| {
            #[cfg(target_os = "macos")]
            {
                use winit::platform::macos::{ActivationPolicy, EventLoopBuilderExtMacOS};
                builder.with_activation_policy(ActivationPolicy::Accessory);
            }
        })),
        centered: false,
        ..Default::default()
    };

    eframe::run_native(
        "MemBar",
        options,
        Box::new(move |_cc| {
            // Create tray icon with initial memory text
            let initial_text = if let Some(data) = &*memory_data.lock().unwrap() {
                format_menu_text(data)
            } else {
                "-- GB".to_string()
            };
            
            // Use the project logo for the tray icon (fallbacks to a transparent icon on error).
            let icon_image = create_tray_icon();
            
            let _tray_icon = TrayIconBuilder::new()
                .with_icon(icon_image)
                .with_title(&initial_text)
                .with_tooltip("MemBar")
                // Left click should toggle our dropdown, not show a tray menu.
                .with_menu_on_left_click(false)
                .build()
                .unwrap();

            // Use egui context to control the viewport from tray events.
            // This avoids relying on eframe calling `update` while the viewport is hidden.
            let egui_ctx = _cc.egui_ctx.clone();
            let visible_flag = Arc::new(AtomicBool::new(false));
            let last_click: Arc<Mutex<Option<(tray_icon::Rect, tray_icon::dpi::PhysicalPosition<f64>)>>> =
                Arc::new(Mutex::new(None));

            // Use tray-icon's event handler so clicks wake us immediately.
            // Note: set_event_handler can only be set once per process.
            {
                let egui_ctx = egui_ctx.clone();
                let visible_flag = Arc::clone(&visible_flag);
                let last_click = Arc::clone(&last_click);
                TrayIconEvent::set_event_handler(Some(move |event| {
                    if let TrayIconEvent::Click {
                        rect,
                        position,
                        button,
                        button_state,
                        ..
                    } = event
                    {
                        // Only act on Left mouse down. A full click can emit Down + Up, and
                        // toggling on both makes the panel appear to "not open".
                        if button == MouseButton::Left && button_state == MouseButtonState::Down {
                            *last_click.lock().unwrap() = Some((rect, position));
                            let next = !visible_flag.load(Ordering::Relaxed);
                            visible_flag.store(next, Ordering::Relaxed);

                            if next {
                                // Center-align the dropdown under the click location.
                                let ppp = egui_ctx.pixels_per_point() as f64;
                                let w = 360.0_f64;

                                let anchor_x = if position.x.is_finite() {
                                    position.x / ppp
                                } else {
                                    (rect.position.x + (rect.size.width as f64) / 2.0) / ppp
                                };
                                let icon_y_bottom = (rect.position.y + (rect.size.height as f64)) / ppp;

                                let x = anchor_x - (w / 2.0);
                                let y = icon_y_bottom + 2.0;

                                egui_ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(
                                    egui::pos2(x as f32, y as f32),
                                ));
                                egui_ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
                                egui_ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
                            } else {
                                egui_ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
                            }

                            // Ensure a render happens quickly after showing.
                            egui_ctx.request_repaint();
                        }
                    }
                }));
            }

            Box::new(MyApp::new(memory_data, _tray_icon, visible_flag))
        }),
    )
}

fn format_menu_text(data: &MemoryData) -> String {
    let used_gb = data.used as f64 / 1_073_741_824.0;
    format!("{:.0} GB", used_gb)
}

fn create_minimal_icon() -> tray_icon::Icon {
    // Create a minimal 1x1 transparent icon (title will show the text)
    let size = 1;
    let rgba = vec![0, 0, 0, 0]; // Transparent pixel
    tray_icon::Icon::from_rgba(rgba, size, size).expect("Failed to create icon")
}

fn create_tray_icon() -> tray_icon::Icon {
    // Keep the tray icon small so it renders well in the macOS menu bar.
    const TARGET_SIZE: u32 = 18;
    const LOGO_BYTES: &[u8] = include_bytes!("../logo.png");

    let Ok(image) = image::load_from_memory(LOGO_BYTES) else {
        return create_minimal_icon();
    };

    let resized = image.resize(
        TARGET_SIZE,
        TARGET_SIZE,
        image::imageops::FilterType::Lanczos3,
    );
    let resized = resized.to_rgba8();

    let mut canvas = image::RgbaImage::from_pixel(TARGET_SIZE, TARGET_SIZE, image::Rgba([0, 0, 0, 0]));
    let offset_x = ((TARGET_SIZE as i32 - resized.width() as i32) / 2).max(0) as i64;
    let offset_y = ((TARGET_SIZE as i32 - resized.height() as i32) / 2).max(0) as i64;
    image::imageops::overlay(&mut canvas, &resized, offset_x, offset_y);

    tray_icon::Icon::from_rgba(canvas.into_raw(), TARGET_SIZE, TARGET_SIZE)
        .unwrap_or_else(|_| create_minimal_icon())
}

struct MyApp {
    memory_data_ref: Arc<Mutex<Option<MemoryData>>>,
    last_update: std::time::Instant,
    tray_icon: tray_icon::TrayIcon,
    window_visible: bool,
    visible_flag: Arc<AtomicBool>,
    shown_at: Option<std::time::Instant>,
    focused_since_show: bool,
    #[cfg(target_os = "macos")]
    blur_installed: bool,
}

impl MyApp {
    fn new(
        memory_data_ref: Arc<Mutex<Option<MemoryData>>>,
        tray_icon: tray_icon::TrayIcon,
        visible_flag: Arc<AtomicBool>,
    ) -> Self {
        Self {
            memory_data_ref,
            last_update: std::time::Instant::now(),
            tray_icon,
            window_visible: false,
            visible_flag,
            shown_at: None,
            focused_since_show: false,
            #[cfg(target_os = "macos")]
            blur_installed: false,
        }
    }
}

impl eframe::App for MyApp {
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        // Transparent window background for the glass effect.
        [0.0, 0.0, 0.0, 0.0]
    }

    fn update(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        // Only keep the UI "hot" when the dropdown is visible.
        // When hidden, repaint infrequently just to update the tray title.
        if self.window_visible {
            ctx.request_repaint_after(std::time::Duration::from_millis(100));
        } else {
            ctx.request_repaint_after(std::time::Duration::from_secs(2));
        }

        // Apply desired visibility (set by tray event thread).
        // Sync local state from the tray click handler.
        let now_visible = self.visible_flag.load(Ordering::Relaxed);
        if now_visible != self.window_visible {
            self.window_visible = now_visible;
            if self.window_visible {
                self.shown_at = Some(std::time::Instant::now());
                self.focused_since_show = false;
            } else {
                self.shown_at = None;
                self.focused_since_show = false;
            }
        }

        // When the dropdown becomes visible, install a real macOS blur backdrop once.
        #[cfg(target_os = "macos")]
        if self.window_visible && !self.blur_installed {
            if macos_blur::install_blur_backdrop(frame) {
                self.blur_installed = true;
            }
        }
        
        // Intercept window close events - just hide instead of closing
        if ctx.input(|i| i.viewport().close_requested()) {
            self.visible_flag.store(false, Ordering::Relaxed);
            self.window_visible = false;
            self.shown_at = None;
            self.focused_since_show = false;
            ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
        }

        // Track focus, and only auto-hide after we've actually been focused once.
        // This prevents immediate hide on show when focus hasn't settled yet.
        if self.window_visible {
            let focused = ctx.input(|i| i.viewport().focused);
            if focused == Some(true) {
                self.focused_since_show = true;
            }

            let grace_ok = self
                .shown_at
                .map(|t| t.elapsed() > std::time::Duration::from_millis(250))
                .unwrap_or(true);

            if grace_ok && self.focused_since_show && focused == Some(false) {
                self.visible_flag.store(false, Ordering::Relaxed);
                self.window_visible = false;
                self.shown_at = None;
                self.focused_since_show = false;
                ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
            }
        }
        
        // Update tray icon text periodically
        if self.last_update.elapsed() >= std::time::Duration::from_secs(2) {
            if let Some(data) = &*self.memory_data_ref.lock().unwrap() {
                let text = format_menu_text(data);
                self.tray_icon.set_title(Some(&text));
            }
            self.last_update = std::time::Instant::now();
        }

        // When hidden, avoid building the full UI every frame.
        if !self.window_visible {
            return;
        }

        let memory_data = self.memory_data_ref.lock().unwrap().clone();

        egui::CentralPanel::default()
            .frame(egui::Frame::none())
            .show(ctx, |ui| {
            // Glass background panel.
            let rect = ui.max_rect();
            let rounding = egui::Rounding::same(12.0);
            
            // Use a very transparent black overlay to darken the underlying blur
            // without hiding it. The NSVisualEffectView (HUDWindow) provides the blur.
            ui.painter().rect_filled(
                rect,
                rounding,
                egui::Color32::from_rgba_unmultiplied(10, 10, 10, 40),
            );
            
            // Subtle border
            ui.painter().rect_stroke(
                rect,
                rounding,
                egui::Stroke::new(1.0, egui::Color32::from_rgba_unmultiplied(255, 255, 255, 20)),
            );

            ui.add_space(15.0);
            
            ui.horizontal(|ui| {
                ui.add_space(15.0);
                ui.label(
                    egui::RichText::new("🖥 Memory")
                        .size(16.0)
                        .color(egui::Color32::from_rgb(180, 180, 180))
                );

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.add_space(12.0);
                    if ui
                        .add(
                            egui::Button::new(
                                egui::RichText::new("Quit")
                                    .size(12.0)
                                    .color(egui::Color32::from_rgb(220, 220, 220)),
                            )
                            .fill(egui::Color32::from_rgba_unmultiplied(255, 255, 255, 18))
                            .rounding(egui::Rounding::same(8.0)),
                        )
                        .clicked()
                    {
                        std::process::exit(0);
                    }
                });
            });
            
            ui.add_space(10.0);

            if let Some(data) = memory_data {
                let byte_formatter = |bytes: u64| {
                    if bytes >= 1_073_741_824 {
                        format!("{:.2} GB", bytes as f64 / 1_073_741_824.0)
                    } else if bytes >= 1_048_576 {
                        format!("{:.0} MB", bytes as f64 / 1_048_576.0)
                    } else {
                        format!("{} B", bytes)
                    }
                };

                // Main percentage display
                ui.horizontal(|ui| {
                    ui.add_space(15.0);
                    
                    // Left side: text info
                    ui.vertical(|ui| {
                        ui.label(
                            egui::RichText::new(format!("{:.1}%", data.usage_percentage() * 100.0))
                                .size(48.0)
                                .color(egui::Color32::WHITE)
                                .strong()
                        );
                        
                        ui.add_space(5.0);
                        
                        ui.label(
                            egui::RichText::new(format!(
                                "{} / {}",
                                byte_formatter(data.used),
                                byte_formatter(data.total)
                            ))
                            .size(16.0)
                            .color(egui::Color32::from_rgb(160, 160, 160))
                        );
                        
                        ui.add_space(15.0);
                        
                        // Pressure and Swap
                        ui.horizontal(|ui| {
                            ui.add(egui::Label::new(
                                egui::RichText::new(format!("Pressure {:.0}%", data.pressure))
                                    .size(13.0)
                                    .color(egui::Color32::from_rgb(140, 140, 140))
                            ).wrap(false));
                            
                            ui.add_space(10.0);
                            
                            ui.add(egui::Label::new(
                                egui::RichText::new(format!("Swap {}", byte_formatter(data.swap_used)))
                                    .size(13.0)
                                    .color(egui::Color32::from_rgb(140, 140, 140))
                            ).wrap(false));
                        });
                    });
                    
                    ui.add_space(20.0);
                    
                    // Right side: circular chart
                    let chart_size = 100.0;
                    let (response, painter) = ui.allocate_painter(
                        egui::vec2(chart_size, chart_size),
                        egui::Sense::hover()
                    );
                    
                    let center = response.rect.center();
                    let radius = chart_size / 2.0 - 5.0;
                    let inner_radius = radius * 0.65;
                    
                    // Draw circular segments
                    let active_pct = data.active_percentage();
                    let wired_pct = data.wired_percentage();
                    let compressed_pct = data.compressed_percentage();
                    
                    let active_color = egui::Color32::from_rgb(100, 100, 255);
                    let wired_color = egui::Color32::from_rgb(100, 200, 200);
                    let compressed_color = egui::Color32::from_rgb(120, 220, 255);
                    
                    draw_donut_segment(&painter, center, inner_radius, radius, 0.0, active_pct, active_color);
                    draw_donut_segment(&painter, center, inner_radius, radius, active_pct, active_pct + wired_pct, wired_color);
                    draw_donut_segment(&painter, center, inner_radius, radius, active_pct + wired_pct, active_pct + wired_pct + compressed_pct, compressed_color);
                });
                
                ui.add_space(20.0);
                
                // Memory breakdown
                ui.horizontal(|ui| {
                    ui.add_space(15.0);
                    
                    // Active
                    ui.vertical(|ui| {
                        ui.horizontal(|ui| {
                            ui.add(egui::widgets::Label::new(
                                egui::RichText::new("●")
                                    .size(16.0)
                                    .color(egui::Color32::from_rgb(100, 100, 255))
                            ));
                            ui.label(
                                egui::RichText::new("Active")
                                    .size(12.0)
                                    .color(egui::Color32::from_rgb(180, 180, 200))
                            );
                        });
                        ui.label(
                            egui::RichText::new(format!("{:.0}% • {}", data.active_percentage() * 100.0, byte_formatter(data.active)))
                                .size(14.0)
                                .color(egui::Color32::WHITE)
                                .strong()
                        );
                    });
                    
                    ui.add_space(15.0);
                    
                    // Wired
                    ui.vertical(|ui| {
                        ui.horizontal(|ui| {
                            ui.add(egui::widgets::Label::new(
                                egui::RichText::new("●")
                                    .size(16.0)
                                    .color(egui::Color32::from_rgb(100, 200, 200))
                            ));
                            ui.label(
                                egui::RichText::new("Wired")
                                    .size(12.0)
                                    .color(egui::Color32::from_rgb(180, 180, 200))
                            );
                        });
                        ui.label(
                            egui::RichText::new(format!("{:.0}% • {}", data.wired_percentage() * 100.0, byte_formatter(data.wired)))
                                .size(14.0)
                                .color(egui::Color32::WHITE)
                                .strong()
                        );
                    });
                    
                    ui.add_space(15.0);
                    
                    // Compressed
                    ui.vertical(|ui| {
                        ui.horizontal(|ui| {
                            ui.add(egui::widgets::Label::new(
                                egui::RichText::new("●")
                                    .size(16.0)
                                    .color(egui::Color32::from_rgb(120, 220, 255))
                            ));
                            ui.label(
                                egui::RichText::new("Compressed")
                                    .size(12.0)
                                    .color(egui::Color32::from_rgb(180, 180, 200))
                            );
                        });
                        ui.label(
                            egui::RichText::new(format!("{:.0}% • {}", data.compressed_percentage() * 100.0, byte_formatter(data.compressed)))
                                .size(14.0)
                                .color(egui::Color32::WHITE)
                                .strong()
                        );
                    });
                });
                
                ui.add_space(10.0);
                
            } else {
                ui.label("Loading...");
            }
        });
    }
}

fn draw_donut_segment(
    painter: &egui::Painter,
    center: egui::Pos2,
    inner_radius: f32,
    outer_radius: f32,
    start_pct: f64,
    end_pct: f64,
    color: egui::Color32,
) {
    use std::f32::consts::PI;
    
    let start_angle = (start_pct * 2.0 * PI as f64) as f32 - PI / 2.0;
    let end_angle = (end_pct * 2.0 * PI as f64) as f32 - PI / 2.0;
    
    let steps = 32;
    let angle_step = (end_angle - start_angle) / steps as f32;
    
    for i in 0..steps {
        let a1 = start_angle + angle_step * i as f32;
        let a2 = start_angle + angle_step * (i + 1) as f32;
        
        let p1_outer = center + egui::vec2(a1.cos() * outer_radius, a1.sin() * outer_radius);
        let p2_outer = center + egui::vec2(a2.cos() * outer_radius, a2.sin() * outer_radius);
        let p1_inner = center + egui::vec2(a1.cos() * inner_radius, a1.sin() * inner_radius);
        let p2_inner = center + egui::vec2(a2.cos() * inner_radius, a2.sin() * inner_radius);
        
        painter.add(egui::Shape::convex_polygon(
            vec![p1_outer, p2_outer, p2_inner, p1_inner],
            color,
            egui::Stroke::NONE,
        ));
    }
}

#[cfg(target_os = "macos")]
mod macos_blur {
    use objc2::MainThreadMarker;
    use objc2_app_kit::{
        NSAutoresizingMaskOptions, NSView, NSVisualEffectBlendingMode, NSVisualEffectMaterial,
        NSVisualEffectState, NSVisualEffectView,
        NSWindowOrderingMode,
    };
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};

    pub fn install_blur_backdrop(frame: &eframe::Frame) -> bool {
        let Ok(window_handle) = frame.window_handle() else {
            return false;
        };

        let raw = window_handle.as_raw();
        let RawWindowHandle::AppKit(appkit) = raw else {
            return false;
        };

        // SAFETY: raw-window-handle guarantees this pointer is a valid NSView for the lifetime
        // of the returned WindowHandle.
        let ns_view = unsafe { (appkit.ns_view.as_ptr() as *mut NSView).as_ref() };
        let Some(ns_view) = ns_view else {
            return false;
        };

        // If the view isn't installed in a window yet, try again next frame.
        if ns_view.window().is_none() {
            return false;
        }

        // We need to insert the blur *behind* the view that eframe draws into.
        // Adding the blur as a subview of `ns_view` would cover egui content.
        let superview = unsafe { ns_view.superview() };
        let Some(superview) = superview else {
            // Try again later; in some setups the view is attached after first frames.
            return false;
        };

        let Some(mtm) = MainThreadMarker::new() else {
            // Shouldn't happen in eframe, but bail safely.
            return false;
        };


        // Insert a visual effect view behind the existing winit/eframe NSView.
        // We intentionally do NOT replace the NSWindow contentView.
        let frame_rect = ns_view.frame();

        let blur = NSVisualEffectView::new(mtm);
        blur.setFrame(frame_rect);
        blur.setAutoresizingMask(
            NSAutoresizingMaskOptions::ViewWidthSizable | NSAutoresizingMaskOptions::ViewHeightSizable,
        );
        blur.setWantsLayer(true);
        blur.setMaterial(NSVisualEffectMaterial::HUDWindow);
        blur.setBlendingMode(NSVisualEffectBlendingMode::BehindWindow);
        blur.setState(NSVisualEffectState::Active);
        blur.setEmphasized(true);

        // Clip the blur to rounded corners so we don't see a rectangular backdrop
        // behind egui's rounded panel.
        if let Some(layer) = blur.layer() {
            layer.setCornerRadius(12.0);
            layer.setMasksToBounds(true);
        }

        // Put it behind the eframe view so egui paints on top.
        superview.addSubview_positioned_relativeTo(&blur, NSWindowOrderingMode::Below, Some(ns_view));

        true
    }
}
