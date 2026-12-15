use std::path::PathBuf;
use std::time::Duration;

use eframe::egui::{
    self, Align, Align2, Color32, CornerRadius, FontId, Layout, Margin, Pos2, RichText, ScrollArea,
    Sense, Stroke, Ui, Vec2,
};

use crate::app::{sync_action, Action, App, DialogKind, SyncAction, Tab};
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
            }
        }
        if refresh && self.repo.is_some() && self.active_dialog.is_none() {
            self.pending.push(Action::Refresh);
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
        self.process_pending(ctx);
    }
}

impl App {
    fn render_main(&mut self, ctx: &egui::Context) {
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
        let busy = self.busy.clone();
        let user = self.config.user.clone();

        egui::TopBottomPanel::top("toolbar")
            .exact_height(56.0)
            .frame(
                egui::Frame::new()
                    .fill(p.top_bar)
                    .inner_margin(Margin::symmetric(12, 8)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    let repo_response = widgets::top_selector(
                        ui,
                        286.0,
                        40.0,
                        "Current repository",
                        &repo_name,
                        Icon::Repo,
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
                    }
                    let branch_response = widgets::top_selector(
                        ui,
                        224.0,
                        40.0,
                        "Current branch",
                        &branch_label,
                        Icon::Branch,
                        &p,
                    );
                    if branch_response.clicked() {
                        self.show_branch_menu = !self.show_branch_menu;
                        self.show_repo_menu = false;
                        self.show_account_menu = false;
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
                    } else {
                        match sync_action(has_remote, has_upstream, detached, ahead, behind) {
                            SyncAction::PublishRepository => {
                                if widgets::top_action_button(
                                    ui,
                                    166.0,
                                    34.0,
                                    "Publish repository",
                                    true,
                                    true,
                                    &p,
                                )
                                .clicked()
                                {
                                    self.pending.push(Action::OpenDialog(DialogKind::Publish));
                                }
                            }
                            SyncAction::PublishBranch => {
                                if widgets::top_action_button(
                                    ui,
                                    140.0,
                                    34.0,
                                    "Publish branch",
                                    true,
                                    true,
                                    &p,
                                )
                                .clicked()
                                {
                                    self.pending.push(Action::Push);
                                }
                            }
                            SyncAction::Push => {
                                let label = if ahead > 1 {
                                    format!("Push origin ({ahead})")
                                } else {
                                    "Push origin".to_string()
                                };
                                if widgets::top_action_button(
                                    ui, 130.0, 34.0, &label, true, true, &p,
                                )
                                .clicked()
                                {
                                    self.pending.push(Action::Push);
                                }
                            }
                            SyncAction::Pull => {
                                let label = if behind > 1 {
                                    format!("Pull origin ({behind})")
                                } else {
                                    "Pull origin".to_string()
                                };
                                if widgets::top_action_button(
                                    ui, 130.0, 34.0, &label, true, true, &p,
                                )
                                .clicked()
                                {
                                    self.pending.push(Action::Pull);
                                }
                            }
                            SyncAction::Fetch => {
                                if widgets::top_action_button(
                                    ui,
                                    118.0,
                                    34.0,
                                    "Fetch origin",
                                    false,
                                    true,
                                    &p,
                                )
                                .clicked()
                                {
                                    self.pending.push(Action::Fetch);
                                }
                            }
                        }
                    }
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
                    });
                });
            });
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

        egui::SidePanel::left("left_panel")
            .resizable(true)
            .default_width(336.0)
            .width_range(288.0..=480.0)
            .frame(
                egui::Frame::new()
                    .fill(p.panel)
                    .inner_margin(Margin::same(0)),
            )
            .show(ctx, |ui| {
                let panel_width = ui.available_width();
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 0.0;
                    let tab_width = panel_width / 2.0;
                    if widgets::tab_button(ui, "Changes", tab_width, 38.0, tab == Tab::Changes, &p)
                        .clicked()
                    {
                        self.pending.push(Action::SelectTab(Tab::Changes));
                    }
                    if widgets::tab_button(ui, "History", tab_width, 38.0, tab == Tab::History, &p)
                        .clicked()
                    {
                        self.pending.push(Action::SelectTab(Tab::History));
                    }
                });

                if tab == Tab::Changes {
                    let staged_count = changes.iter().filter(|change| change.staged).count();
                    let all_staged = !changes.is_empty() && staged_count == changes.len();
                    let any_staged = staged_count > 0;

                    let (header_rect, _) =
                        ui.allocate_exact_size(Vec2::new(panel_width, 36.0), Sense::hover());
                    let count_label = if changes.is_empty() {
                        "No local changes".to_string()
                    } else if changes.len() == 1 {
                        "1 changed file".to_string()
                    } else {
                        format!("{} changed files", changes.len())
                    };
                    ui.painter().text(
                        Pos2::new(header_rect.left() + 14.0, header_rect.center().y),
                        Align2::LEFT_CENTER,
                        count_label,
                        FontId::proportional(12.5),
                        p.text_muted,
                    );

                    let cb_size = 16.0;
                    let cb_rect = egui::Rect::from_min_size(
                        Pos2::new(
                            header_rect.right() - 14.0 - cb_size,
                            header_rect.center().y - cb_size / 2.0,
                        ),
                        Vec2::splat(cb_size),
                    );
                    if !changes.is_empty() {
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

                    let filter_rect = egui::Rect::from_center_size(
                        Pos2::new(cb_rect.left() - 22.0, header_rect.center().y),
                        Vec2::splat(24.0),
                    );
                    let filter_response = ui.interact(
                        filter_rect,
                        egui::Id::new("toggle_file_filter"),
                        Sense::click(),
                    );
                    if filter_response.hovered() {
                        ui.painter()
                            .rect_filled(filter_rect, CornerRadius::same(4), p.hover);
                    }
                    widgets::paint_icon(
                        ui.painter(),
                        filter_rect.center(),
                        Icon::Search,
                        if self.file_filter_open {
                            p.accent
                        } else {
                            p.text_muted
                        },
                        15.0,
                    );
                    if filter_response.clicked() {
                        self.file_filter_open = !self.file_filter_open;
                        if !self.file_filter_open {
                            self.file_filter.clear();
                        }
                    }
                    ui.painter().line_segment(
                        [
                            Pos2::new(header_rect.left(), header_rect.bottom()),
                            Pos2::new(header_rect.right(), header_rect.bottom()),
                        ],
                        Stroke::new(1.0_f32, p.border),
                    );

                    if self.file_filter_open {
                        egui::Frame::new()
                            .inner_margin(Margin::symmetric(10, 4))
                            .show(ui, |ui| {
                                widgets::input_frame(&p).show(ui, |ui| {
                                    ui.add(
                                        egui::TextEdit::singleline(&mut self.file_filter)
                                            .frame(false)
                                            .hint_text("Filter changed files")
                                            .desired_width(f32::INFINITY),
                                    );
                                });
                            });
                    }

                    let remaining_height = ui.available_height();
                    let commit_height = (remaining_height * 0.42).clamp(190.0, 238.0);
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
                    let has_any_changes = !changes.is_empty();

                    ui.allocate_ui_with_layout(
                        Vec2::new(panel_width, list_height),
                        Layout::top_down(Align::LEFT),
                        |ui| {
                            ui.set_min_size(Vec2::new(panel_width, list_height));
                            if filtered_changes.is_empty() {
                                if has_any_changes {
                                    widgets::empty_state(
                                        ui,
                                        Icon::Search,
                                        "No matching files",
                                        "Try a different filter.",
                                        &p,
                                    );
                                } else {
                                    widgets::empty_state(
                                        ui,
                                        Icon::File,
                                        "No local changes",
                                        "Changes to your files will appear here.",
                                        &p,
                                    );
                                }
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
                                            let name_font = FontId::proportional(13.0);
                                            let meta_font = FontId::proportional(10.5);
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
                        .rect_filled(sep_rect, CornerRadius::same(0), p.border);

                    ui.allocate_ui_with_layout(
                        Vec2::new(panel_width, commit_height),
                        Layout::top_down(Align::LEFT),
                        |ui| {
                            egui::Frame::new()
                                .fill(p.panel)
                                .inner_margin(Margin::symmetric(12, 12))
                                .show(ui, |ui| {
                                    let inner_width = ui.available_width();
                                    ui.horizontal(|ui| {
                                        let (avatar_rect, _) = ui.allocate_exact_size(
                                            Vec2::new(30.0, 30.0),
                                            Sense::hover(),
                                        );
                                        widgets::paint_avatar(
                                            ui.painter(),
                                            avatar_rect.center(),
                                            13.0,
                                            user.as_ref(),
                                            false,
                                            &p,
                                            false,
                                        );
                                        ui.vertical(|ui| {
                                            ui.set_width((inner_width - 42.0).max(180.0));
                                            widgets::input_frame(&p).show(ui, |ui| {
                                                ui.add(
                                                    egui::TextEdit::singleline(
                                                        &mut self.commit_summary,
                                                    )
                                                    .frame(false)
                                                    .hint_text("Summary (required)")
                                                    .desired_width(f32::INFINITY),
                                                );
                                            });
                                            ui.add_space(6.0);
                                            widgets::input_frame(&p).show(ui, |ui| {
                                                ui.add(
                                                    egui::TextEdit::multiline(
                                                        &mut self.commit_description,
                                                    )
                                                    .frame(false)
                                                    .hint_text("Description")
                                                    .desired_width(f32::INFINITY)
                                                    .desired_rows(2),
                                                );
                                            });
                                        });
                                    });
                                    ui.add_space(8.0);
                                    let staged =
                                        changes.iter().filter(|change| change.staged).count();
                                    let can_commit = staged > 0
                                        && !self.commit_summary.trim().is_empty()
                                        && !busy;
                                    let branch_label = if detached {
                                        "HEAD".to_string()
                                    } else {
                                        branch.clone()
                                    };
                                    let label = format!("Commit to {branch_label}");
                                    if widgets::action_button(
                                        ui,
                                        &label,
                                        inner_width,
                                        32.0,
                                        true,
                                        can_commit,
                                        &p,
                                    )
                                    .clicked()
                                        && can_commit
                                    {
                                        self.pending.push(Action::Commit);
                                    }
                                    if staged == 0 && !changes.is_empty() {
                                        ui.add_space(4.0);
                                        ui.label(
                                            RichText::new(
                                                "Check files to include them in the commit.",
                                            )
                                            .size(11.0)
                                            .color(p.text_muted),
                                        );
                                    }
                                });
                        },
                    );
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
        let mut actions: Vec<Action> = Vec::new();

        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(p.bg).inner_margin(Margin::same(0)))
            .show(ctx, |ui| {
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
                        widgets::empty_state(
                            ui,
                            Icon::File,
                            "No local changes",
                            "Make changes in your repository and they will show up here.",
                            &p,
                        );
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
            || !(self.show_repo_menu || self.show_branch_menu || self.show_account_menu)
        {
            return;
        }
        let mut close_all = false;
        egui::Area::new(egui::Id::new("popover_backdrop"))
            .order(egui::Order::Middle)
            .fixed_pos(Pos2::ZERO)
            .show(ctx, |ui| {
                let screen = ctx.screen_rect();
                let (_, response) = ui.allocate_exact_size(screen.size(), Sense::click());
                if response.clicked() {
                    close_all = true;
                }
            });
        if close_all {
            self.show_repo_menu = false;
            self.show_branch_menu = false;
            self.show_account_menu = false;
            return;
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
            .fixed_pos(Pos2::new(12.0, 56.0))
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
            .fixed_pos(Pos2::new(304.0, 56.0))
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
            .fixed_pos(Pos2::new(x, 56.0))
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
