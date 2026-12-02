use super::*;
use piratewave_core::effect_presets::{self as model, ApplyMode, Preset};

pub(super) struct PresetsUi {
    pub store: crate::effect_presets::Store,
    pub open: bool,
    target: Option<(u64, u64)>, // workspace generation, node ID
    search: String,
    filter: u8,
    category: String,
    selected: Option<(String, bool)>,
    checked: std::collections::BTreeSet<(bool, String)>,
    draft: Option<(Preset, bool)>, // true updates an existing personal preset
    delete: Option<String>,
    message: String,
    smoke_prepared: bool,
}

impl Default for PresetsUi {
    fn default() -> Self {
        Self::new(true)
    }
}
impl PresetsUi {
    pub fn new(smoke: bool) -> Self {
        Self {
            store: crate::effect_presets::Store::new(
                (!smoke).then(crate::effect_presets::default_path),
                &EffectRegistry::default(),
            ),
            open: false,
            target: None,
            search: String::new(),
            filter: 0,
            category: String::new(),
            selected: None,
            checked: Default::default(),
            draft: None,
            delete: None,
            message: String::new(),
            smoke_prepared: false,
        }
    }
}

enum Action {
    Test(Preset),
    StopTest,
    Apply(Preset, ApplyMode),
    Capture(Option<Preset>),
    Copy(Preset),
    Metadata(Preset),
    Save(Preset, bool),
    Delete(String),
    Import,
    Export(Vec<Preset>),
    Reload,
}

impl PirateWaveApp {
    pub(super) fn presets_smoke_tick(&mut self, ctx: &egui::Context) {
        let pages = [
            ("builtins", 1380., 960., 1.),
            ("personal", 1000., 700., 1.),
            ("edit", 1380., 960., 1.25),
            ("recovery", 1000., 700., 1.),
            ("test", 1380., 960., 1.),
        ];
        if self.smoke_stage >= pages.len() {
            let _ = std::fs::write("dist/presets-ui-smoke-result.txt", "PASS: 5 native preset library and Test screenshots. In-memory fixtures; no user library, workspace, audio devices or settings changed.\n");
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            return;
        }
        for event in ctx.input(|i| i.events.clone()) {
            if let egui::Event::Screenshot { image, .. } = event {
                if !self.smoke_waiting {
                    continue;
                }
                let bytes: Vec<u8> = image.pixels.iter().flat_map(|p| p.to_array()).collect();
                if let Err(e) = image::save_buffer(
                    format!("dist/native-presets-{}.png", pages[self.smoke_stage].0),
                    &bytes,
                    image.width() as u32,
                    image.height() as u32,
                    image::ColorType::Rgba8,
                ) {
                    let _ =
                        std::fs::write("dist/presets-ui-smoke-result.txt", format!("FAIL: {e}"));
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    return;
                }
                self.smoke_stage += 1;
                self.smoke_waiting = false;
                self.preset_ui.smoke_prepared = false;
                self.smoke_at = Instant::now();
                return;
            }
        }
        if !self.preset_ui.smoke_prepared {
            let (_, width, height, zoom) = pages[self.smoke_stage];
            ctx.set_zoom_factor(zoom);
            ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(Vec2::new(width, height)));
            if !self.project.nodes.iter().any(|n| n.id == 9900) {
                self.project.nodes.push(Node::new(
                    9900,
                    "Preset audition",
                    NodeKind::Processor,
                    [350., 100.],
                ));
            }
            self.view = View::Effects;
            self.selected = 9900;
            self.preset_ui.open = true;
            self.preset_ui.target = Some((self.controller.generation, 9900));
            let builtin = self.preset_ui.store.builtins[0].clone();
            self.preset_ui.draft = None;
            self.preset_ui.filter = 0;
            self.preset_ui.selected = Some((builtin.id.clone(), true));
            if self.smoke_stage == 1 || self.smoke_stage == 2 {
                if self.preset_ui.store.personal().is_empty() {
                    let _ = self.preset_ui.store.save_copy(builtin, &self.registry);
                }
                let personal = self.preset_ui.store.personal()[0].clone();
                self.preset_ui.selected = Some((personal.id.clone(), false));
                self.preset_ui.filter = 2;
                if self.smoke_stage == 2 {
                    self.preset_ui.draft = Some((personal, true));
                }
            }
            if self.smoke_stage == 3 {
                self.preset_ui.store.load_error = Some("Example: the personal library could not be read. Original file is untouched. Repair or move effect-presets.json, then Reload. Built-in presets remain available.".into());
            }
            if self.smoke_stage == 4 {
                self.preset_ui.store.load_error = None;
                let p = self
                    .preset_ui
                    .store
                    .builtins
                    .iter()
                    .find(|p| p.name == "Megaphone")
                    .unwrap()
                    .clone();
                self.preset_ui.selected = Some((p.id.clone(), true));
                self.test_preset(&p);
            }
            self.preset_ui.smoke_prepared = true;
            self.smoke_at = Instant::now();
        }
        if !self.smoke_waiting && self.smoke_at.elapsed() > Duration::from_millis(650) {
            ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(Default::default()));
            self.smoke_waiting = true;
        }
    }

    pub(super) fn preset_rack_button(&mut self, ui: &mut egui::Ui, index: usize) {
        if model::supports_rack(&self.project.nodes[index].kind) && ui.button("Presets…").clicked()
        {
            self.preset_ui.target =
                Some((self.controller.generation, self.project.nodes[index].id));
            self.preset_ui.draft = None;
            self.preset_ui.delete = None;
            self.preset_ui.open = true;
        }
    }

    fn preset_target(&self) -> Result<u64, String> {
        let (generation, id) = self
            .preset_ui
            .target
            .ok_or("Open Presets from an effect rack to choose a target")?;
        if generation != self.controller.generation
            || !self
                .project
                .nodes
                .iter()
                .any(|n| n.id == id && model::supports_rack(&n.kind))
        {
            return Err("The target rack changed or its workspace closed. Reopen Presets from the intended rack".into());
        }
        Ok(id)
    }

    fn apply_effect_preset(&mut self, preset: &Preset, mode: ApplyMode) -> Result<(), String> {
        let id = self.preset_target()?;
        let next = model::applied(&self.project, id, preset, mode, &self.registry)?;
        self.project = next;
        self.changed(false);
        self.restore_shortcuts();
        self.preset_ui.message = format!("Applied {}. Adjust the rack, then use Update preset from this chain to save personal changes. Undo restores the previous chain.", preset.name);
        Ok(())
    }

    fn capture_effect_preset(&mut self, existing: Option<Preset>) -> Result<(), String> {
        let id = self.preset_target()?;
        let node = self
            .project
            .nodes
            .iter()
            .find(|n| n.id == id)
            .ok_or("Target rack is missing")?;
        let update = existing.is_some();
        let (identity, name, description, category) = match existing {
            Some(p) => (p.id, p.name, p.description, p.category),
            None => (
                "draft".into(),
                "My effect preset".into(),
                String::new(),
                "Custom".into(),
            ),
        };
        let preset = Preset::capture(
            identity,
            name,
            description,
            category,
            &node.effects,
            &self.registry,
        )?;
        self.preset_ui.draft = Some((preset, update));
        Ok(())
    }

    pub(super) fn effect_presets_window(&mut self, ctx: &egui::Context) {
        if !self.preset_ui.open {
            return;
        }
        let target = self.preset_target();
        let target_info = target
            .as_ref()
            .ok()
            .and_then(|id| self.project.nodes.iter().find(|n| n.id == *id))
            .map(|n| (n.name.clone(), n.effects.len(), n.effects_disabled));
        let mut open = true;
        let mut action = None;
        let testing = self.test_ui.testing_preset();
        let state = &mut self.preset_ui;
        egui::Window::new("Effect Presets").id(egui::Id::new("effect-presets-library"))
            .open(&mut open).default_width(660.).default_height(640.).max_width((ctx.screen_rect().width() - 40.).max(280.))
            .max_height((ctx.screen_rect().height() - 70.).max(240.)).resizable(true)
            .vscroll(true).show(ctx, |ui| {
                if let Some((name, count, bypassed)) = &target_info {
                    ui.label(format!("Target: {name} · {count} / 16 effects"));
                    if *bypassed { ui.colored_label(theme::palette().peach, "This rack is bypassed. Applying a preset keeps it bypassed; enable the rack to hear it."); }
                } else if let Err(error) = &target { ui.colored_label(theme::palette().peach, error); }
                if let Some(error) = &state.store.load_error {
                    ui.colored_label(theme::palette().peach, error);
                    if ui.button("Reload personal library").clicked() { action = Some(Action::Reload); }
                }
                if !state.message.is_empty() { ui.label(&state.message); }
                let writable = state.store.load_error.is_none();
                if state.draft.is_some() {
                let mut cancel_draft = false;
                if let Some((draft, update)) = &mut state.draft {
                    ui.separator();
                    ui.strong(if *update { "Update personal preset" } else { "Save new preset" });
                    ui.label("Name"); ui.text_edit_singleline(&mut draft.name);
                    ui.label("Description"); ui.text_edit_singleline(&mut draft.description);
                    ui.label("Category"); ui.text_edit_singleline(&mut draft.category);
                    ui.small(format!("Saving {} effects. Applied workspace chains are independent copies.", draft.effects.len()));
                    ui.horizontal(|ui| {
                        if ui.add_enabled(writable, egui::Button::new(if *update { "Update preset" } else { "Save preset" })).clicked() { action = Some(Action::Save(draft.clone(), *update)); }
                        if ui.button("Cancel edit").clicked() { cancel_draft = true; }
                    });
                }
                if cancel_draft { state.draft = None; }
                    return;
                }
                ui.horizontal_wrapped(|ui| {
                    if ui.add_enabled(target.is_ok() && writable, egui::Button::new("Save chain as preset…")).clicked() { action = Some(Action::Capture(None)); }
                    if ui.add_enabled(writable && !self.smoke, egui::Button::new("Import…")).clicked() { action = Some(Action::Import); }
                    if ui.add_enabled(!state.store.personal().is_empty() && !self.smoke, egui::Button::new("Export my presets…")).clicked() { action = Some(Action::Export(state.store.personal().to_vec())); }
                });
                ui.separator();
                ui.horizontal_wrapped(|ui| {
                    ui.label("Search");
                    ui.add(egui::TextEdit::singleline(&mut state.search).desired_width(200.).hint_text("Name, description or effect"));
                    for (value, name) in [(0, "All"), (1, "Built-in"), (2, "My presets")] { ui.selectable_value(&mut state.filter, value, name); }
                    let categories: std::collections::BTreeSet<_> = state.store.builtins.iter().chain(state.store.personal()).map(|p| p.category.clone()).collect();
                    egui::ComboBox::from_id_salt("effect-preset-category").selected_text(if state.category.is_empty() { "All categories" } else { &state.category }).show_ui(ui, |ui| {
                        ui.selectable_value(&mut state.category, String::new(), "All categories");
                        for category in categories { ui.selectable_value(&mut state.category, category.clone(), category); }
                    });
                });
                let query = state.search.trim().to_lowercase();
                let mut shown = 0;
                egui::ScrollArea::vertical().id_salt("effect-presets-list").max_height(if state.store.load_error.is_some() { 120. } else { 180. }).scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysVisible).show(ui, |ui| {
                    for (builtin, presets) in [(true, &state.store.builtins[..]), (false, state.store.personal())] {
                        if (state.filter == 1 && !builtin) || (state.filter == 2 && builtin) { continue; }
                        for p in presets {
                            if !state.category.is_empty() && p.category != state.category { continue; }
                            let terms = format!("{} {} {} {}", p.name, p.description, p.category,
                                p.effects.iter().map(|e| self.registry.get(&e.kind).map_or(e.kind.as_str(), |f| f.name)).collect::<Vec<_>>().join(" ")).to_lowercase();
                            if !terms.contains(&query) { continue; }
                            shown += 1;
                            ui.push_id((builtin, &p.id), |ui| {
                                ui.horizontal(|ui| {
                                    let key = (builtin, p.id.clone());
                                    let mut checked = state.checked.contains(&key);
                                    if ui.checkbox(&mut checked, "").on_hover_text("Select for export").changed() {
                                        if checked { state.checked.insert(key); } else { state.checked.remove(&key); }
                                    }
                                    let selected = state.selected.as_ref().is_some_and(|(id, b)| *id == p.id && *b == builtin);
                                    if ui.add(egui::Button::new(format!("{}  ·  {}  ·  {}", p.name, p.category, if builtin { "Built-in" } else { "My preset" })).selected(selected).wrap_mode(egui::TextWrapMode::Truncate)).clicked() {
                                        state.selected = Some((p.id.clone(), builtin)); state.draft = None; state.delete = None;
                                        if testing { action = Some(Action::Test(p.clone())); }
                                    }
                                });
                            });
                        }
                    }
                    if shown == 0 { ui.label("No presets match. Try another search or save your current chain."); }
                });
                if !state.checked.is_empty() && ui.add_enabled(!self.smoke, egui::Button::new(format!("Export selected ({})…", state.checked.len()))).clicked() {
                    action = Some(Action::Export(state.checked.iter().filter_map(|(b,id)| state.store.find(id, *b).cloned()).collect()));
                }
                ui.separator();
                if let Some((preset, builtin)) = state.selected.as_ref().and_then(|(id,b)| state.store.find(id,*b).cloned().map(|p| (p,*b))) {
                    ui.strong(&preset.name);
                    ui.horizontal(|ui| {
                        if ui.button("Test preset").clicked() { action = Some(Action::Test(preset.clone())); }
                        if testing && ui.button("Stop test").clicked() { action = Some(Action::StopTest); }
                    });
                    ui.horizontal_wrapped(|ui| {
                        if ui.add_enabled(target.is_ok(), egui::Button::new("Replace chain")).clicked() { action = Some(Action::Apply(preset.clone(), ApplyMode::Replace)); }
                        if ui.add_enabled(target.is_ok(), egui::Button::new("Add to chain")).clicked() { action = Some(Action::Apply(preset.clone(), ApplyMode::Append)); }
                        if ui.add_enabled(writable, egui::Button::new("Save a copy")).clicked() { action = Some(Action::Copy(preset.clone())); }
                        if ui.add_enabled(!self.smoke, egui::Button::new("Export preset…")).clicked() { action = Some(Action::Export(vec![preset.clone()])); }
                    });
                    ui.label(&preset.description);
                    ui.small(preset.effects.iter().map(|e| format!("{}{}", self.registry.get(&e.kind).map_or(e.kind.as_str(),|f| f.name), if e.enabled { "" } else { " (off)" })).collect::<Vec<_>>().join(" > "));
                    ui.collapsing("Saved settings", |ui| {
                        for (i, e) in preset.effects.iter().enumerate() {
                            ui.label(format!("{}. {}{}", i + 1, e.kind, if e.enabled { "" } else { " (disabled)" }));
                            ui.small(e.parameters.iter().map(|(k,v)| format!("{k}: {v}")).collect::<Vec<_>>().join(" · "));
                        }
                    });
                    if builtin { ui.small("Built-in presets cannot be overwritten or deleted. Save a copy to make a personal version."); }
                    else {
                        ui.horizontal_wrapped(|ui| {
                            if ui.add_enabled(writable && target.is_ok(), egui::Button::new("Update preset from this chain…")).clicked() { action = Some(Action::Capture(Some(preset.clone()))); }
                            if ui.add_enabled(writable, egui::Button::new("Rename / details…")).clicked() { action = Some(Action::Metadata(preset.clone())); }
                            if ui.add_enabled(writable, egui::Button::new("Delete…")).clicked() { state.delete = Some(preset.id.clone()); state.draft = None; }
                        });
                    }
                } else { ui.label("Choose a preset to inspect its chain and settings."); }
                if let Some(id) = state.delete.clone() {
                    ui.separator();
                    ui.label("Delete this personal preset? Chains already applied to workspaces will stay unchanged.");
                    ui.horizontal(|ui| {
                        if ui.button("Delete preset").clicked() { action = Some(Action::Delete(id)); }
                        if ui.button("Cancel deletion").clicked() { state.delete = None; }
                    });
                }

            });
        self.preset_ui.open = open;
        if !open {
            self.test_ui.stop_preset();
        }
        if let Some(action) = action {
            if let Err(error) = self.preset_action(action) {
                self.preset_ui.message = error;
            }
        }
    }

    fn preset_action(&mut self, action: Action) -> Result<(), String> {
        match action {
            Action::Test(p) => self.test_preset(&p),
            Action::StopTest => self.test_ui.stop_preset(),
            Action::Apply(p, mode) => self.apply_effect_preset(&p, mode)?,
            Action::Capture(p) => self.capture_effect_preset(p)?,
            Action::Metadata(p) => self.preset_ui.draft = Some((p, true)),
            Action::Copy(p) => {
                let id = self.preset_ui.store.save_copy(p, &self.registry)?;
                self.preset_ui.selected = Some((id, false));
                self.preset_ui.filter = 2;
                self.preset_ui.search.clear();
                self.preset_ui.category.clear();
                self.preset_ui.message = "Saved a personal copy. Apply it, adjust the rack, then update it from the chain.".into();
            }
            Action::Save(p, update) => {
                let id = if update {
                    let id = p.id.clone();
                    self.preset_ui.store.update(p, &self.registry)?;
                    id
                } else {
                    self.preset_ui.store.save_copy(p, &self.registry)?
                };
                self.preset_ui.selected = Some((id, false));
                self.preset_ui.draft = None;
                self.preset_ui.filter = 2;
                self.preset_ui.search.clear();
                self.preset_ui.category.clear();
                self.preset_ui.message =
                    "Preset saved. Existing workspace chains have not changed.".into();
            }
            Action::Delete(id) => {
                self.preset_ui.store.delete(&id, &self.registry)?;
                self.preset_ui.checked.remove(&(false, id));
                self.preset_ui.selected = None;
                self.preset_ui.delete = None;
                self.preset_ui.message =
                    "Personal preset deleted. Workspace chains are unchanged.".into();
            }
            Action::Reload => {
                self.preset_ui.store.reload(&self.registry);
            }
            Action::Import => {
                if !self.smoke {
                    if let Some(path) = rfd::FileDialog::new()
                        .add_filter("PirateWave effect presets", &["json"])
                        .pick_file()
                    {
                        let file = crate::effect_presets::read_file(&path, &self.registry)?;
                        let ids = self.preset_ui.store.import(file, &self.registry)?;
                        self.preset_ui.message = format!(
                            "Imported {} personal presets. Existing presets were not overwritten.",
                            ids.len()
                        );
                        if let Some(id) = ids.first() {
                            self.preset_ui.selected = Some((id.clone(), false));
                        }
                        self.preset_ui.filter = 2;
                        self.preset_ui.search.clear();
                        self.preset_ui.category.clear();
                    }
                }
            }
            Action::Export(presets) => {
                if !self.smoke {
                    if let Some(path) = rfd::FileDialog::new()
                        .add_filter("PirateWave effect presets", &["json"])
                        .set_file_name("effects.piratewave-presets.json")
                        .save_file()
                    {
                        self.preset_ui
                            .store
                            .export(presets, &path, &self.registry)?;
                        self.preset_ui.message = format!("Exported presets to {}", path.display());
                    }
                }
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::tests::{app, at, click, labels, render};

    fn setup() -> PirateWaveApp {
        let mut app = app();
        app.view = View::Effects;
        app.selected = 6;
        app.preset_ui.target = Some((app.controller.generation, 6));
        app.preset_ui.open = true;
        app
    }
    fn sample(app: &PirateWaveApp) -> Preset {
        Preset::capture(
            "test".into(),
            "Test preset".into(),
            "A quiet gain chain".into(),
            "Utility".into(),
            &[EffectSpec::new(app.registry.get("gain").unwrap())],
            &app.registry,
        )
        .unwrap()
    }
    #[test]
    fn preset_buttons_apply_replace_append_and_undo_as_single_actions() {
        let mut app = setup();
        let ctx = egui::Context::default();
        let preset = sample(&app);
        let id = app
            .preset_ui
            .store
            .save_copy(preset, &app.registry)
            .unwrap();
        app.preset_ui.selected = Some((id, false));
        app.project.nodes.last_mut().unwrap().effects_disabled = true;
        let before = serde_json::to_value(&app.project).unwrap();
        let _ = render(&ctx, &mut app, vec![]);
        let out = render(&ctx, &mut app, vec![]);
        assert!(labels(&out)
            .iter()
            .any(|(s, _)| s.contains("keeps it bypassed")));
        click(
            &ctx,
            &mut app,
            at(&out, "Replace chain"),
            egui::PointerButton::Primary,
        );
        assert_eq!(app.project.nodes.last().unwrap().effects.len(), 1);
        assert!(app.project.nodes.last().unwrap().effects_disabled);
        assert!(app.editing.can_undo());
        app.undo_edit(false);
        assert_eq!(serde_json::to_value(&app.project).unwrap(), before);
        app.undo_edit(true);
        assert_eq!(app.project.nodes.last().unwrap().effects.len(), 1);
        let out = render(&ctx, &mut app, vec![]);
        click(
            &ctx,
            &mut app,
            at(&out, "Add to chain"),
            egui::PointerButton::Primary,
        );
        assert_eq!(app.project.nodes.last().unwrap().effects.len(), 2);
        app.undo_edit(false);
        assert_eq!(app.project.nodes.last().unwrap().effects.len(), 1);
    }
    #[test]
    fn browsing_and_library_edits_do_not_change_workspace_or_send_audio_commands() {
        let mut app = setup();
        let ctx = egui::Context::default();
        let (engine, rx) = Engine::test_channel();
        app.engine = engine;
        let before = serde_json::to_value(&app.project).unwrap();
        let preset = sample(&app);
        app.preset_action(Action::Copy(preset)).unwrap();
        let id = app.preset_ui.selected.as_ref().unwrap().0.clone();
        let mut p = app.preset_ui.store.find(&id, false).unwrap().clone();
        p.name = "Renamed".into();
        app.preset_action(Action::Save(p, true)).unwrap();
        app.preset_ui.search = "no-such-preset".into();
        let _ = render(&ctx, &mut app, vec![]);
        let out = render(&ctx, &mut app, vec![]);
        assert!(labels(&out)
            .iter()
            .any(|(s, _)| s.starts_with("No presets match")));
        app.preset_action(Action::Delete(id)).unwrap();
        assert_eq!(serde_json::to_value(&app.project).unwrap(), before);
        assert!(!app.dirty && !app.editing.can_undo());
        assert!(rx.try_recv().is_err());
    }
    #[test]
    fn capture_drops_bindings_and_update_is_explicit_and_stale_targets_are_rejected() {
        let mut app = setup();
        let mut effect = EffectSpec::new(app.registry.get("gain").unwrap());
        effect.keybinds.insert(
            piratewave_core::shortcuts::EffectAction::Toggle,
            "F8".into(),
        );
        app.project.nodes.last_mut().unwrap().effects.push(effect);
        app.capture_effect_preset(None).unwrap();
        let (p, update) = app.preset_ui.draft.clone().unwrap();
        assert!(!update);
        app.preset_action(Action::Save(p, false)).unwrap();
        let id = app.preset_ui.selected.as_ref().unwrap().0.clone();
        app.project.nodes.last_mut().unwrap().effects[0]
            .parameters
            .insert("gain".into(), -8.);
        let original = app.preset_ui.store.find(&id, false).unwrap().clone();
        assert_eq!(original.effects[0].parameters["gain"], 0.);
        app.capture_effect_preset(Some(original)).unwrap();
        let (p, update) = app.preset_ui.draft.clone().unwrap();
        assert!(update);
        app.preset_action(Action::Save(p, true)).unwrap();
        let p = app.preset_ui.store.find(&id, false).unwrap().clone();
        assert_eq!(p.effects[0].parameters["gain"], -8.);
        app.controller.generation += 1;
        let before = serde_json::to_value(&app.project).unwrap();
        assert!(app.apply_effect_preset(&p, ApplyMode::Replace).is_err());
        assert!(app.capture_effect_preset(None).is_err());
        assert_eq!(serde_json::to_value(&app.project).unwrap(), before);
    }

    #[test]
    fn save_edit_and_confirm_delete_controls_preserve_the_applied_chain() {
        let mut app = setup();
        let ctx = egui::Context::default();
        app.project.nodes.last_mut().unwrap().effects =
            sample(&app).instantiate(&app.registry).unwrap();
        let before = serde_json::to_value(&app.project).unwrap();
        let _ = render(&ctx, &mut app, vec![]);
        let out = render(&ctx, &mut app, vec![]);
        click(
            &ctx,
            &mut app,
            at(&out, "Save chain as preset…"),
            egui::PointerButton::Primary,
        );
        assert!(app.preset_ui.draft.is_some());
        let out = render(&ctx, &mut app, vec![]);
        click(
            &ctx,
            &mut app,
            at(&out, "Save preset"),
            egui::PointerButton::Primary,
        );
        assert_eq!(app.preset_ui.store.personal().len(), 1);
        let out = render(&ctx, &mut app, vec![]);
        click(
            &ctx,
            &mut app,
            at(&out, "Rename / details…"),
            egui::PointerButton::Primary,
        );
        app.preset_ui.draft.as_mut().unwrap().0.name = "Renamed via dialog".into();
        let out = render(&ctx, &mut app, vec![]);
        click(
            &ctx,
            &mut app,
            at(&out, "Update preset"),
            egui::PointerButton::Primary,
        );
        assert_eq!(app.preset_ui.store.personal()[0].name, "Renamed via dialog");
        let out = render(&ctx, &mut app, vec![]);
        click(
            &ctx,
            &mut app,
            at(&out, "Delete…"),
            egui::PointerButton::Primary,
        );
        assert_eq!(app.preset_ui.store.personal().len(), 1);
        let out = render(&ctx, &mut app, vec![]);
        click(
            &ctx,
            &mut app,
            at(&out, "Cancel deletion"),
            egui::PointerButton::Primary,
        );
        assert_eq!(app.preset_ui.store.personal().len(), 1);
        let out = render(&ctx, &mut app, vec![]);
        click(
            &ctx,
            &mut app,
            at(&out, "Delete…"),
            egui::PointerButton::Primary,
        );
        let out = render(&ctx, &mut app, vec![]);
        click(
            &ctx,
            &mut app,
            at(&out, "Delete preset"),
            egui::PointerButton::Primary,
        );
        assert!(app.preset_ui.store.personal().is_empty());
        assert_eq!(serde_json::to_value(&app.project).unwrap(), before);
    }
    #[test]
    fn builtins_show_copy_but_not_update_delete_and_layout_fits() {
        let mut app = setup();
        let builtin = app
            .preset_ui
            .store
            .builtins
            .first()
            .expect("Bundled presets")
            .clone();
        app.preset_ui.selected = Some((builtin.id, true));
        for (width, height, zoom) in [(1000., 700., 1.), (1380., 960., 1.25), (1920., 1080., 1.5)] {
            let ctx = egui::Context::default();
            ctx.set_zoom_factor(zoom);
            for _ in 0..3 {
                let out = ctx.run(
                    egui::RawInput {
                        screen_rect: Some(Rect::from_min_size(
                            Pos2::ZERO,
                            Vec2::new(width / zoom, height / zoom),
                        )),
                        ..Default::default()
                    },
                    |ctx| app.effect_presets_window(ctx),
                );
                let texts = labels(&out);
                assert!(!texts
                    .iter()
                    .any(|(s, _)| s == "Delete…" || s == "Update preset from this chain…"));
                if texts.iter().any(|(s, _)| s == "Save a copy") {
                    for (s, pos) in texts {
                        assert!(pos.x <= width / zoom + 1., "Overflow: {s}");
                    }
                }
            }
        }
    }
}
