use std::path::PathBuf;
use std::time::Duration;

use eframe::egui::{
    self, Align, Align2, Color32, CornerRadius, FontId, Layout, Margin, Pos2, Rect, RichText,
    ScrollArea, Sense, Stroke, StrokeKind, Ui, Vec2,
};

use crate::app::{github_web_url, sync_action, Action, App, DialogKind, MenuId, SyncAction, Tab};
use crate::config::{self, ThemePreference};
use crate::git_ops::{self, CommitDetails, DiffView, FileChange};
use crate::theme::{self, Palette};
use crate::widgets::{self, Icon};

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.update_theme_if_needed(ctx);
        self.poll_jobs(ctx);

        let escape = ctx.input(|input| input.key_pressed(egui::Key::Escape));
        let refresh = ctx.input_mut(|input| input.consume_key(egui::Modifiers::CTRL, egui::Key::R));
        if escape {
            if self.active_dialog.is_some() {
                self.pending.push(Action::CloseDialog);
            } else {
                self.show_repo_menu = false;
                self.show_branch_menu = false;
                self.show_account_menu = false;
                self.open_menu = None;
            }
        }
        if refresh && self.repo.is_some() && self.active_dialog.is_none() {
            self.pending.push(Action::Refresh);
        }
        let shortcut_mods = egui::Modifiers {
            ctrl: true,
            shift: true,
            alt: false,
            mac_cmd: false,
            command: false,
        };
        let (open_editor, show_files, view_github) = ctx.input_mut(|input| {
            (
                input.consume_key(shortcut_mods, egui::Key::A),
                input.consume_key(shortcut_mods, egui::Key::F),
                input.consume_key(shortcut_mods, egui::Key::G),
            )
        });
        if self.repo.is_some() && self.active_dialog.is_none() {
            if open_editor {
                self.pending.push(Action::OpenInEditor);
            }
            if show_files {
                self.pending.push(Action::ShowInFileManager);
            }
            if view_github {
                self.pending.push(Action::ViewOnGitHub);
            }
        }

        if self.repo.is_some() {
            self.render_main(ctx);
        } else {
            self.render_welcome(ctx);
        }
        if self.active_dialog.is_some() {
            self.render_dialog(ctx);
        } else {
            self.render_popovers(ctx);
            self.render_toast(ctx);
        }
        if self.busy.is_some() {
            ctx.request_repaint_after(Duration::from_millis(100));
        }
        self.process_pending(ctx);
    }
}

impl App {
    fn render_main(&mut self, ctx: &egui::Context) {
        self.render_menu_bar(ctx);
        self.render_toolbar(ctx);
        if self.banner.is_some() {
            self.render_banner_panel(ctx);
        }
        self.render_left_panel(ctx);
        self.render_central(ctx);
    }

    fn render_banner_panel(&mut self, ctx: &egui::Context) {
        let Some(message) = self.banner.clone() else {
            return;
        };
        let p = self.palette;
        egui::TopBottomPanel::top("error_banner")
            .frame(
                egui::Frame::new()
                    .fill(p.del_bg)
                    .inner_margin(Margin::symmetric(14, 8)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    let (rect, _) = ui.allocate_exact_size(Vec2::new(18.0, 18.0), Sense::hover());
                    widgets::paint_icon(ui.painter(), rect.center(), Icon::Warning, p.del_fg, 16.0);
                    ui.label(
                        RichText::new("Something went wrong")
                            .size(12.5)
                            .family(theme::medium_family())
                            .color(p.del_fg),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if widgets::action_button(ui, "Dismiss", 78.0, 24.0, false, true, &p)
                            .clicked()
                        {
                            self.pending.push(Action::DismissBanner);
                        }
                    });
                });
                ui.add(egui::Label::new(
                    RichText::new(message).size(12.5).color(p.del_fg),
                ));
            });
    }

    fn render_menu_bar(&mut self, ctx: &egui::Context) {
        let p = self.palette;
        egui::TopBottomPanel::top("menu_bar")
            .exact_height(24.0)
            .frame(
                egui::Frame::new()
                    .fill(p.menu_bar)
                    .inner_margin(Margin::same(0)),
            )
            .show(ctx, |ui| {
                let (rect, _) =
                    ui.allocate_exact_size(Vec2::new(ui.available_width(), 24.0), Sense::hover());
                ui.painter()
                    .rect_filled(rect, CornerRadius::same(0), p.menu_bar);
                let font = FontId::proportional(12.5);
                let items = [
                    (MenuId::File, "File"),
                    (MenuId::Edit, "Edit"),
                    (MenuId::View, "View"),
                    (MenuId::Repository, "Repository"),
                    (MenuId::Branch, "Branch"),
                    (MenuId::Help, "Help"),
                ];
                let mut x = rect.left();
                for (id, label) in items {
                    let width = widgets::text_width(ui, label, &font) + 12.0;
                    let item_rect = Rect::from_min_size(
                        Pos2::new(x, rect.top()),
                        Vec2::new(width, rect.height()),
                    );
                    let response = ui.interact(
                        item_rect,
                        egui::Id::new(("menu_bar_item", label)),
                        Sense::click(),
                    );
                    let active = self.open_menu == Some(id);
                    if active || response.hovered() {
                        let hover = if p.dark {
                            Color32::from_rgb(45, 46, 72)
                        } else {
                            p.button_hover
                        };
                        ui.painter()
                            .rect_filled(item_rect, CornerRadius::same(0), hover);
                    }
                    ui.painter().text(
                        Pos2::new(item_rect.left() + 6.0, item_rect.center().y),
                        Align2::LEFT_CENTER,
                        label,
                        font.clone(),
                        p.menu_bar_text,
                    );
                    if response.clicked() {
                        if active {
                            self.open_menu = None;
                        } else {
                            self.open_menu = Some(id);
                            self.menu_anchor_x = item_rect.left();
                            self.show_repo_menu = false;
                            self.show_branch_menu = false;
                            self.show_account_menu = false;
                        }
                    }
                    x += width;
                }
                ui.painter().line_segment(
                    [
                        Pos2::new(rect.left(), rect.bottom()),
                        Pos2::new(rect.right(), rect.bottom()),
                    ],
                    Stroke::new(1.0_f32, p.toolbar_border),
                );
            });
    }

    fn render_menu_popup(&mut self, ctx: &egui::Context) {
        let Some(menu) = self.open_menu else {
            return;
        };
        let p = self.palette;
        let screen = ctx.screen_rect();
        let x = self
            .menu_anchor_x
            .clamp(4.0, (screen.width() - 264.0).max(4.0));
        let has_repo = self.repo.is_some();
        let busy = self.busy.is_some();
        let has_github = self
            .repo
            .as_ref()
            .and_then(|repo| repo.remote_url.as_deref())
            .and_then(github_web_url)
            .is_some();
        let mut actions: Vec<Action> = Vec::new();
        let mut close = false;
        let row_width = 216.0;
        egui::Area::new(egui::Id::new("app_menu_popup"))
            .order(egui::Order::Foreground)
            .fixed_pos(Pos2::new(x, 24.0))
            .show(ctx, |ui| {
                popover_frame(&p).show(ui, |ui| {
                    ui.set_width(row_width);
                    ui.spacing_mut().item_spacing.y = 1.0;
                    let sep = |ui: &mut Ui| {
                        ui.add_space(3.0);
                        let (rect, _) =
                            ui.allocate_exact_size(Vec2::new(row_width, 1.0), Sense::hover());
                        ui.painter()
                            .rect_filled(rect, CornerRadius::same(0), p.border_strong);
                        ui.add_space(3.0);
                    };
                    match menu {
                        MenuId::File => {
                            if widgets::menu_item(ui, row_width, "New Repository...", "", true, &p)
                                .clicked()
                            {
                                close = true;
                                actions.push(Action::OpenDialog(DialogKind::NewRepo));
                            }
                            if widgets::menu_item(
                                ui,
                                row_width,
                                "Add Local Repository...",
                                "",
                                true,
                                &p,
                            )
                            .clicked()
                            {
                                close = true;
                                actions.push(Action::BrowseAddExisting);
                            }
                            if widgets::menu_item(
                                ui,
                                row_width,
                                "Clone Repository...",
                                "",
                                true,
                                &p,
                            )
                            .clicked()
                            {
                                close = true;
                                actions.push(Action::OpenDialog(DialogKind::Clone));
                            }
                            sep(ui);
                            if widgets::menu_item(ui, row_width, "Options...", "Ctrl+,", true, &p)
                                .clicked()
                            {
                                close = true;
                                actions.push(Action::OpenDialog(DialogKind::Options));
                            }
                            if widgets::menu_item(ui, row_width, "Exit", "Ctrl+Q", true, &p)
                                .clicked()
                            {
                                close = true;
                                actions.push(Action::Quit);
                            }
                        }
                        MenuId::Edit => {
                            for (label, shortcut) in [("Undo", "Ctrl+Z"), ("Redo", "Ctrl+Shift+Z")]
                            {
                                if widgets::menu_item(ui, row_width, label, shortcut, true, &p)
                                    .clicked()
                                {
                                    close = true;
                                }
                            }
                            sep(ui);
                            for (label, shortcut) in [
                                ("Cut", "Ctrl+X"),
                                ("Copy", "Ctrl+C"),
                                ("Paste", "Ctrl+V"),
                                ("Select All", "Ctrl+A"),
                            ] {
                                if widgets::menu_item(ui, row_width, label, shortcut, true, &p)
                                    .clicked()
                                {
                                    close = true;
                                }
                            }
                        }
                        MenuId::View => {
                            if widgets::menu_item(ui, row_width, "Changes", "Ctrl+1", has_repo, &p)
                                .clicked()
                                && has_repo
                            {
                                close = true;
                                actions.push(Action::SelectTab(Tab::Changes));
                            }
                            if widgets::menu_item(ui, row_width, "History", "Ctrl+2", has_repo, &p)
                                .clicked()
                                && has_repo
                            {
                                close = true;
                                actions.push(Action::SelectTab(Tab::History));
                            }
                            sep(ui);
                            if widgets::menu_item(ui, row_width, "Repository List", "", true, &p)
                                .clicked()
                            {
                                close = true;
                                self.show_repo_menu = true;
                                self.repo_filter.clear();
                            }
                            if widgets::menu_item(ui, row_width, "Branch List", "", has_repo, &p)
                                .clicked()
                                && has_repo
                            {
                                close = true;
                                self.show_branch_menu = true;
                            }
                            sep(ui);
                            if widgets::menu_item(
                                ui,
                                row_width,
                                "Toggle Full Screen",
                                "F11",
                                true,
                                &p,
                            )
                            .clicked()
                            {
                                close = true;
                                actions.push(Action::ToggleFullscreen);
                            }
                        }
                        MenuId::Repository => {
                            for (label, action_id) in [
                                ("Fetch origin", 0u8),
                                ("Pull origin", 1u8),
                                ("Push origin", 2u8),
                            ] {
                                let enabled = has_repo && !busy;
                                if widgets::menu_item(ui, row_width, label, "", enabled, &p)
                                    .clicked()
                                    && enabled
                                {
                                    close = true;
                                    actions.push(match action_id {
                                        0 => Action::Fetch,
                                        1 => Action::Pull,
                                        _ => Action::Push,
                                    });
                                }
                            }
                            sep(ui);
                            if widgets::menu_item(
                                ui,
                                row_width,
                                "Open in External Editor",
                                "Ctrl+Shift+A",
                                has_repo,
                                &p,
                            )
                            .clicked()
                                && has_repo
                            {
                                close = true;
                                actions.push(Action::OpenInEditor);
                            }
                            if widgets::menu_item(
                                ui,
                                row_width,
                                "Show in File Manager",
                                "Ctrl+Shift+F",
                                has_repo,
                                &p,
                            )
                            .clicked()
                                && has_repo
                            {
                                close = true;
                                actions.push(Action::ShowInFileManager);
                            }
                            if widgets::menu_item(
                                ui,
                                row_width,
                                "View on GitHub",
                                "Ctrl+Shift+G",
                                has_github,
                                &p,
                            )
                            .clicked()
                                && has_github
                            {
                                close = true;
                                actions.push(Action::ViewOnGitHub);
                            }
                            sep(ui);
                            if widgets::menu_item(
                                ui,
                                row_width,
                                "Repository Settings...",
                                "",
                                has_repo,
                                &p,
                            )
                            .clicked()
                                && has_repo
                            {
                                close = true;
                                actions.push(Action::OpenDialog(DialogKind::Options));
                            }
                        }
                        MenuId::Branch => {
                            if widgets::menu_item(ui, row_width, "New Branch...", "", has_repo, &p)
                                .clicked()
                                && has_repo
                            {
                                close = true;
                                self.show_branch_menu = true;
                            }
                            if widgets::menu_item(
                                ui,
                                row_width,
                                "Switch Branch...",
                                "",
                                has_repo,
                                &p,
                            )
                            .clicked()
                                && has_repo
                            {
                                close = true;
                                self.show_branch_menu = true;
                            }
                        }
                        MenuId::Help => {
                            if widgets::menu_item(
                                ui,
                                row_width,
                                "GitHub Desktop Documentation",
                                "",
                                true,
                                &p,
                            )
                            .clicked()
                            {
                                close = true;
                                actions.push(Action::OpenUrl(
                                    "https://docs.github.com/desktop".to_string(),
                                ));
                            }
                            if widgets::menu_item(ui, row_width, "Report Issue", "", true, &p)
                                .clicked()
                            {
                                close = true;
                                actions.push(Action::OpenUrl(
                                    "https://github.com/desktop/desktop/issues".to_string(),
                                ));
                            }
                            sep(ui);
                            if widgets::menu_item(
                                ui,
                                row_width,
                                "About GitHub Desktop",
                                "",
                                true,
                                &p,
                            )
                            .clicked()
                            {
                                close = true;
                                actions.push(Action::ShowAbout);
                            }
                        }
                    }
                });
            });
        if close {
            self.open_menu = None;
        }
        self.pending.extend(actions);
    }

    fn render_toolbar(&mut self, ctx: &egui::Context) {
        let p = self.palette;
        let repo_name = self
            .repo
            .as_ref()
            .map(|repo| repo.name.clone())
            .unwrap_or_default();
        let branch_label = self
            .repo
            .as_ref()
            .map(|repo| {
                if repo.detached {
                    "HEAD (detached)".to_string()
                } else {
                    repo.branch.clone()
                }
            })
            .unwrap_or_default();
        let ahead = self.repo.as_ref().map(|repo| repo.ahead).unwrap_or(0);
        let behind = self.repo.as_ref().map(|repo| repo.behind).unwrap_or(0);
        let has_remote = self
            .repo
            .as_ref()
            .map(|repo| repo.remote_name.is_some())
            .unwrap_or(false);
        let has_upstream = self
            .repo
            .as_ref()
            .map(|repo| repo.has_upstream)
            .unwrap_or(false);
        let detached = self
            .repo
            .as_ref()
            .map(|repo| repo.detached)
            .unwrap_or(false);
        let last_fetched = self.repo.as_ref().and_then(|repo| repo.last_fetched);
        let busy = self.busy.clone();

        egui::TopBottomPanel::top("toolbar")
            .exact_height(42.0)
            .frame(
                egui::Frame::new()
                    .fill(p.top_bar)
                    .inner_margin(Margin::same(0)),
            )
            .show(ctx, |ui| {
                let (rect, _) =
                    ui.allocate_exact_size(Vec2::new(ui.available_width(), 42.0), Sense::hover());
                ui.painter()
                    .rect_filled(rect, CornerRadius::same(0), p.top_bar);
                for sep_offset in [405.0_f32, 598.0_f32] {
                    let x = rect.left() + sep_offset;
                    ui.painter().line_segment(
                        [Pos2::new(x, rect.top()), Pos2::new(x, rect.bottom())],
                        Stroke::new(1.0_f32, p.toolbar_separator),
                    );
                }

                let repo_rect = Rect::from_min_size(
                    Pos2::new(rect.left() + 6.0, rect.top() + 4.0),
                    Vec2::new(204.0, 34.0),
                );
                let repo_response =
                    ui.interact(repo_rect, egui::Id::new("toolbar_repo"), Sense::click());
                widgets::paint_toolbar_selector(
                    ui,
                    repo_rect,
                    "Current repository",
                    &repo_name,
                    Icon::Lock,
                    true,
                    repo_response.hovered(),
                    &p,
                );
                if repo_response.clicked() {
                    let opening = !self.show_repo_menu;
                    self.show_repo_menu = opening;
                    if opening {
                        self.repo_filter.clear();
                    }
                    self.show_branch_menu = false;
                    self.show_account_menu = false;
                    self.open_menu = None;
                }

                let branch_rect = Rect::from_min_size(
                    Pos2::new(rect.left() + 220.0, rect.top() + 4.0),
                    Vec2::new(178.0, 34.0),
                );
                let branch_response =
                    ui.interact(branch_rect, egui::Id::new("toolbar_branch"), Sense::click());
                widgets::paint_toolbar_selector(
                    ui,
                    branch_rect,
                    "Current branch",
                    &branch_label,
                    Icon::Branch,
                    false,
                    branch_response.hovered(),
                    &p,
                );
                if branch_response.clicked() {
                    self.show_branch_menu = !self.show_branch_menu;
                    self.show_repo_menu = false;
                    self.show_account_menu = false;
                    self.open_menu = None;
                }

                let action_rect = Rect::from_min_size(
                    Pos2::new(rect.left() + 406.0, rect.top() + 4.0),
                    Vec2::new(190.0, 34.0),
                );
                if let Some(label) = &busy {
                    let time = ui.input(|input| input.time);
                    widgets::paint_spinner(
                        ui.painter(),
                        Pos2::new(action_rect.left() + 17.0, action_rect.center().y),
                        7.0,
                        p.top_bar_text,
                        time,
                    );
                    let busy_font = FontId::proportional(12.0);
                    let busy_label = widgets::truncate_to_width(
                        ui,
                        label,
                        (action_rect.width() - 44.0).max(20.0),
                        &busy_font,
                    );
                    ui.painter().with_clip_rect(action_rect).text(
                        Pos2::new(action_rect.left() + 35.0, action_rect.center().y),
                        Align2::LEFT_CENTER,
                        busy_label,
                        busy_font,
                        p.top_bar_muted,
                    );
                } else {
                    let action = sync_action(has_remote, has_upstream, detached, ahead, behind);
                    let (title, subtitle, icon) = match action {
                        SyncAction::PublishRepository => (
                            "Publish repository".to_string(),
                            String::new(),
                            Icon::Upload,
                        ),
                        SyncAction::PublishBranch => {
                            ("Publish branch".to_string(), String::new(), Icon::Upload)
                        }
                        SyncAction::Push => (
                            if ahead > 1 {
                                format!("Push origin ({ahead})")
                            } else {
                                "Push origin".to_string()
                            },
                            if ahead == 1 {
                                "1 commit ahead".to_string()
                            } else {
                                format!("{ahead} commits ahead")
                            },
                            Icon::ArrowUp,
                        ),
                        SyncAction::Pull => (
                            if behind > 1 {
                                format!("Pull origin ({behind})")
                            } else {
                                "Pull origin".to_string()
                            },
                            if behind == 1 {
                                "1 commit behind".to_string()
                            } else {
                                format!("{behind} commits behind")
                            },
                            Icon::ArrowDown,
                        ),
                        SyncAction::Fetch => (
                            "Fetch origin".to_string(),
                            match last_fetched {
                                Some(timestamp) => {
                                    format!("Last fetched {}", git_ops::relative_time(timestamp))
                                }
                                None => "Not fetched yet".to_string(),
                            },
                            Icon::Fetch,
                        ),
                    };
                    let response =
                        ui.interact(action_rect, egui::Id::new("toolbar_sync"), Sense::click());
                    widgets::paint_toolbar_action(
                        ui,
                        action_rect,
                        &title,
                        &subtitle,
                        icon,
                        true,
                        response.hovered(),
                        &p,
                    );
                    if response.clicked() {
                        match action {
                            SyncAction::PublishRepository => {
                                self.pending.push(Action::OpenDialog(DialogKind::Publish));
                            }
                            SyncAction::PublishBranch | SyncAction::Push => {
                                self.pending.push(Action::Push);
                            }
                            SyncAction::Pull => self.pending.push(Action::Pull),
                            SyncAction::Fetch => self.pending.push(Action::Fetch),
                        }
                    }
                }
            });

        egui::TopBottomPanel::top("toolbar_line")
            .exact_height(1.0)
            .frame(
                egui::Frame::new()
                    .fill(p.toolbar_border)
                    .inner_margin(Margin::same(0)),
            )
            .show(ctx, |_| {});
    }

    fn render_left_panel(&mut self, ctx: &egui::Context) {
        let p = self.palette;
        let tab = self.tab;
        let branch = self
            .repo
            .as_ref()
            .map(|repo| repo.branch.clone())
            .unwrap_or_default();
        let detached = self
            .repo
            .as_ref()
            .map(|repo| repo.detached)
            .unwrap_or(false);
        let changes = if tab == Tab::Changes {
            self.repo
                .as_ref()
                .map(|repo| repo.changes.clone())
                .unwrap_or_default()
        } else {
            Vec::new()
        };
        let history = if tab == Tab::History {
            self.repo
                .as_ref()
                .map(|repo| repo.history.clone())
                .unwrap_or_default()
        } else {
            Vec::new()
        };
        let selected_file = self.selected_file.clone();
        let selected_commit = self.history_selected.clone();
        let busy = self.busy.is_some();
        let user = self.config.user.clone();

        let left_panel = egui::SidePanel::left("left_panel")
            .resizable(true)
            .show_separator_line(false)
            .default_width(212.0)
            .width_range(188.0..=420.0)
            .frame(
                egui::Frame::new()
                    .fill(p.panel)
                    .inner_margin(Margin::same(0)),
            )
            .show(ctx, |ui| {
                ui.spacing_mut().item_spacing = Vec2::ZERO;
                let panel_width = ui.available_width();
                let (tabs_rect, _) =
                    ui.allocate_exact_size(Vec2::new(panel_width, 24.0), Sense::hover());
                ui.painter()
                    .rect_filled(tabs_rect, CornerRadius::same(0), p.bg_top);
                let tab_width = panel_width / 2.0;
                for (index, (label, target)) in
                    [("Changes", Tab::Changes), ("History", Tab::History)]
                        .iter()
                        .enumerate()
                {
                    let tab_rect = Rect::from_min_size(
                        Pos2::new(tabs_rect.left() + index as f32 * tab_width, tabs_rect.top()),
                        Vec2::new(tab_width, tabs_rect.height()),
                    );
                    let response = ui.interact(
                        tab_rect,
                        egui::Id::new(("sidebar_tab", index)),
                        Sense::click(),
                    );
                    if response.hovered() && tab != *target {
                        ui.painter()
                            .rect_filled(tab_rect, CornerRadius::same(0), p.hover);
                    }
                    ui.painter().text(
                        tab_rect.center(),
                        Align2::CENTER_CENTER,
                        *label,
                        theme::medium_font(9.7),
                        if tab == *target {
                            p.text
                        } else if p.dark {
                            Color32::from_rgb(196, 203, 209)
                        } else {
                            p.text_muted
                        },
                    );
                    if tab == *target {
                        let underline = Rect::from_min_max(
                            Pos2::new(tab_rect.left() + 1.0, tab_rect.bottom() - 2.0),
                            Pos2::new(tab_rect.right() - 1.0, tab_rect.bottom()),
                        );
                        ui.painter().rect_filled(
                            underline,
                            CornerRadius::same(0),
                            p.accent_underline,
                        );
                    }
                    if response.clicked() {
                        self.pending.push(Action::SelectTab(*target));
                    }
                }
                ui.painter().line_segment(
                    [
                        Pos2::new(tabs_rect.left() + tab_width, tabs_rect.top() + 5.0),
                        Pos2::new(tabs_rect.left() + tab_width, tabs_rect.bottom() - 6.0),
                    ],
                    Stroke::new(1.0_f32, p.border),
                );
                ui.painter().line_segment(
                    [tabs_rect.left_bottom(), tabs_rect.right_bottom()],
                    Stroke::new(1.0_f32, p.panel_border),
                );

                if tab == Tab::Changes {
                    let staged_count = changes.iter().filter(|change| change.staged).count();
                    let all_staged = !changes.is_empty() && staged_count == changes.len();
                    let any_staged = staged_count > 0;

                    let (header_rect, _) =
                        ui.allocate_exact_size(Vec2::new(panel_width, 24.0), Sense::hover());
                    ui.painter()
                        .rect_filled(header_rect, CornerRadius::same(0), p.panel_header);
                    let count_label = if changes.len() == 1 {
                        "1 changed file".to_string()
                    } else {
                        format!("{} changed files", changes.len())
                    };
                    ui.painter().text(
                        Pos2::new(header_rect.center().x, header_rect.center().y),
                        Align2::CENTER_CENTER,
                        count_label,
                        FontId::proportional(10.0),
                        p.text,
                    );
                    let cb_rect = Rect::from_center_size(
                        Pos2::new(header_rect.left() + 14.5, header_rect.center().y),
                        Vec2::splat(13.0),
                    );
                    if changes.is_empty() {
                        ui.painter().rect_filled(
                            cb_rect,
                            CornerRadius::same(2),
                            if p.dark {
                                Color32::from_rgb(104, 112, 118)
                            } else {
                                p.disabled_bg
                            },
                        );
                        widgets::paint_icon(
                            ui.painter(),
                            cb_rect.center(),
                            Icon::Check,
                            if p.dark {
                                Color32::from_rgb(43, 47, 50)
                            } else {
                                Color32::WHITE
                            },
                            8.5,
                        );
                    } else {
                        let cb_response =
                            ui.interact(cb_rect, egui::Id::new("stage_all"), Sense::click());
                        widgets::draw_checkbox(
                            ui.painter(),
                            cb_rect,
                            all_staged,
                            any_staged && !all_staged,
                            &p,
                            cb_response.hovered(),
                        );
                        if cb_response.clicked() {
                            self.pending.push(Action::ToggleStageAll);
                        }
                    }
                    ui.painter().line_segment(
                        [header_rect.left_bottom(), header_rect.right_bottom()],
                        Stroke::new(1.0_f32, p.panel_border),
                    );

                    let remaining_height = ui.available_height();
                    let commit_height = 165.0;
                    let list_height = (remaining_height - commit_height - 1.0).max(80.0);
                    let filter_lower = self.file_filter.trim().to_lowercase();
                    let filtered_changes: Vec<FileChange> = changes
                        .iter()
                        .filter(|change| {
                            filter_lower.is_empty()
                                || change.path.to_lowercase().contains(&filter_lower)
                        })
                        .cloned()
                        .collect();

                    ui.allocate_ui_with_layout(
                        Vec2::new(panel_width, list_height),
                        Layout::top_down(Align::LEFT),
                        |ui| {
                            ui.set_min_size(Vec2::new(panel_width, list_height));
                            if filtered_changes.is_empty() {
                                // Match GitHub Desktop: the Changes list stays blank when empty.
                            } else {
                                ScrollArea::vertical()
                                    .id_salt("changes_list")
                                    .auto_shrink([false, false])
                                    .show(ui, |ui| {
                                        ui.spacing_mut().item_spacing.y = 0.0;
                                        for change in &filtered_changes {
                                            let row_width = ui.available_width();
                                            let (rect, row_response) = ui.allocate_exact_size(
                                                Vec2::new(row_width, 36.0),
                                                Sense::click(),
                                            );
                                            let selected = selected_file.as_deref()
                                                == Some(change.path.as_str());
                                            let painter = ui.painter();
                                            if selected {
                                                painter.rect_filled(
                                                    rect,
                                                    CornerRadius::same(0),
                                                    p.selection,
                                                );
                                            } else if row_response.hovered() {
                                                painter.rect_filled(
                                                    rect,
                                                    CornerRadius::same(0),
                                                    p.hover,
                                                );
                                            }
                                            let cb_rect = egui::Rect::from_min_size(
                                                Pos2::new(
                                                    rect.left() + 12.0,
                                                    rect.center().y - 8.0,
                                                ),
                                                Vec2::splat(16.0),
                                            );
                                            let cb_response = ui.interact(
                                                cb_rect,
                                                egui::Id::new(("stage_file", change.path.as_str())),
                                                Sense::click(),
                                            );
                                            widgets::draw_checkbox(
                                                ui.painter(),
                                                cb_rect,
                                                change.staged,
                                                false,
                                                &p,
                                                cb_response.hovered(),
                                            );
                                            widgets::draw_file_status(
                                                ui.painter(),
                                                Pos2::new(rect.left() + 45.0, rect.center().y),
                                                &change.kind,
                                                &p,
                                            );
                                            let (file_name, folder) =
                                                widgets::split_path(&change.path);
                                            let text_width =
                                                (rect.right() - 8.0 - (rect.left() + 64.0))
                                                    .max(20.0);
                                            let name_font = FontId::proportional(11.0);
                                            let meta_font = FontId::proportional(9.5);
                                            let file_label = widgets::truncate_to_width(
                                                ui, file_name, text_width, &name_font,
                                            );
                                            let subtitle = if folder.is_empty() {
                                                change.kind.label().to_string()
                                            } else {
                                                folder.to_string()
                                            };
                                            let subtitle = widgets::truncate_to_width(
                                                ui, &subtitle, text_width, &meta_font,
                                            );
                                            let clip = egui::Rect::from_min_max(
                                                Pos2::new(rect.left() + 64.0, rect.top()),
                                                Pos2::new(rect.right() - 8.0, rect.bottom()),
                                            );
                                            let clipped = painter.with_clip_rect(clip);
                                            clipped.text(
                                                Pos2::new(
                                                    rect.left() + 64.0,
                                                    rect.center().y - 6.0,
                                                ),
                                                Align2::LEFT_CENTER,
                                                file_label,
                                                name_font,
                                                p.text,
                                            );
                                            clipped.text(
                                                Pos2::new(
                                                    rect.left() + 64.0,
                                                    rect.center().y + 9.0,
                                                ),
                                                Align2::LEFT_CENTER,
                                                subtitle,
                                                meta_font,
                                                p.text_muted,
                                            );
                                            if cb_response.clicked() {
                                                self.pending
                                                    .push(Action::ToggleStage(change.clone()));
                                            } else if row_response.clicked() {
                                                self.pending
                                                    .push(Action::SelectFile(change.path.clone()));
                                            }
                                        }
                                    });
                            }
                        },
                    );

                    let (sep_rect, _) =
                        ui.allocate_exact_size(Vec2::new(panel_width, 1.0), Sense::hover());
                    ui.painter()
                        .rect_filled(sep_rect, CornerRadius::same(0), p.panel_border);

                    let (form_rect, _) = ui
                        .allocate_exact_size(Vec2::new(panel_width, commit_height), Sense::hover());
                    ui.painter()
                        .rect_filled(form_rect, CornerRadius::same(0), p.commit_bg);
                    let pad = 8.0;
                    let avatar_rect = Rect::from_min_size(
                        Pos2::new(form_rect.left() + pad, form_rect.top() + 8.0),
                        Vec2::splat(24.0),
                    );
                    widgets::paint_avatar(
                        ui.painter(),
                        avatar_rect.center(),
                        12.0,
                        user.as_ref(),
                        false,
                        &p,
                        false,
                    );
                    let summary_rect = Rect::from_min_size(
                        Pos2::new(avatar_rect.right() + 3.0, avatar_rect.top()),
                        Vec2::new(
                            (form_rect.right() - 9.0 - (avatar_rect.right() + 3.0)).max(40.0),
                            22.0,
                        ),
                    );
                    ui.painter()
                        .rect_filled(summary_rect, CornerRadius::same(5), p.input_bg);
                    ui.painter().rect_stroke(
                        summary_rect,
                        CornerRadius::same(5),
                        Stroke::new(1.0_f32, p.input_border),
                        StrokeKind::Inside,
                    );
                    let mut summary_ui = ui.new_child(
                        egui::UiBuilder::new()
                            .max_rect(summary_rect.shrink2(Vec2::new(2.0, 2.0)))
                            .layout(Layout::left_to_right(Align::Center)),
                    );
                    summary_ui.add(
                        egui::TextEdit::singleline(&mut self.commit_summary)
                            .frame(false)
                            .hint_text("Summary (required)")
                            .text_color(p.text)
                            .font(FontId::proportional(10.0))
                            .desired_width(f32::INFINITY),
                    );

                    let desc_rect = Rect::from_min_size(
                        Pos2::new(form_rect.left() + 9.0, summary_rect.bottom() + 8.0),
                        Vec2::new(form_rect.width() - 18.0, 91.0),
                    );
                    ui.painter()
                        .rect_filled(desc_rect, CornerRadius::same(5), p.input_bg);
                    ui.painter().rect_stroke(
                        desc_rect,
                        CornerRadius::same(5),
                        Stroke::new(1.0_f32, p.input_border),
                        StrokeKind::Inside,
                    );
                    let mut desc_ui = ui.new_child(
                        egui::UiBuilder::new()
                            .max_rect(desc_rect.shrink2(Vec2::new(1.0, 3.0)))
                            .layout(Layout::top_down(Align::LEFT)),
                    );
                    desc_ui.add(
                        egui::TextEdit::multiline(&mut self.commit_description)
                            .frame(false)
                            .hint_text("Description")
                            .text_color(p.text)
                            .font(FontId::proportional(10.0))
                            .desired_width(f32::INFINITY)
                            .desired_rows(3),
                    );
                    widgets::paint_icon(
                        ui.painter(),
                        Pos2::new(desc_rect.left() + 14.0, desc_rect.bottom() - 13.0),
                        Icon::UserPlus,
                        p.text_muted,
                        15.0,
                    );

                    let button_rect = Rect::from_min_size(
                        Pos2::new(form_rect.left() + 9.0, desc_rect.bottom() + 8.0),
                        Vec2::new(form_rect.width() - 18.0, 22.0),
                    );
                    let staged = changes.iter().filter(|change| change.staged).count();
                    let can_commit = staged > 0 && !self.commit_summary.trim().is_empty() && !busy;
                    let branch_label = if detached {
                        "HEAD".to_string()
                    } else {
                        branch.clone()
                    };
                    let mut button_ui = ui.new_child(
                        egui::UiBuilder::new()
                            .max_rect(button_rect)
                            .layout(Layout::top_down(Align::LEFT)),
                    );
                    if widgets::commit_button(
                        &mut button_ui,
                        button_rect.width(),
                        button_rect.height(),
                        &branch_label,
                        can_commit,
                        &p,
                    )
                    .clicked()
                        && can_commit
                    {
                        self.pending.push(Action::Commit);
                    }
                } else if history.is_empty() {
                    widgets::empty_state(
                        ui,
                        Icon::Clock,
                        "No commits yet",
                        "Your commit history will show up here.",
                        &p,
                    );
                } else {
                    ScrollArea::vertical()
                        .id_salt("history_list")
                        .auto_shrink([false, false])
                        .show_rows(ui, 58.0, history.len(), |ui, range| {
                            let row_width = ui.available_width();
                            for index in range {
                                let commit = &history[index];
                                let (rect, response) = ui.allocate_exact_size(
                                    Vec2::new(row_width, 58.0),
                                    Sense::click(),
                                );
                                let selected =
                                    selected_commit.as_deref() == Some(commit.oid.as_str());
                                let painter = ui.painter();
                                if selected {
                                    painter.rect_filled(rect, CornerRadius::same(0), p.selection);
                                } else if response.hovered() {
                                    painter.rect_filled(rect, CornerRadius::same(0), p.hover);
                                }
                                let avatar_center =
                                    Pos2::new(rect.left() + 26.0, rect.top() + 20.0);
                                let avatar_color = theme::avatar_color(&commit.email);
                                painter.circle_filled(avatar_center, 11.0, avatar_color);
                                let initial = commit
                                    .author
                                    .chars()
                                    .next()
                                    .unwrap_or('?')
                                    .to_uppercase()
                                    .next()
                                    .unwrap_or('?')
                                    .to_string();
                                painter.text(
                                    avatar_center,
                                    Align2::CENTER_CENTER,
                                    initial,
                                    FontId::proportional(10.5),
                                    theme::on_color(avatar_color),
                                );
                                let row_text_width =
                                    (rect.right() - 12.0 - (rect.left() + 46.0)).max(20.0);
                                let summary_font = theme::medium_font(12.5);
                                let summary = widgets::truncate_to_width(
                                    ui,
                                    &commit.summary,
                                    row_text_width,
                                    &summary_font,
                                );
                                let meta_font = FontId::proportional(10.5);
                                let meta = widgets::truncate_to_width(
                                    ui,
                                    &format!(
                                        "{} · {}",
                                        commit.author,
                                        git_ops::relative_time(commit.timestamp)
                                    ),
                                    row_text_width,
                                    &meta_font,
                                );
                                let clip = egui::Rect::from_min_max(
                                    Pos2::new(rect.left() + 46.0, rect.top()),
                                    Pos2::new(rect.right() - 12.0, rect.bottom()),
                                );
                                let clipped = painter.with_clip_rect(clip);
                                clipped.text(
                                    Pos2::new(rect.left() + 46.0, rect.top() + 15.0),
                                    Align2::LEFT_CENTER,
                                    summary,
                                    summary_font,
                                    p.text,
                                );
                                clipped.text(
                                    Pos2::new(rect.left() + 46.0, rect.top() + 34.0),
                                    Align2::LEFT_CENTER,
                                    meta,
                                    meta_font,
                                    p.text_muted,
                                );
                                clipped.text(
                                    Pos2::new(rect.left() + 46.0, rect.top() + 49.0),
                                    Align2::LEFT_CENTER,
                                    &commit.short,
                                    FontId::monospace(10.0),
                                    if selected { p.text_muted } else { p.text_faint },
                                );
                                painter.line_segment(
                                    [
                                        Pos2::new(rect.left() + 12.0, rect.bottom() - 0.5),
                                        Pos2::new(rect.right() - 12.0, rect.bottom() - 0.5),
                                    ],
                                    Stroke::new(1.0_f32, p.border),
                                );
                                if response.clicked() {
                                    self.pending.push(Action::SelectCommit(commit.oid.clone()));
                                }
                            }
                        });
                }
            });
        let panel_rect = left_panel.response.rect;
        ctx.layer_painter(egui::LayerId::background()).line_segment(
            [
                Pos2::new(panel_rect.right(), panel_rect.top()),
                Pos2::new(panel_rect.right(), panel_rect.bottom()),
            ],
            Stroke::new(1.0_f32, p.panel_border),
        );
    }

    fn render_central(&mut self, ctx: &egui::Context) {
        let p = self.palette;
        let tab = self.tab;
        let selected_change = self.repo.as_ref().and_then(|repo| {
            repo.changes
                .iter()
                .find(|change| Some(change.path.as_str()) == self.selected_file.as_deref())
                .cloned()
        });
        let changes_empty = self
            .repo
            .as_ref()
            .map(|repo| repo.changes.is_empty())
            .unwrap_or(true);
        let editor_label = self.editor.label.clone();
        let has_github = self
            .repo
            .as_ref()
            .and_then(|repo| repo.remote_url.as_deref())
            .and_then(github_web_url)
            .is_some();
        let mut actions: Vec<Action> = Vec::new();

        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(p.bg).inner_margin(Margin::same(0)))
            .show(ctx, |ui| {
                let bg_rect = ui.max_rect();
                widgets::paint_gradient(ui.painter(), bg_rect, p.bg_top, p.bg_bottom);
                if tab == Tab::Changes {
                    if let Some(change) = &selected_change {
                        widgets::diff_header_ui(
                            ui,
                            &change.path,
                            Some(change.kind.label()),
                            &self.diff,
                            &p,
                        );
                        widgets::diff_body_ui(ui, &self.diff, &p);
                    } else if changes_empty {
                        no_local_changes_ui(ui, &p, &editor_label, has_github, &mut actions);
                    } else {
                        widgets::empty_state(
                            ui,
                            Icon::File,
                            "Select a file",
                            "Choose a changed file to review its diff.",
                            &p,
                        );
                    }
                } else if let Some(details) = &self.commit_details {
                    history_detail_ui(
                        ui,
                        details,
                        self.history_selected_file.as_deref(),
                        &self.history_diff,
                        &p,
                        &mut actions,
                    );
                } else {
                    widgets::empty_state(
                        ui,
                        Icon::Clock,
                        "No commit selected",
                        "Select a commit to view its details.",
                        &p,
                    );
                }
            });
        self.pending.extend(actions);
    }

    fn render_welcome(&mut self, ctx: &egui::Context) {
        let p = self.palette;
        let user = self.config.user.clone();
        let busy = self.busy.clone();
        let logo = self.logo_texture.id();

        self.render_menu_bar(ctx);
        egui::TopBottomPanel::top("toolbar")
            .exact_height(56.0)
            .frame(
                egui::Frame::new()
                    .fill(p.top_bar)
                    .inner_margin(Margin::symmetric(14, 8)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 10.0;
                    let (rect, _) = ui.allocate_exact_size(Vec2::new(34.0, 34.0), Sense::hover());
                    widgets::paint_logo(ui.painter(), rect.center(), 16.0, logo);
                    ui.label(
                        RichText::new("GitHub Desktop")
                            .size(15.0)
                            .color(p.top_bar_text),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        let (rect, response) =
                            ui.allocate_exact_size(Vec2::new(34.0, 34.0), Sense::click());
                        widgets::paint_avatar(
                            ui.painter(),
                            rect.center(),
                            16.0,
                            user.as_ref(),
                            true,
                            &p,
                            response.hovered(),
                        );
                        if response.clicked() {
                            self.show_account_menu = !self.show_account_menu;
                            self.show_repo_menu = false;
                            self.show_branch_menu = false;
                        }
                        if let Some(label) = &busy {
                            let time = ui.input(|input| input.time);
                            let (rect, _) =
                                ui.allocate_exact_size(Vec2::new(190.0, 34.0), Sense::hover());
                            let painter = ui.painter();
                            widgets::paint_spinner(
                                painter,
                                Pos2::new(rect.left() + 12.0, rect.center().y),
                                7.0,
                                p.top_bar_text,
                                time,
                            );
                            let busy_font = FontId::proportional(12.0);
                            let busy_label = widgets::truncate_to_width(
                                ui,
                                label,
                                (rect.width() - 34.0).max(20.0),
                                &busy_font,
                            );
                            painter.with_clip_rect(rect).text(
                                Pos2::new(rect.left() + 28.0, rect.center().y),
                                Align2::LEFT_CENTER,
                                busy_label,
                                busy_font,
                                p.top_bar_muted,
                            );
                        }
                    });
                });
            });

        if self.banner.is_some() {
            self.render_banner_panel(ctx);
        }

        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(p.bg).inner_margin(Margin::same(0)))
            .show(ctx, |ui| {
                let full = ui.available_size();
                ui.add_space(28.0);
                ui.horizontal(|ui| {
                    ui.add_space((full.x * 0.055).clamp(20.0, 64.0));
                    ui.vertical(|ui| {
                        let left_width = (full.x * 0.48).clamp(360.0, 560.0);
                        ui.set_width(left_width);
                        if let Some(user) = &user {
                            ui.horizontal(|ui| {
                                let (rect, _) =
                                    ui.allocate_exact_size(Vec2::new(26.0, 26.0), Sense::hover());
                                widgets::paint_avatar(
                                    ui.painter(),
                                    rect.center(),
                                    12.0,
                                    Some(user),
                                    false,
                                    &p,
                                    false,
                                );
                                ui.label(
                                    RichText::new(format!(
                                        "Signed in as {} (@{})",
                                        user.display_name(),
                                        user.login
                                    ))
                                    .size(12.0)
                                    .color(p.text_muted),
                                );
                            });
                            ui.add_space(10.0);
                        }
                        ui.label(
                            RichText::new("Let's get started!")
                                .size(30.0)
                                .family(theme::semibold_family())
                                .color(p.text),
                        );
                        ui.add_space(6.0);
                        ui.add(egui::Label::new(
                            RichText::new(
                                "GitHub Desktop is now native, fast, and built for your computer.",
                            )
                            .size(13.5)
                            .color(p.text_muted),
                        ));
                        ui.add_space(18.0);
                        let button_width = (left_width - 12.0).clamp(330.0, 440.0);
                        if self.config.token.is_none() {
                            if widgets::welcome_button(
                                ui,
                                button_width,
                                "Sign in to GitHub.com",
                                Icon::User,
                                true,
                                &p,
                            )
                            .clicked()
                            {
                                self.pending.push(Action::OpenDialog(DialogKind::SignIn));
                            }
                            ui.add_space(8.0);
                        }
                        if widgets::welcome_button(
                            ui,
                            button_width,
                            "Add an Existing Repository from your Hard Drive",
                            Icon::Repo,
                            false,
                            &p,
                        )
                        .clicked()
                        {
                            self.pending.push(Action::BrowseAddExisting);
                        }
                        ui.add_space(8.0);
                        if widgets::welcome_button(
                            ui,
                            button_width,
                            "Clone a Repository from the Internet...",
                            Icon::Fetch,
                            false,
                            &p,
                        )
                        .clicked()
                        {
                            self.pending.push(Action::OpenDialog(DialogKind::Clone));
                        }
                        ui.add_space(8.0);
                        if widgets::welcome_button(
                            ui,
                            button_width,
                            "Create a New Repository on your Hard Drive...",
                            Icon::Plus,
                            false,
                            &p,
                        )
                        .clicked()
                        {
                            self.pending.push(Action::OpenDialog(DialogKind::NewRepo));
                        }

                        let recents = self.config.recent_repos.clone();
                        if !recents.is_empty() {
                            ui.add_space(18.0);
                            widgets::section_label(ui, "RECENT REPOSITORIES", &p);
                            widgets::input_frame(&p).show(ui, |ui| {
                                ui.set_width(button_width - 18.0);
                                ui.add(
                                    egui::TextEdit::singleline(&mut self.repo_filter)
                                        .frame(false)
                                        .hint_text("Search repositories")
                                        .desired_width(f32::INFINITY),
                                );
                            });
                            ui.add_space(4.0);
                            let filter = self.repo_filter.trim().to_lowercase();
                            let mut shown = 0usize;
                            for path in recents.iter().take(if filter.is_empty() {
                                5
                            } else {
                                recents.len()
                            }) {
                                let path_buf = PathBuf::from(path);
                                let title = path_buf
                                    .file_name()
                                    .map(|value| value.to_string_lossy().into_owned())
                                    .unwrap_or_else(|| path.clone());
                                if !filter.is_empty()
                                    && !title.to_lowercase().contains(&filter)
                                    && !path.to_lowercase().contains(&filter)
                                {
                                    continue;
                                }
                                shown += 1;
                                if widgets::menu_row(
                                    ui,
                                    button_width,
                                    &title,
                                    Some(path.as_str()),
                                    Some(Icon::Repo),
                                    false,
                                    false,
                                    &p,
                                )
                                .clicked()
                                {
                                    self.pending.push(Action::OpenRepo(path_buf));
                                }
                            }
                            if shown == 0 {
                                ui.label(
                                    RichText::new("No repositories match your search.")
                                        .size(12.0)
                                        .color(p.text_muted),
                                );
                            }
                        }
                    });
                    ui.add_space(20.0);
                    let illus_width = (full.x * 0.36).clamp(260.0, 420.0);
                    let illus_height = (full.y * 0.58).clamp(280.0, 460.0);
                    let (rect, _) = ui
                        .allocate_exact_size(Vec2::new(illus_width, illus_height), Sense::hover());
                    widgets::paint_welcome_illustration(ui.painter(), rect, &p);
                });
            });
    }

    fn render_dialog(&mut self, ctx: &egui::Context) {
        let Some(kind) = self.active_dialog else {
            return;
        };
        let (title, width) = match kind {
            DialogKind::SignIn => ("Sign in to GitHub", 470.0),
            DialogKind::Clone => ("Clone a repository", 620.0),
            DialogKind::NewRepo => ("Create a new repository", 520.0),
            DialogKind::Options => ("Preferences", 540.0),
            DialogKind::Publish => ("Publish repository", 500.0),
        };
        let p = self.palette;
        let frame = egui::Frame::window(&ctx.style())
            .fill(p.overlay)
            .stroke(Stroke::new(1.0_f32, p.border_strong))
            .corner_radius(CornerRadius::same(10))
            .inner_margin(Margin::symmetric(16, 12));
        let backdrop = if p.dark {
            Color32::from_rgba_unmultiplied(6, 8, 12, 153)
        } else {
            Color32::from_rgba_unmultiplied(29, 35, 46, 102)
        };
        egui::Area::new(egui::Id::new("dialog_backdrop"))
            .order(egui::Order::Middle)
            .fixed_pos(Pos2::ZERO)
            .show(ctx, |ui| {
                let (rect, _) = ui.allocate_exact_size(ctx.screen_rect().size(), Sense::click());
                ui.painter()
                    .rect_filled(rect, CornerRadius::same(0), backdrop);
            });
        let mut open = true;
        egui::Window::new(title)
            .order(egui::Order::Foreground)
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .default_width(width)
            .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
            .frame(frame)
            .show(ctx, |ui| {
                ui.set_width(width);
                match kind {
                    DialogKind::SignIn => self.signin_dialog_ui(ui),
                    DialogKind::Clone => self.clone_dialog_ui(ui),
                    DialogKind::NewRepo => self.new_repo_dialog_ui(ui),
                    DialogKind::Options => self.options_dialog_ui(ui),
                    DialogKind::Publish => self.publish_dialog_ui(ui),
                }
            });
        if !open {
            self.active_dialog = None;
            self.dialog_error = None;
        }
    }

    fn signin_dialog_ui(&mut self, ui: &mut Ui) {
        let p = self.palette;
        let busy = self.busy.is_some();
        ui.label(
            RichText::new("Connect your GitHub account")
                .size(15.5)
                .family(theme::semibold_family())
                .color(p.text),
        );
        ui.label(
            RichText::new(
                "Browse and clone your repositories, then publish new branches with one click.",
            )
            .size(12.5)
            .color(p.text_muted),
        );
        ui.add_space(10.0);
        if widgets::action_button(
            ui,
            "Use GitHub CLI session",
            ui.available_width(),
            34.0,
            false,
            !busy,
            &p,
        )
        .clicked()
        {
            self.pending.push(Action::SignInGh);
        }
        ui.label(
            RichText::new("Uses the account already signed in with `gh auth login`.")
                .size(11.0)
                .color(p.text_muted),
        );
        ui.add_space(10.0);
        ui.separator();
        ui.add_space(6.0);
        ui.label(
            RichText::new("Personal access token")
                .size(12.0)
                .color(p.text),
        );
        let token_response = widgets::input_frame(&p)
            .show(ui, |ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut self.signin_token)
                        .password(true)
                        .frame(false)
                        .hint_text("ghp_... or github_pat_...")
                        .desired_width(f32::INFINITY),
                )
            })
            .inner;
        let enter_pressed =
            token_response.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter));
        if enter_pressed && !busy && !self.signin_token.trim().is_empty() {
            self.pending.push(Action::SignInToken);
        }
        ui.add_space(4.0);
        if widgets::action_button(
            ui,
            "Create a token on GitHub",
            190.0,
            28.0,
            false,
            !busy,
            &p,
        )
        .clicked()
        {
            self.pending.push(Action::OpenUrl(
                "https://github.com/settings/tokens/new?scopes=repo,read:user&description=GitHub%20Desktop%20Rust"
                    .to_string(),
            ));
        }
        ui.label(
            RichText::new(
                "Use the repo and read:user scopes. The token is saved in your config file with owner-only permissions.",
            )
            .size(11.0)
            .color(p.text_muted),
        );
        if let Some(error) = self.dialog_error.clone() {
            ui.add_space(8.0);
            widgets::error_box(ui, &error, &p);
        }
        if busy {
            ui.add_space(6.0);
            widgets::busy_row(ui, self.busy.as_deref().unwrap_or("Working..."), &p);
        }
        ui.add_space(10.0);
        let can_sign_in = !busy && !self.signin_token.trim().is_empty();
        dialog_button_row(ui, |ui| {
            if widgets::action_button(ui, "Sign in", 100.0, 32.0, true, can_sign_in, &p).clicked()
                && can_sign_in
            {
                self.pending.push(Action::SignInToken);
            }
            if widgets::action_button(ui, "Cancel", 88.0, 32.0, false, true, &p).clicked() {
                self.pending.push(Action::CloseDialog);
            }
        });
    }

    fn clone_dialog_ui(&mut self, ui: &mut Ui) {
        let p = self.palette;
        let busy = self.busy.is_some();
        ui.label(
            RichText::new("Pick a repository from your account or enter any Git URL.")
                .size(12.5)
                .color(p.text_muted),
        );

        if self.config.token.is_some() {
            ui.add_space(8.0);
            widgets::section_label(ui, "YOUR REPOSITORIES", &p);
            ui.horizontal(|ui| {
                let row_width = ui.available_width();
                let input_width = (row_width - 96.0).max(160.0);
                widgets::input_frame(&p).show(ui, |ui| {
                    ui.set_width(input_width - 18.0);
                    ui.add(
                        egui::TextEdit::singleline(&mut self.clone_filter)
                            .frame(false)
                            .hint_text("Filter repositories")
                            .desired_width(f32::INFINITY),
                    );
                });
                let can_refresh = !busy && !self.github_repos_loading;
                if widgets::action_button(
                    ui,
                    if self.github_repos_loading {
                        "Loading..."
                    } else {
                        "Refresh"
                    },
                    88.0,
                    30.0,
                    false,
                    can_refresh,
                    &p,
                )
                .clicked()
                    && can_refresh
                {
                    self.pending.push(Action::LoadRepos);
                }
            });
            ui.add_space(4.0);
            if self.github_repos_loading {
                widgets::busy_row(ui, "Loading your repositories...", &p);
            } else {
                let repos = self.github_repos.clone();
                let filter = self.clone_filter.trim().to_lowercase();
                ScrollArea::vertical()
                    .id_salt("clone_repo_list")
                    .max_height(176.0)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.spacing_mut().item_spacing.y = 2.0;
                        let mut shown = 0usize;
                        for repo in &repos {
                            if !filter.is_empty()
                                && !repo.full_name.to_lowercase().contains(&filter)
                            {
                                continue;
                            }
                            let selected = self.clone_selected_repo.as_deref()
                                == Some(repo.full_name.as_str());
                            let subtitle = repo
                                .description
                                .as_deref()
                                .filter(|value| !value.trim().is_empty())
                                .unwrap_or(if repo.private {
                                    "Private repository"
                                } else {
                                    "Public repository"
                                });
                            let width = ui.available_width();
                            let icon = if repo.private { Icon::Lock } else { Icon::Repo };
                            if widgets::menu_row(
                                ui,
                                width,
                                &repo.full_name,
                                Some(subtitle),
                                Some(icon),
                                selected,
                                false,
                                &p,
                            )
                            .clicked()
                            {
                                self.clone_selected_repo = Some(repo.full_name.clone());
                                self.clone_url = repo.clone_url.clone();
                            }
                            shown += 1;
                        }
                        if shown == 0 {
                            ui.label(
                                RichText::new("No repositories match your filter.")
                                    .size(12.0)
                                    .color(p.text_muted),
                            );
                        }
                    });
            }
        } else {
            ui.add_space(8.0);
            widgets::info_box(
                ui,
                "Sign in to GitHub.com to browse your repositories. You can still clone any public repository with a URL below.",
                &p,
            );
            ui.add_space(6.0);
            if widgets::action_button(ui, "Sign in to GitHub.com", 190.0, 32.0, true, !busy, &p)
                .clicked()
            {
                self.pending.push(Action::OpenDialog(DialogKind::SignIn));
            }
        }

        ui.add_space(10.0);
        ui.separator();
        ui.add_space(6.0);
        ui.label(RichText::new("Repository URL").size(12.0).color(p.text));
        widgets::input_frame(&p).show(ui, |ui| {
            ui.add(
                egui::TextEdit::singleline(&mut self.clone_url)
                    .frame(false)
                    .hint_text("https://github.com/owner/repository.git")
                    .desired_width(f32::INFINITY),
            );
        });
        ui.add_space(6.0);
        ui.label(RichText::new("Local path").size(12.0).color(p.text));
        let destination = if self.clone_url.trim().is_empty() {
            "Choose a repository or enter a URL".to_string()
        } else {
            let parent = config::expand_home(&self.clone_parent);
            parent
                .join(git_ops::repo_name_from_url(&self.clone_url))
                .to_string_lossy()
                .into_owned()
        };
        ui.horizontal(|ui| {
            let row_width = ui.available_width();
            let path_width = (row_width - 100.0).max(140.0);
            widgets::input_frame(&p).show(ui, |ui| {
                ui.set_width(path_width - 18.0);
                ui.add(
                    egui::Label::new(
                        RichText::new(&destination)
                            .monospace()
                            .size(11.0)
                            .color(p.text_muted),
                    )
                    .truncate(),
                );
            });
            if widgets::action_button(ui, "Choose...", 92.0, 30.0, false, !busy, &p).clicked() {
                self.pending.push(Action::BrowseCloneParent);
            }
        });
        if let Some(error) = self.dialog_error.clone() {
            ui.add_space(8.0);
            widgets::error_box(ui, &error, &p);
        }
        if busy {
            ui.add_space(6.0);
            widgets::busy_row(ui, self.busy.as_deref().unwrap_or("Working..."), &p);
        }
        ui.add_space(10.0);
        let can_clone = !busy && !self.clone_url.trim().is_empty();
        dialog_button_row(ui, |ui| {
            if widgets::action_button(ui, "Clone", 96.0, 32.0, true, can_clone, &p).clicked()
                && can_clone
            {
                self.pending.push(Action::CloneRepository);
            }
            if widgets::action_button(ui, "Cancel", 88.0, 32.0, false, true, &p).clicked() {
                self.pending.push(Action::CloseDialog);
            }
        });
    }

    fn new_repo_dialog_ui(&mut self, ui: &mut Ui) {
        let p = self.palette;
        let busy = self.busy.is_some();
        ui.label(
            RichText::new("Start a new Git repository on this computer.")
                .size(12.5)
                .color(p.text_muted),
        );
        ui.add_space(8.0);
        ui.label(RichText::new("Repository name").size(12.0).color(p.text));
        widgets::input_frame(&p).show(ui, |ui| {
            ui.add(
                egui::TextEdit::singleline(&mut self.new_repo_name)
                    .frame(false)
                    .hint_text("my-project")
                    .desired_width(f32::INFINITY),
            );
        });
        ui.add_space(6.0);
        ui.label(RichText::new("Local path").size(12.0).color(p.text));
        let destination = {
            let parent = config::expand_home(&self.new_repo_parent);
            let name = self.new_repo_name.trim();
            if name.is_empty() {
                parent.to_string_lossy().into_owned()
            } else {
                parent.join(name).to_string_lossy().into_owned()
            }
        };
        ui.horizontal(|ui| {
            let row_width = ui.available_width();
            let path_width = (row_width - 100.0).max(140.0);
            widgets::input_frame(&p).show(ui, |ui| {
                ui.set_width(path_width - 18.0);
                ui.add(
                    egui::Label::new(
                        RichText::new(&destination)
                            .monospace()
                            .size(11.0)
                            .color(p.text_muted),
                    )
                    .truncate(),
                );
            });
            if widgets::action_button(ui, "Choose...", 92.0, 30.0, false, !busy, &p).clicked() {
                self.pending.push(Action::BrowseNewRepoParent);
            }
        });
        ui.add_space(8.0);
        widgets::checkbox(
            ui,
            &mut self.new_repo_readme,
            "Initialize this repository with a README",
            &p,
        );
        if let Some(error) = self.dialog_error.clone() {
            ui.add_space(8.0);
            widgets::error_box(ui, &error, &p);
        }
        ui.add_space(10.0);
        let can_create = !busy && !self.new_repo_name.trim().is_empty();
        dialog_button_row(ui, |ui| {
            if widgets::action_button(ui, "Create repository", 140.0, 32.0, true, can_create, &p)
                .clicked()
                && can_create
            {
                self.pending.push(Action::CreateNewRepo);
            }
            if widgets::action_button(ui, "Cancel", 88.0, 32.0, false, true, &p).clicked() {
                self.pending.push(Action::CloseDialog);
            }
        });
    }

    fn options_dialog_ui(&mut self, ui: &mut Ui) {
        let p = self.palette;
        let user = self.config.user.clone();
        widgets::section_label(ui, "GIT IDENTITY", &p);
        ui.label(
            RichText::new("Used for commits when your Git configuration has no name or email.")
                .size(12.0)
                .color(p.text_muted),
        );
        ui.add_space(4.0);
        ui.label(RichText::new("Name").size(12.0).color(p.text));
        widgets::input_frame(&p).show(ui, |ui| {
            ui.add(
                egui::TextEdit::singleline(&mut self.opt_name)
                    .frame(false)
                    .hint_text("Your name")
                    .desired_width(f32::INFINITY),
            );
        });
        ui.add_space(6.0);
        ui.label(RichText::new("Email").size(12.0).color(p.text));
        widgets::input_frame(&p).show(ui, |ui| {
            ui.add(
                egui::TextEdit::singleline(&mut self.opt_email)
                    .frame(false)
                    .hint_text("you@example.com")
                    .desired_width(f32::INFINITY),
            );
        });
        if let Some(user) = &user {
            ui.add_space(6.0);
            if widgets::action_button(
                ui,
                "Use GitHub account details",
                220.0,
                28.0,
                false,
                true,
                &p,
            )
            .clicked()
            {
                self.opt_name = user.display_name().to_string();
                self.opt_email = user.noreply_email();
            }
        }

        ui.add_space(10.0);
        ui.separator();
        ui.add_space(6.0);
        widgets::section_label(ui, "APPEARANCE", &p);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 16.0;
            if widgets::radio_button(ui, self.opt_theme == ThemePreference::Light, "Light", &p)
                .clicked()
            {
                self.opt_theme = ThemePreference::Light;
            }
            if widgets::radio_button(ui, self.opt_theme == ThemePreference::Dark, "Dark", &p)
                .clicked()
            {
                self.opt_theme = ThemePreference::Dark;
            }
            if widgets::radio_button(ui, self.opt_theme == ThemePreference::System, "System", &p)
                .clicked()
            {
                self.opt_theme = ThemePreference::System;
            }
        });

        ui.add_space(10.0);
        ui.separator();
        ui.add_space(6.0);
        widgets::section_label(ui, "ACCOUNT", &p);
        if let Some(user) = &user {
            ui.horizontal(|ui| {
                let (rect, _) = ui.allocate_exact_size(Vec2::new(30.0, 30.0), Sense::hover());
                widgets::paint_avatar(
                    ui.painter(),
                    rect.center(),
                    13.0,
                    Some(user),
                    false,
                    &p,
                    false,
                );
                ui.label(
                    RichText::new(format!(
                        "Signed in as {} (@{})",
                        user.display_name(),
                        user.login
                    ))
                    .size(12.5)
                    .color(p.text),
                );
            });
            ui.add_space(4.0);
            if widgets::action_button(ui, "Sign out", 100.0, 30.0, false, true, &p).clicked() {
                self.pending.push(Action::SignOut);
            }
        } else {
            ui.label(
                RichText::new("Not signed in to GitHub.")
                    .size(12.5)
                    .color(p.text_muted),
            );
            ui.add_space(4.0);
            if widgets::action_button(ui, "Sign in to GitHub.com", 190.0, 30.0, false, true, &p)
                .clicked()
            {
                self.pending.push(Action::OpenDialog(DialogKind::SignIn));
            }
        }

        if let Some(error) = self.dialog_error.clone() {
            ui.add_space(8.0);
            widgets::error_box(ui, &error, &p);
        }
        ui.add_space(10.0);
        dialog_button_row(ui, |ui| {
            if widgets::action_button(ui, "Save", 96.0, 32.0, true, true, &p).clicked() {
                self.pending.push(Action::SaveOptions);
            }
            if widgets::action_button(ui, "Cancel", 88.0, 32.0, false, true, &p).clicked() {
                self.pending.push(Action::CloseDialog);
            }
        });
    }

    fn publish_dialog_ui(&mut self, ui: &mut Ui) {
        let p = self.palette;
        let busy = self.busy.is_some();
        let signed_in = self.config.user.is_some() && self.config.token.is_some();
        let has_commits = self
            .repo
            .as_ref()
            .map(|repo| repo.has_commits)
            .unwrap_or(false);

        if !signed_in {
            ui.label(
                RichText::new("Publish this repository to GitHub")
                    .size(15.5)
                    .family(theme::semibold_family())
                    .color(p.text),
            );
            ui.add_space(4.0);
            widgets::info_box(
                ui,
                "Sign in to GitHub.com before publishing a repository.",
                &p,
            );
            if let Some(error) = self.dialog_error.clone() {
                ui.add_space(8.0);
                widgets::error_box(ui, &error, &p);
            }
            ui.add_space(10.0);
            dialog_button_row(ui, |ui| {
                if widgets::action_button(ui, "Sign in to GitHub.com", 190.0, 32.0, true, !busy, &p)
                    .clicked()
                {
                    self.pending.push(Action::OpenDialog(DialogKind::SignIn));
                }
                if widgets::action_button(ui, "Cancel", 88.0, 32.0, false, true, &p).clicked() {
                    self.pending.push(Action::CloseDialog);
                }
            });
            return;
        }

        ui.label(
            RichText::new("Create a repository on GitHub and push your current branch.")
                .size(12.5)
                .color(p.text_muted),
        );
        ui.add_space(8.0);
        ui.label(RichText::new("Repository name").size(12.0).color(p.text));
        widgets::input_frame(&p).show(ui, |ui| {
            ui.add(
                egui::TextEdit::singleline(&mut self.publish_name)
                    .frame(false)
                    .hint_text("repository-name")
                    .desired_width(f32::INFINITY),
            );
        });
        ui.add_space(6.0);
        ui.label(
            RichText::new("Description (optional)")
                .size(12.0)
                .color(p.text),
        );
        widgets::input_frame(&p).show(ui, |ui| {
            ui.add(
                egui::TextEdit::multiline(&mut self.publish_description)
                    .frame(false)
                    .hint_text("What is this repository for?")
                    .desired_width(f32::INFINITY)
                    .desired_rows(2),
            );
        });
        ui.add_space(8.0);
        widgets::checkbox(
            ui,
            &mut self.publish_private,
            "Keep this repository private",
            &p,
        );
        if !has_commits {
            ui.add_space(6.0);
            widgets::info_box(
                ui,
                "Make at least one commit before publishing this repository.",
                &p,
            );
        }
        if let Some(error) = self.dialog_error.clone() {
            ui.add_space(8.0);
            widgets::error_box(ui, &error, &p);
        }
        if busy {
            ui.add_space(6.0);
            widgets::busy_row(ui, self.busy.as_deref().unwrap_or("Publishing..."), &p);
        }
        ui.add_space(10.0);
        let can_publish = !busy && has_commits && !self.publish_name.trim().is_empty();
        dialog_button_row(ui, |ui| {
            if widgets::action_button(ui, "Publish", 100.0, 32.0, true, can_publish, &p).clicked()
                && can_publish
            {
                self.pending.push(Action::PublishRepository);
            }
            if widgets::action_button(ui, "Cancel", 88.0, 32.0, false, true, &p).clicked() {
                self.pending.push(Action::CloseDialog);
            }
        });
    }

    fn render_popovers(&mut self, ctx: &egui::Context) {
        if self.active_dialog.is_some()
            || !(self.show_repo_menu
                || self.show_branch_menu
                || self.show_account_menu
                || self.open_menu.is_some())
        {
            return;
        }
        let mut close_all = false;
        let screen = ctx.screen_rect();
        egui::Area::new(egui::Id::new("popover_backdrop"))
            .order(egui::Order::Middle)
            .fixed_pos(Pos2::new(0.0, 24.0))
            .show(ctx, |ui| {
                let (_, response) = ui.allocate_exact_size(
                    Vec2::new(screen.width(), (screen.height() - 24.0).max(0.0)),
                    Sense::click(),
                );
                if response.clicked() {
                    close_all = true;
                }
            });
        if close_all {
            self.show_repo_menu = false;
            self.show_branch_menu = false;
            self.show_account_menu = false;
            self.open_menu = None;
            return;
        }
        if self.open_menu.is_some() {
            self.render_menu_popup(ctx);
        }
        if self.show_repo_menu {
            self.render_repo_menu(ctx);
        }
        if self.show_branch_menu {
            self.render_branch_menu(ctx);
        }
        if self.show_account_menu {
            self.render_account_menu(ctx);
        }
    }

    fn render_repo_menu(&mut self, ctx: &egui::Context) {
        let p = self.palette;
        let recents = self.config.recent_repos.clone();
        let current_root = self.repo.as_ref().map(|repo| repo.root.clone());
        egui::Area::new(egui::Id::new("repo_menu"))
            .order(egui::Order::Foreground)
            .fixed_pos(Pos2::new(6.0, 67.0))
            .show(ctx, |ui| {
                popover_frame(&p).show(ui, |ui| {
                    ui.set_width(314.0);
                    widgets::section_label(ui, "RECENT REPOSITORIES", &p);
                    widgets::input_frame(&p).show(ui, |ui| {
                        ui.add(
                            egui::TextEdit::singleline(&mut self.repo_filter)
                                .frame(false)
                                .hint_text("Search repositories")
                                .desired_width(f32::INFINITY),
                        );
                    });
                    ui.add_space(4.0);
                    if recents.is_empty() {
                        ui.label(
                            RichText::new("No recent repositories.")
                                .size(12.0)
                                .color(p.text_muted),
                        );
                    } else {
                        let filter = self.repo_filter.trim().to_lowercase();
                        let mut shown = 0usize;
                        ScrollArea::vertical()
                            .id_salt("recent_repos_menu")
                            .max_height(260.0)
                            .auto_shrink([false, false])
                            .show(ui, |ui| {
                                ui.spacing_mut().item_spacing.y = 2.0;
                                for path in &recents {
                                    let path_buf = PathBuf::from(path);
                                    let title = path_buf
                                        .file_name()
                                        .map(|value| value.to_string_lossy().into_owned())
                                        .unwrap_or_else(|| path.clone());
                                    if !filter.is_empty()
                                        && !title.to_lowercase().contains(&filter)
                                        && !path.to_lowercase().contains(&filter)
                                    {
                                        continue;
                                    }
                                    shown += 1;
                                    let selected = current_root
                                        .as_ref()
                                        .map(|root| root == &path_buf)
                                        .unwrap_or(false);
                                    if widgets::menu_row(
                                        ui,
                                        298.0,
                                        &title,
                                        Some(path.as_str()),
                                        Some(Icon::Repo),
                                        selected,
                                        false,
                                        &p,
                                    )
                                    .clicked()
                                    {
                                        self.show_repo_menu = false;
                                        self.pending.push(Action::OpenRepo(path_buf));
                                    }
                                }
                                if shown == 0 {
                                    ui.label(
                                        RichText::new("No repositories match your search.")
                                            .size(12.0)
                                            .color(p.text_muted),
                                    );
                                }
                            });
                    }
                    ui.add_space(4.0);
                    ui.separator();
                    ui.add_space(4.0);
                    if widgets::menu_row(
                        ui,
                        298.0,
                        "Clone repository...",
                        Some("Get a repository from GitHub or a URL"),
                        Some(Icon::Fetch),
                        false,
                        false,
                        &p,
                    )
                    .clicked()
                    {
                        self.show_repo_menu = false;
                        self.pending.push(Action::OpenDialog(DialogKind::Clone));
                    }
                    if widgets::menu_row(
                        ui,
                        298.0,
                        "Add existing repository...",
                        Some("Open a repository on this computer"),
                        Some(Icon::Repo),
                        false,
                        false,
                        &p,
                    )
                    .clicked()
                    {
                        self.show_repo_menu = false;
                        self.pending.push(Action::BrowseAddExisting);
                    }
                    if widgets::menu_row(
                        ui,
                        298.0,
                        "Create new repository...",
                        Some("Start a new Git repository"),
                        Some(Icon::Plus),
                        false,
                        false,
                        &p,
                    )
                    .clicked()
                    {
                        self.show_repo_menu = false;
                        self.pending.push(Action::OpenDialog(DialogKind::NewRepo));
                    }
                });
            });
    }

    fn render_branch_menu(&mut self, ctx: &egui::Context) {
        let p = self.palette;
        let branches = self
            .repo
            .as_ref()
            .map(|repo| repo.branches.clone())
            .unwrap_or_default();
        let current_branch = self
            .repo
            .as_ref()
            .map(|repo| repo.branch.clone())
            .unwrap_or_default();
        let detached = self
            .repo
            .as_ref()
            .map(|repo| repo.detached)
            .unwrap_or(false);
        let busy = self.busy.is_some();

        egui::Area::new(egui::Id::new("branch_menu"))
            .order(egui::Order::Foreground)
            .fixed_pos(Pos2::new(226.0, 67.0))
            .show(ctx, |ui| {
                popover_frame(&p).show(ui, |ui| {
                    ui.set_width(294.0);
                    widgets::section_label(ui, "SWITCH BRANCH", &p);
                    widgets::input_frame(&p).show(ui, |ui| {
                        ui.add(
                            egui::TextEdit::singleline(&mut self.branch_filter)
                                .frame(false)
                                .hint_text("Filter branches")
                                .desired_width(f32::INFINITY),
                        );
                    });
                    ui.add_space(4.0);
                    let filter = self.branch_filter.trim().to_lowercase();
                    let mut names: Vec<String> = Vec::new();
                    if !detached
                        && (filter.is_empty() || current_branch.to_lowercase().contains(&filter))
                    {
                        names.push(current_branch.clone());
                    }
                    for branch in &branches {
                        if branch == &current_branch {
                            continue;
                        }
                        if filter.is_empty() || branch.to_lowercase().contains(&filter) {
                            names.push(branch.clone());
                        }
                    }
                    ScrollArea::vertical()
                        .id_salt("branch_menu_list")
                        .max_height(210.0)
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            ui.spacing_mut().item_spacing.y = 2.0;
                            if names.is_empty() {
                                ui.label(
                                    RichText::new("No branches found.")
                                        .size(12.0)
                                        .color(p.text_muted),
                                );
                            }
                            for name in &names {
                                let selected = !detached && name == &current_branch;
                                if widgets::menu_row(
                                    ui,
                                    278.0,
                                    name,
                                    None,
                                    Some(Icon::Branch),
                                    selected,
                                    false,
                                    &p,
                                )
                                .clicked()
                                {
                                    self.show_branch_menu = false;
                                    if !selected && !busy {
                                        self.pending.push(Action::SwitchBranch(name.clone()));
                                    }
                                }
                            }
                        });
                    ui.add_space(6.0);
                    ui.separator();
                    ui.add_space(4.0);
                    widgets::section_label(ui, "NEW BRANCH", &p);
                    widgets::input_frame(&p).show(ui, |ui| {
                        ui.add(
                            egui::TextEdit::singleline(&mut self.new_branch_name)
                                .frame(false)
                                .hint_text("New branch name")
                                .desired_width(f32::INFINITY),
                        );
                    });
                    ui.add_space(6.0);
                    let can_create = !busy && !self.new_branch_name.trim().is_empty();
                    if widgets::action_button(
                        ui,
                        "Create branch",
                        278.0,
                        30.0,
                        true,
                        can_create,
                        &p,
                    )
                    .clicked()
                        && can_create
                    {
                        self.show_branch_menu = false;
                        self.pending
                            .push(Action::CreateBranch(self.new_branch_name.clone()));
                    }
                });
            });
    }

    fn render_account_menu(&mut self, ctx: &egui::Context) {
        let p = self.palette;
        let user = self.config.user.clone();
        let screen = ctx.screen_rect();
        let x = (screen.right() - 300.0 - 12.0).max(12.0);
        egui::Area::new(egui::Id::new("account_menu"))
            .order(egui::Order::Foreground)
            .fixed_pos(Pos2::new(x, 67.0))
            .show(ctx, |ui| {
                popover_frame(&p).show(ui, |ui| {
                    ui.set_width(284.0);
                    if let Some(user) = &user {
                        ui.horizontal(|ui| {
                            let (rect, _) =
                                ui.allocate_exact_size(Vec2::new(44.0, 44.0), Sense::hover());
                            widgets::paint_avatar(
                                ui.painter(),
                                rect.center(),
                                20.0,
                                Some(user),
                                false,
                                &p,
                                false,
                            );
                            ui.vertical(|ui| {
                                ui.label(
                                    RichText::new(user.display_name())
                                        .size(13.5)
                                        .family(theme::medium_family())
                                        .color(p.text),
                                );
                                ui.label(
                                    RichText::new(format!("@{} · github.com", user.login))
                                        .size(11.5)
                                        .color(p.text_muted),
                                );
                            });
                        });
                        ui.add_space(4.0);
                        ui.separator();
                        ui.add_space(4.0);
                    }
                    if user.is_none()
                        && widgets::menu_row(
                            ui,
                            268.0,
                            "Sign in to GitHub.com",
                            Some("Connect your GitHub account"),
                            Some(Icon::User),
                            false,
                            false,
                            &p,
                        )
                        .clicked()
                    {
                        self.show_account_menu = false;
                        self.pending.push(Action::OpenDialog(DialogKind::SignIn));
                    }
                    if widgets::menu_row(
                        ui,
                        268.0,
                        "Preferences...",
                        Some("Git identity, appearance, and account"),
                        Some(Icon::Repo),
                        false,
                        false,
                        &p,
                    )
                    .clicked()
                    {
                        self.show_account_menu = false;
                        self.pending.push(Action::OpenDialog(DialogKind::Options));
                    }
                    if user.is_some()
                        && widgets::menu_row(
                            ui,
                            268.0,
                            "Sign out",
                            None,
                            Some(Icon::Close),
                            false,
                            true,
                            &p,
                        )
                        .clicked()
                    {
                        self.show_account_menu = false;
                        self.pending.push(Action::SignOut);
                    }
                });
            });
    }

    fn render_toast(&mut self, ctx: &egui::Context) {
        let Some(toast) = self.toast.clone() else {
            return;
        };
        if toast.created.elapsed() > Duration::from_secs(4) {
            self.toast = None;
            return;
        }
        let p = self.palette;
        let toast_font = FontId::proportional(12.5);
        egui::Area::new(egui::Id::new("toast"))
            .order(egui::Order::Foreground)
            .anchor(Align2::CENTER_BOTTOM, [0.0, -18.0])
            .show(ctx, |ui| {
                let width = (widgets::text_width(ui, &toast.message, &toast_font) + 48.0)
                    .clamp(180.0, 560.0);
                egui::Frame::new()
                    .fill(p.overlay)
                    .stroke(Stroke::new(1.0_f32, p.border_strong))
                    .corner_radius(CornerRadius::same(10))
                    .inner_margin(Margin::symmetric(14, 10))
                    .show(ui, |ui| {
                        ui.set_width(width - 28.0);
                        ui.add(egui::Label::new(
                            RichText::new(&toast.message).size(12.5).color(p.text),
                        ));
                    });
            });
        ctx.request_repaint_after(Duration::from_millis(200));
    }
}

fn paint_shortcut_line(
    ui: &mut Ui,
    painter: &egui::Painter,
    pos: Pos2,
    prefix: &str,
    keys: &[&str],
    p: &Palette,
    font: &FontId,
) {
    let prefix_color = if p.dark {
        Color32::from_rgb(140, 147, 153)
    } else {
        p.text_muted
    };
    painter.text(
        Pos2::new(pos.x, pos.y),
        Align2::LEFT_CENTER,
        prefix,
        font.clone(),
        prefix_color,
    );
    let mut x = pos.x + widgets::text_width(ui, prefix, font) + 4.5;
    let key_font = FontId::proportional(9.2);
    let key_text_color = if p.dark {
        Color32::from_rgb(184, 192, 199)
    } else {
        p.text
    };
    for (index, key) in keys.iter().enumerate() {
        if index > 0 {
            painter.text(
                Pos2::new(x + 4.0, pos.y),
                Align2::CENTER_CENTER,
                "+",
                font.clone(),
                prefix_color,
            );
            x += 8.0;
        }
        let key_width = widgets::text_width(ui, key, &key_font);
        let key_rect =
            Rect::from_min_size(Pos2::new(x, pos.y - 7.25), Vec2::new(key_width + 8.8, 15.0));
        painter.rect_filled(key_rect, CornerRadius::same(2), p.keycap_bg);
        painter.rect_stroke(
            key_rect,
            CornerRadius::same(2),
            Stroke::new(1.0_f32, p.keycap_border),
            StrokeKind::Inside,
        );
        painter.text(
            key_rect.center(),
            Align2::CENTER_CENTER,
            *key,
            key_font.clone(),
            key_text_color,
        );
        x += key_rect.width();
    }
}

fn card_button(
    ui: &mut Ui,
    painter: &egui::Painter,
    rect: Rect,
    label: &str,
    enabled: bool,
    p: &Palette,
) -> bool {
    let response = ui.interact(
        rect,
        egui::Id::new(("no_changes_button", label)),
        Sense::click(),
    );
    let hovered = enabled && response.hovered();
    let fill = if hovered {
        p.card_button_hover
    } else {
        p.card_button_bg
    };
    painter.rect_filled(rect, CornerRadius::same(4), fill);
    painter.rect_stroke(
        rect,
        CornerRadius::same(4),
        Stroke::new(
            1.0_f32,
            if enabled {
                p.card_button_border
            } else {
                p.border_strong
            },
        ),
        StrokeKind::Inside,
    );
    let font = FontId::proportional(10.0);
    let fitted = widgets::truncate_to_width(ui, label, (rect.width() - 14.0).max(20.0), &font);
    painter.text(
        rect.center(),
        Align2::CENTER_CENTER,
        fitted,
        font,
        if enabled { p.text } else { p.text_faint },
    );
    enabled && response.clicked()
}

fn no_local_changes_ui(
    ui: &mut Ui,
    p: &Palette,
    editor_label: &str,
    has_github: bool,
    actions: &mut Vec<Action>,
) {
    let panel_rect = ui.max_rect();
    let content_width = 504.0_f32.min((panel_rect.width() - 48.0).max(320.0));
    let left = panel_rect.center().x - content_width / 2.0 - 2.0;
    let top = panel_rect.top() + 40.0;
    let painter = ui.painter().clone();
    let heading_font = FontId::proportional(26.9);
    let title_font = theme::medium_font(10.32);
    let body_font = FontId::proportional(10.0);
    let small_font = FontId::proportional(9.6);
    let body_color = if p.dark {
        Color32::from_rgb(204, 211, 217)
    } else {
        p.text_muted
    };
    let secondary_color = if p.dark {
        Color32::from_rgb(198, 206, 213)
    } else {
        p.text_muted
    };

    painter.text(
        Pos2::new(left, top),
        Align2::LEFT_TOP,
        "No local changes",
        heading_font,
        p.text,
    );

    let paragraph = "There are no uncommitted changes in this repository. Here are some friendly suggestions for what to do next.";
    let para_width = (content_width - 70.0).max(200.0);
    let mut job = egui::text::LayoutJob::simple(
        paragraph.to_string(),
        body_font.clone(),
        body_color,
        para_width,
    );
    for section in &mut job.sections {
        section.format.line_height = Some(14.5);
    }
    let galley = ui.fonts(|fonts| fonts.layout_job(job));
    let para_top = top + 38.0;
    let para_height = galley.size().y;
    painter.galley(Pos2::new(left, para_top), galley, body_color);

    let illus_rect = Rect::from_min_size(
        Pos2::new(left + content_width - 54.0, top + 2.0),
        Vec2::new(54.0, 64.0),
    );
    widgets::paint_no_changes_illustration(&painter, illus_rect, p);

    let card_top = para_top + para_height + 24.0;
    let row_heights = [84.0_f32, 64.0, 66.0];
    let card_height: f32 = row_heights.iter().sum();
    let card_rect = Rect::from_min_size(
        Pos2::new(left, card_top),
        Vec2::new(content_width, card_height),
    );
    painter.rect_stroke(
        card_rect,
        CornerRadius::same(5),
        Stroke::new(1.0_f32, p.card_border),
        StrokeKind::Inside,
    );
    let mut separator_y = card_top + row_heights[0];
    for _ in 1..row_heights.len() {
        painter.line_segment(
            [
                Pos2::new(card_rect.left() + 1.0, separator_y),
                Pos2::new(card_rect.right() - 1.0, separator_y),
            ],
            Stroke::new(1.0_f32, p.card_border),
        );
        separator_y += row_heights[1];
    }

    let text_left = left + 20.0;
    let row1_center = card_top + row_heights[0] / 2.0;
    painter.text(
        Pos2::new(text_left, row1_center - 17.0),
        Align2::LEFT_CENTER,
        "Open the repository in your external editor",
        title_font.clone(),
        p.text,
    );
    let prefix = "Select your editor in ";
    let prefix_width = widgets::text_width(ui, prefix, &body_font);
    painter.text(
        Pos2::new(text_left, row1_center - 1.0),
        Align2::LEFT_CENTER,
        prefix,
        body_font.clone(),
        secondary_color,
    );
    painter.text(
        Pos2::new(text_left + prefix_width, row1_center - 1.0),
        Align2::LEFT_CENTER,
        "Options",
        body_font.clone(),
        p.link,
    );
    let options_width = widgets::text_width(ui, "Options", &body_font);
    let options_rect = Rect::from_center_size(
        Pos2::new(
            text_left + prefix_width + options_width / 2.0,
            row1_center - 1.0,
        ),
        Vec2::new(options_width + 8.0, 16.0),
    );
    let options_response = ui.interact(
        options_rect,
        egui::Id::new("no_changes_options"),
        Sense::click(),
    );
    if options_response.hovered() {
        painter.line_segment(
            [
                Pos2::new(text_left + prefix_width, row1_center + 6.5),
                Pos2::new(text_left + prefix_width + options_width, row1_center + 6.5),
            ],
            Stroke::new(1.0_f32, p.link),
        );
    }
    if options_response.clicked() {
        actions.push(Action::OpenDialog(DialogKind::Options));
    }
    paint_shortcut_line(
        ui,
        &painter,
        Pos2::new(text_left, row1_center + 17.5),
        "Repository menu or",
        &["Ctrl", "Shift", "A"],
        p,
        &small_font,
    );
    let open_editor_label = format!("Open in {editor_label}");
    let open_editor_width =
        (widgets::text_width(ui, &open_editor_label, &body_font) + 20.0).max(60.0);
    let open_editor_rect = Rect::from_min_size(
        Pos2::new(
            card_rect.right() - 17.0 - open_editor_width,
            row1_center - 11.0,
        ),
        Vec2::new(open_editor_width, 22.0),
    );
    if card_button(ui, &painter, open_editor_rect, &open_editor_label, true, p) {
        actions.push(Action::OpenInEditor);
    }

    let row2_top = card_top + row_heights[0];
    let row2_center = row2_top + row_heights[1] / 2.0;
    painter.text(
        Pos2::new(text_left, row2_center - 8.5),
        Align2::LEFT_CENTER,
        "View the files of your repository in your File Manager",
        title_font.clone(),
        p.text,
    );
    paint_shortcut_line(
        ui,
        &painter,
        Pos2::new(text_left, row2_center + 8.5),
        "Repository menu or",
        &["Ctrl", "Shift", "F"],
        p,
        &small_font,
    );
    let show_files_label = "Show in your File Manager";
    let show_files_width = (widgets::text_width(ui, show_files_label, &body_font) + 20.0).max(60.0);
    let show_files_rect = Rect::from_min_size(
        Pos2::new(
            card_rect.right() - 17.0 - show_files_width,
            row2_center - 11.0,
        ),
        Vec2::new(show_files_width, 22.0),
    );
    if card_button(ui, &painter, show_files_rect, show_files_label, true, p) {
        actions.push(Action::ShowInFileManager);
    }

    let row3_top = row2_top + row_heights[1];
    let row3_center = row3_top + row_heights[2] / 2.0;
    painter.text(
        Pos2::new(text_left, row3_center - 8.5),
        Align2::LEFT_CENTER,
        "Open the repository page on GitHub in your browser",
        title_font,
        p.text,
    );
    paint_shortcut_line(
        ui,
        &painter,
        Pos2::new(text_left, row3_center + 8.5),
        "Repository menu or",
        &["Ctrl", "Shift", "G"],
        p,
        &small_font,
    );
    let view_github_label = "View on GitHub";
    let view_github_width =
        (widgets::text_width(ui, view_github_label, &body_font) + 20.0).max(60.0);
    let view_github_rect = Rect::from_min_size(
        Pos2::new(
            card_rect.right() - 17.0 - view_github_width,
            row3_center - 11.0,
        ),
        Vec2::new(view_github_width, 22.0),
    );
    if card_button(
        ui,
        &painter,
        view_github_rect,
        view_github_label,
        has_github,
        p,
    ) {
        actions.push(Action::ViewOnGitHub);
    }
}

fn dialog_button_row(ui: &mut Ui, add: impl FnOnce(&mut Ui)) {
    let width = ui.available_width();
    ui.allocate_ui_with_layout(
        Vec2::new(width, 32.0),
        Layout::right_to_left(Align::Center),
        add,
    );
}

fn popover_frame(p: &Palette) -> egui::Frame {
    egui::Frame::new()
        .fill(p.overlay)
        .stroke(Stroke::new(1.0_f32, p.border_strong))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin::same(10))
        .shadow(egui::epaint::Shadow {
            offset: [0, 4],
            blur: 16,
            spread: 0,
            color: Color32::from_rgba_unmultiplied(0, 0, 0, if p.dark { 110 } else { 30 }),
        })
}

fn history_detail_ui(
    ui: &mut Ui,
    details: &CommitDetails,
    selected_file: Option<&str>,
    diff: &DiffView,
    p: &Palette,
    actions: &mut Vec<Action>,
) {
    let total_add: u32 = details.files.iter().map(|file| file.additions).sum();
    let total_del: u32 = details.files.iter().map(|file| file.deletions).sum();

    egui::Frame::new()
        .inner_margin(Margin::symmetric(18, 14))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                let (rect, _) = ui.allocate_exact_size(Vec2::new(28.0, 28.0), Sense::hover());
                widgets::paint_avatar(ui.painter(), rect.center(), 13.0, None, false, p, false);
                ui.vertical(|ui| {
                    ui.label(
                        RichText::new(&details.author)
                            .size(12.5)
                            .family(theme::medium_family())
                            .color(p.text),
                    );
                    ui.label(
                        RichText::new(format!(
                            "{} · {}",
                            git_ops::relative_time(details.timestamp),
                            git_ops::full_time(details.timestamp)
                        ))
                        .size(11.0)
                        .color(p.text_muted),
                    );
                });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(
                        RichText::new(&details.short)
                            .monospace()
                            .size(11.5)
                            .color(p.text_faint),
                    );
                    ui.label(
                        RichText::new(format!("+{total_add}  -{total_del}"))
                            .size(12.0)
                            .color(p.text_muted),
                    );
                });
            });
            ui.add_space(8.0);
            ui.add(egui::Label::new(
                RichText::new(&details.summary)
                    .size(19.0)
                    .family(theme::semibold_family())
                    .color(p.text),
            ));
            if !details.body.is_empty() {
                ui.add_space(4.0);
                let body = widgets::truncate_chars(&details.body.replace('\n', " "), 480);
                ui.add(egui::Label::new(
                    RichText::new(body).size(12.5).color(p.text_muted),
                ));
            }
            ui.add_space(4.0);
            ui.label(
                RichText::new(format!(
                    "{} changed {}",
                    details.files.len(),
                    if details.files.len() == 1 {
                        "file"
                    } else {
                        "files"
                    }
                ))
                .size(11.0)
                .color(p.text_faint),
            );
        });
    let (line_rect, _) =
        ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0), Sense::hover());
    ui.painter()
        .rect_filled(line_rect, CornerRadius::same(0), p.border);

    if details.files.is_empty() {
        ui.add_space(10.0);
        ui.label(
            RichText::new("This commit did not change any files.")
                .size(12.0)
                .color(p.text_muted),
        );
    } else {
        ScrollArea::vertical()
            .id_salt("commit_files_list")
            .max_height(128.0)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                for file in &details.files {
                    let width = ui.available_width();
                    let (rect, response) =
                        ui.allocate_exact_size(Vec2::new(width, 30.0), Sense::click());
                    let selected = selected_file == Some(file.path.as_str());
                    let painter = ui.painter();
                    if selected {
                        painter.rect_filled(rect, CornerRadius::same(0), p.selection);
                    } else if response.hovered() {
                        painter.rect_filled(rect, CornerRadius::same(0), p.hover);
                    }
                    widgets::paint_icon(
                        painter,
                        Pos2::new(rect.left() + 20.0, rect.center().y),
                        Icon::File,
                        p.text_muted,
                        15.0,
                    );
                    let stat_font = FontId::proportional(11.5);
                    let binary_font = FontId::proportional(11.0);
                    let additions_text =
                        (file.additions > 0).then(|| format!("+{}", file.additions));
                    let deletions_text =
                        (file.deletions > 0).then(|| format!("-{}", file.deletions));
                    let mut right_width = 0.0;
                    if file.binary {
                        right_width = widgets::text_width(ui, "Binary", &binary_font);
                    } else {
                        if let Some(text) = &additions_text {
                            right_width += widgets::text_width(ui, text, &stat_font);
                        }
                        if let Some(text) = &deletions_text {
                            if right_width > 0.0 {
                                right_width += 8.0;
                            }
                            right_width += widgets::text_width(ui, text, &stat_font);
                        }
                    }
                    let reserved = if right_width > 0.0 {
                        right_width + 10.0
                    } else {
                        0.0
                    };
                    let content_right = rect.right() - 12.0 - reserved;
                    let path_width = (content_right - (rect.left() + 36.0)).max(20.0);
                    let path_font = FontId::proportional(12.0);
                    let file_path =
                        widgets::truncate_to_width(ui, &file.path, path_width, &path_font);
                    let clip = egui::Rect::from_min_max(
                        Pos2::new(rect.left() + 36.0, rect.top()),
                        Pos2::new(content_right.max(rect.left() + 36.0), rect.bottom()),
                    );
                    painter.with_clip_rect(clip).text(
                        Pos2::new(rect.left() + 36.0, rect.center().y),
                        Align2::LEFT_CENTER,
                        file_path,
                        path_font,
                        p.text,
                    );
                    let mut right = rect.right() - 12.0;
                    if file.binary {
                        painter.text(
                            Pos2::new(right, rect.center().y),
                            Align2::RIGHT_CENTER,
                            "Binary",
                            binary_font,
                            p.text_muted,
                        );
                    } else {
                        if let Some(text) = &deletions_text {
                            painter.text(
                                Pos2::new(right, rect.center().y),
                                Align2::RIGHT_CENTER,
                                text,
                                stat_font.clone(),
                                p.danger,
                            );
                            right -= widgets::text_width(ui, text, &stat_font) + 8.0;
                        }
                        if let Some(text) = &additions_text {
                            painter.text(
                                Pos2::new(right, rect.center().y),
                                Align2::RIGHT_CENTER,
                                text,
                                stat_font,
                                p.success,
                            );
                        }
                    }
                    if response.clicked() {
                        actions.push(Action::SelectCommitFile(file.path.clone()));
                    }
                }
            });
    }

    let (line_rect, _) =
        ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0), Sense::hover());
    ui.painter()
        .rect_filled(line_rect, CornerRadius::same(0), p.border);

    if let Some(path) = selected_file {
        widgets::diff_header_ui(ui, path, None, diff, p);
        widgets::diff_body_ui(ui, diff, p);
    } else {
        widgets::empty_state(
            ui,
            Icon::File,
            "No file selected",
            "Select a changed file to view its diff.",
            p,
        );
    }
}
