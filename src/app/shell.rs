use super::{theme::*, ActiveTab, VirgoProApp, WorkerCmd};
use egui::{
    vec2, Align, Align2, Color32, FontId, Frame, Layout, Margin, Painter, Pos2, Rect, RichText,
    Sense, Shape, Stroke, StrokeKind, Ui,
};
use std::time::Duration;

fn brand(ui: &mut Ui) {
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 49.), Sense::hover());
    let p = ui.painter();
    let o = r.left_center() + vec2(7., -14.);
    for path in crate::tray::MARK {
        p.add(Shape::convex_polygon(
            path.iter().map(|&(x, y)| o + vec2(x, y)).collect(),
            ACCENT,
            Stroke::NONE,
        ));
    }
    p.text(
        o + vec2(42., 13.),
        Align2::LEFT_CENTER,
        "kaoz.hard",
        display(22.),
        TEXT_PRIMARY,
    );
}

fn icon(p: &Painter, c: Pos2, tab: ActiveTab, color: Color32) {
    let s = Stroke::new(1.6_f32, color);
    let line = |pts: &[(f32, f32)]| {
        p.add(Shape::line(
            pts.iter().map(|&(x, y)| c + vec2(x, y)).collect(),
            s,
        ));
    };
    let box_at = |x, y, w, h, r| {
        p.rect_stroke(
            Rect::from_center_size(c + vec2(x, y), vec2(w, h)),
            r,
            s,
            StrokeKind::Middle,
        );
    };
    match tab {
        ActiveTab::Mouse => {
            box_at(0., 0., 14., 21., 7);
            line(&[(0., -6.), (0., -2.)]);
        }
        ActiveTab::Audio => {
            let arc: Vec<_> = (0..=18)
                .map(|i| {
                    let a = i as f32 * std::f32::consts::PI / 18.;
                    (9. * a.cos(), 1. - 9. * a.sin())
                })
                .collect();
            line(&arc);
            for x in [-7., 7.] {
                box_at(x, 5., 4., 9., 2);
            }
        }
        ActiveTab::Profiles => {
            for y in [-4., 1., 6.] {
                line(&[(-10., y), (0., y + 5.), (10., y)]);
            }
            line(&[(-10., -4.), (0., -9.), (10., -4.)]);
        }
        ActiveTab::System => {
            for (x, y) in [(-3., -6.), (4., 0.), (-2., 6.)] {
                line(&[(-9., y), (x - 2., y)]);
                line(&[(x + 2., y), (9., y)]);
                p.circle_stroke(c + vec2(x, y), 2., s);
            }
        }
        _ => {
            box_at(0., 0., 23., 15., 3);
            for i in -2..=2 {
                for y in [-3., 0.] {
                    p.circle_filled(c + vec2(i as f32 * 4., y), 0.85, color);
                }
            }
            line(&[(-4., 3.5), (4., 3.5)]);
        }
    }
}

fn nav(
    ui: &mut Ui,
    tab: ActiveTab,
    title: &str,
    detail: &str,
    active: bool,
    connected: Option<bool>,
) -> bool {
    let (r, resp) = ui.allocate_exact_size(
        vec2(
            ui.available_width(),
            if detail.is_empty() { 43. } else { 62. },
        ),
        Sense::click(),
    );
    let p = ui.painter_at(r);
    if active || resp.hovered() || resp.has_focus() {
        p.rect_filled(
            r,
            6,
            if active {
                Color32::from_rgb(40, 46, 34)
            } else {
                BG_SURFACE_ALT
            },
        );
    }
    let c = r.left_center();
    icon(
        &p,
        c + vec2(24., 0.),
        tab,
        if active { ACCENT } else { TEXT_SECONDARY },
    );
    let y = if detail.is_empty() { 0. } else { -9. };
    p.text(
        c + vec2(48., y),
        Align2::LEFT_CENTER,
        title,
        display(14.),
        if active { ACCENT } else { TEXT_PRIMARY },
    );
    if let Some(ok) = connected {
        p.text(
            c + vec2(48., 11.),
            Align2::LEFT_CENTER,
            detail,
            FontId::proportional(12.),
            TEXT_MUTED,
        );
        p.circle_filled(
            r.right_center() - vec2(14., 0.),
            3.,
            if ok { ACCENT_EMERALD } else { BORDER_ACTIVE },
        );
    }
    resp.widget_info(|| {
        egui::WidgetInfo::selected(egui::WidgetType::SelectableLabel, true, active, title)
    });
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
        .clicked()
}

fn caption(ui: &mut Ui, text: &str) {
    ui.add_space(18.);
    ui.horizontal(|ui| {
        ui.add_space(6.);
        ui.label(RichText::new(text).monospace().size(11.).color(TEXT_MUTED));
    });
}

impl VirgoProApp {
    fn sidebar(&mut self, ui: &mut Ui) {
        brand(ui);
        caption(ui, "DISPOSITIVOS");
        let l80 = self
            .audio_snapshot
            .render_endpoints
            .iter()
            .any(|e| e.is_l80);
        let kb = self.active_tab.shows_keyboard_canvas();
        for (tab, title, detail, ok) in [
            (ActiveTab::Magnetic, "Teclado", "Virgo Pro", self.connected),
            (
                ActiveTab::Mouse,
                "Mouse",
                "AJ139 V2 MC",
                self.mouse_connected,
            ),
            (ActiveTab::Audio, "Áudio", "L80 e microfones", l80),
        ] {
            let active = tab == self.active_tab || (kb && tab == ActiveTab::Magnetic);
            if nav(ui, tab, title, detail, active, Some(ok)) && !active {
                self.active_tab = tab;
            }
        }
        caption(ui, "GERAL");
        for (tab, title) in [
            (ActiveTab::Profiles, "Perfis"),
            (ActiveTab::System, "Sistema"),
        ] {
            if nav(ui, tab, title, "", tab == self.active_tab, None) {
                self.active_tab = tab;
            }
        }
        ui.with_layout(Layout::bottom_up(Align::LEFT), |ui| {
            if ui
                .add_enabled(
                    self.tray.is_some(),
                    egui::Button::new("Minimizar na bandeja").frame(false),
                )
                .clicked()
            {
                self.window_visible = false;
                ui.ctx()
                    .send_viewport_cmd(egui::ViewportCommand::Visible(false));
            }
            if ui
                .add_sized(
                    [ui.available_width(), 35.],
                    egui::Button::new("Sincronizar tudo"),
                )
                .clicked()
            {
                let _ = self.cmd_tx.send(if self.connected {
                    WorkerCmd::RefreshAll
                } else {
                    WorkerCmd::Connect
                });
                let _ = self.cmd_tx.send(if self.mouse_connected {
                    WorkerCmd::MouseRefresh
                } else {
                    WorkerCmd::MouseConnect
                });
                let _ = self.cmd_tx.send(WorkerCmd::AudioRefresh);
            }
            ui.separator();
        });
    }

    fn header(&mut self, ui: &mut Ui) {
        let l80 = self
            .audio_snapshot
            .render_endpoints
            .iter()
            .any(|e| e.is_l80);
        let (title, status) = match self.active_tab {
            ActiveTab::Mouse => (
                "AJAZZ AJ139 V2 MC",
                Some((self.mouse_connected, self.mouse_status.clone())),
            ),
            ActiveTab::Audio if self.studio.show_mic => ("Áudio", None),
            ActiveTab::Audio => ("Áudio", Some((l80, "Headset L80".into()))),
            ActiveTab::Profiles => ("Perfis", None),
            ActiveTab::System => ("Sistema", None),
            _ => (
                "Pichau Virgo Pro",
                Some((self.connected, self.connection_status.clone())),
            ),
        };
        ui.horizontal(|ui| {
            ui.label(RichText::new(title).font(display(26.)));
            if let Some((ok, tip)) = status {
                ui.add_space(4.);
                let state = match self.active_tab {
                    ActiveTab::Audio => {
                        if ok {
                            "L80 conectado"
                        } else {
                            "L80 desconectado"
                        }
                    }
                    ActiveTab::Mouse if ok && !self.mouse_info.online => "Em espera",
                    _ if ok => "Conectado",
                    _ => "Desconectado",
                };
                ui.label(RichText::new(state).size(12.5).color(if ok {
                    ACCENT_EMERALD
                } else {
                    TEXT_MUTED
                }))
                .on_hover_text(tip);
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui
                    .checkbox(&mut self.config.auto_switch_enabled, "Troca automática")
                    .on_hover_text("Usar o perfil vinculado ao aplicativo em foco")
                    .changed()
                {
                    self.save_config_and_sync();
                }
                if self.config.profiles.is_empty() {
                    if ui.button("Criar perfil").clicked() {
                        self.active_tab = ActiveTab::Profiles;
                    }
                } else {
                    let name = self
                        .config
                        .active_profile_id
                        .as_deref()
                        .and_then(|id| self.config.find_profile(id))
                        .map_or("Escolher perfil", |p| p.name.as_str());
                    let mut chosen = None;
                    egui::ComboBox::from_id_salt("profile")
                        .width(165.)
                        .truncate()
                        .selected_text(name)
                        .show_ui(ui, |ui| {
                            for prof in &self.config.profiles {
                                if ui
                                    .selectable_label(
                                        self.config.active_profile_id.as_ref() == Some(&prof.id),
                                        &prof.name,
                                    )
                                    .clicked()
                                {
                                    chosen = Some(prof.id.clone());
                                }
                            }
                        });
                    if let Some(id) = chosen {
                        self.apply_profile_by_id(&id);
                    }
                    ui.label(RichText::new("Perfil").color(TEXT_MUTED));
                }
            });
        });
        if self.active_tab.shows_keyboard_canvas() {
            ui.horizontal(|ui| {
                let start = ui.cursor().min;
                ui.painter().hline(
                    start.x..=start.x + ui.available_width(),
                    start.y + 37.,
                    Stroke::new(1.0_f32, BORDER_SUBTLE),
                );
                ui.spacing_mut().item_spacing.x = 24.;
                for (tab, text) in [
                    (ActiveTab::Magnetic, "Atuação"),
                    (ActiveTab::AdvancedKeys, "Teclas avançadas"),
                    (ActiveTab::InputLab, "Input Lab"),
                    (ActiveTab::Lighting, "Iluminação"),
                ] {
                    let active = self.active_tab == tab;
                    let label = RichText::new(text).font(display(14.)).color(if active {
                        ACCENT
                    } else {
                        TEXT_SECONDARY
                    });
                    let resp = ui.add_sized([0., 38.], egui::Button::new(label).frame(false));
                    if active || resp.hovered() {
                        ui.painter().hline(
                            resp.rect.x_range(),
                            start.y + 37.,
                            Stroke::new(2.0_f32, if active { ACCENT } else { TEXT_MUTED }),
                        );
                    }
                    if resp.clicked() {
                        self.active_tab = tab;
                    }
                }
            });
        }
    }

    pub(super) fn workspace(&mut self, ctx: &egui::Context) {
        egui::SidePanel::left("devices")
            .resizable(false)
            .exact_width(204.)
            .frame(
                Frame::new()
                    .fill(BG_SIDEBAR)
                    .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE))
                    .inner_margin(Margin::symmetric(12, 18)),
            )
            .show(ctx, |ui| self.sidebar(ui));
        egui::TopBottomPanel::bottom("status")
.frame(Frame::new().fill(BG_SIDEBAR).inner_margin(Margin::symmetric(22,7))).show(ctx,|ui|{
            ui.horizontal(|ui|{
                let hint=match self.active_tab{
                    _ if self.active_tab.shows_keyboard_canvas() && self.studio.orbit => {
"Arraste para girar. Clique em Girar novamente para editar as teclas."
},
                    ActiveTab::Mouse=>"Arraste o mouse 3D para girar. Clique em um botão para remapeá-lo.",
                    ActiveTab::Audio=>"Arraste para girar. Clique duas vezes para restaurar a vista.",
                    ActiveTab::Profiles=>"Vincule perfis a aplicativos para alternar os ajustes automaticamente.",
                    ActiveTab::System=>"Use Sincronizar tudo para reler os dispositivos.",
                    _=>"Clique ou arraste para selecionar teclas. Use Ctrl ou Shift para combinar seleções.",
                };
                let (msg,col)=match &self.toast{
                    Some((ok,msg,when)) if when.elapsed()<Duration::from_secs(6)=>(msg.as_str(),if *ok{ACCENT_EMERALD}else{ACCENT_ROSE}),
                    _=>(hint,TEXT_MUTED),
                };
                ui.label(RichText::new(msg).size(12.).color(col));
                ui.with_layout(Layout::right_to_left(Align::Center),|ui|{
                    if let Some(fg)=&self.current_foreground_app{
ui.add(egui::Label::new(RichText::new(&fg.exe_name).monospace().size(11.).color(TEXT_MUTED)).truncate());}
                });
            });
        });
        let pad = if ctx.screen_rect().width() < 1200. {
            16
        } else {
            26
        };
        egui::CentralPanel::default()
            .frame(
                Frame::new()
                    .fill(BG_DEEP)
                    .inner_margin(Margin::symmetric(pad, 18)),
            )
            .show(ctx, |ui| {
                self.header(ui);
                ui.add_space(6.);
                ui.spacing_mut().slider_width =
                    (ui.available_width() * 0.5 - 245.).clamp(126., 206.);
                egui::ScrollArea::vertical()
                    .id_salt(self.active_tab)
                    .show(ui, |ui| {
                        ui.set_min_width(ui.available_width());
                        if self.active_tab.shows_keyboard_canvas() {
                            self.render_keyboard_canvas(ui);
                            ui.add_space(8.);
                        }
                        match self.active_tab {
                            ActiveTab::Magnetic => self.render_magnetic_tab(ui),
                            ActiveTab::AdvancedKeys => self.render_advanced_keys_tab(ui),
                            ActiveTab::InputLab => self.render_input_lab_tab(ui),
                            ActiveTab::Lighting => self.render_lighting_tab(ui),
                            ActiveTab::Mouse => self.render_mouse_tab(ui),
                            ActiveTab::Audio => self.render_audio_tab(ui),
                            ActiveTab::Profiles => self.render_profiles_tab(ui),
                            ActiveTab::System => self.render_system_tab(ui),
                        }
                    });
            });
    }
}
