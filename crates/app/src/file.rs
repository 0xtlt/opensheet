//! New / Open / Save, and the "unsaved changes" guard.

use crate::app::ExcelApp;
use crate::i18n::t;
use crate::shell::Alert;
use prism_bridge::{App, Context, PathPromptOptions, PromptLevel, Window, WindowHandle};
use std::path::PathBuf;

fn file_title(path: &std::path::Path) -> String {
    path.file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| t("Book", "Classeur").to_string())
}

impl ExcelApp {
    /// Run `then` right away when there is nothing to lose, otherwise ask
    /// first whether the unsaved changes may be discarded.
    pub fn confirm_discard(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
        then: impl FnOnce(&mut Self, &mut Window, &mut Context<Self>) + 'static,
    ) {
        if !self.wb.modified {
            then(self, window, cx);
            return;
        }
        let answer = window.prompt(
            PromptLevel::Warning,
            &t(
                "Do you want to discard the changes made to “{}”?",
                "Voulez-vous abandonner les modifications apportées à « {} » ?",
            )
            .replace("{}", &self.title),
            Some(t(
                "Your changes will be lost if you don't save them first.",
                "Vos modifications seront perdues si vous ne les enregistrez pas d'abord.",
            )),
            &[t("Cancel", "Annuler"), t("Discard", "Ne pas enregistrer")],
            cx,
        );
        cx.spawn_in(window, async move |this, cx| {
            if answer.await == Ok(1) {
                this.update_in(cx, |this, window, cx| then(this, window, cx))
                    .ok();
            }
        })
        .detach();
    }

    pub fn new_workbook(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.confirm_discard(window, cx, |this, _, cx| {
            let mut wb = opensheet_engine::Workbook::new(this.wb.locale);
            // The sheets and the font Preferences ▸ General asks for.
            crate::features::preferences::prepare_new_workbook(&mut wb);
            this.set_workbook(wb, None, format!("{}1", t("Book", "Classeur")), cx);
        });
    }

    pub fn open(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.confirm_discard(window, cx, |_, _, cx| {
            let paths = cx.prompt_for_paths(PathPromptOptions {
                files: true,
                directories: false,
                multiple: false,
                prompt: None,
            });
            cx.spawn(async move |this, cx| {
                if let Ok(Ok(Some(paths))) = paths.await {
                    if let Some(path) = paths.into_iter().next() {
                        this.update(cx, |this, cx| this.load_path(path, cx)).ok();
                    }
                }
            })
            .detach();
        });
    }

    pub fn load_path(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        match opensheet_io::load(&path, self.wb.locale) {
            Ok(wb) => {
                let title = file_title(&path);
                self.set_workbook(wb, Some(path), title, cx);
            }
            Err(err) => {
                self.alert(
                    Alert::new(
                        t("Can't open this file", "Impossible d'ouvrir ce fichier"),
                        format!("{}\n\n{}", path.display(), err),
                    )
                    .warning(),
                    cx,
                );
            }
        }
    }

    pub fn save(&mut self, save_as: bool, window: &mut Window, cx: &mut Context<Self>) {
        if self.is_editing() && !self.commit_edit(None, window, cx) {
            return;
        }
        if let (Some(path), false) = (self.path.clone(), save_as) {
            self.write_to(path, cx);
            return;
        }
        let dir = self
            .path
            .as_ref()
            .and_then(|p| p.parent().map(PathBuf::from))
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join("Documents")))
            .unwrap_or_else(|| PathBuf::from("."));
        // A workbook that carries macros is proposed as a macro-enabled one.
        let extension = crate::features::automate::default_extension(self);
        let name = format!("{}.{extension}", self.title);
        let target = cx.prompt_for_new_path(&dir, Some(&name));
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(Some(mut path))) = target.await {
                if path.extension().is_none() {
                    path.set_extension(extension);
                }
                this.update(cx, |this, cx| this.write_to(path, cx)).ok();
            }
        })
        .detach();
    }

    /// Write the workbook to a file, after Excel's question when the file
    /// is of a kind that would leave its macros out.
    fn write_to(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        if !crate::features::automate::asks_before_saving(self, &path, cx) {
            self.write_unasked(path, cx);
        }
    }

    /// Write the workbook to a file without further question.
    pub(crate) fn write_unasked(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        // Preferences ▸ Calculation: "Recalculate workbook before saving".
        crate::features::preferences::before_save(&mut self.wb);
        // The pictures with an artistic effect, as a file keeps them.
        crate::features::drawings::before_save(&mut self.wb);
        match opensheet_io::save(&self.wb, self.sheet, &path) {
            Ok(()) => {
                // Only the workbook formats keep everything; a CSV export
                // leaves the document "edited".
                let lossless = path.extension().is_some_and(|e| {
                    ["xlsx", "xlsm", "xltx", "xltm"]
                        .iter()
                        .any(|kind| e.eq_ignore_ascii_case(kind))
                });
                if lossless {
                    self.wb.modified = false;
                    self.title = file_title(&path);
                    self.path = Some(path);
                }
                self.set_status(t("Saved", "Enregistré"), cx);
            }
            Err(err) => {
                self.alert(
                    Alert::new(
                        t(
                            "Can't save this file",
                            "Impossible d'enregistrer ce fichier",
                        ),
                        format!("{}\n\n{}", path.display(), err),
                    )
                    .warning(),
                    cx,
                );
            }
        }
    }

    /// Quit, after confirmation for each window with unsaved changes (this
    /// one first, then the others brought to the front one by one).
    pub fn request_quit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let this = window.window_handle().window_id();
        let others: Vec<WindowHandle<ExcelApp>> = cx
            .windows()
            .into_iter()
            .filter(|w| w.window_id() != this)
            .filter_map(|w| w.downcast())
            .collect();
        self.confirm_discard(window, cx, move |_, _, cx| quit_after_asking(others, cx));
    }
}

/// Ask about the next of these windows with unsaved changes; quit once
/// none is left. Cancel in any of them stops it all.
fn quit_after_asking(mut windows: Vec<WindowHandle<ExcelApp>>, cx: &mut App) {
    while let Some(handle) = windows.pop() {
        if handle.read(cx).is_ok_and(|app| app.wb.modified) {
            handle
                .update(cx, move |app, window, cx| {
                    window.activate_window();
                    app.confirm_discard(window, cx, move |_, _, cx| quit_after_asking(windows, cx));
                })
                .ok();
            return;
        }
    }
    cx.quit();
}
