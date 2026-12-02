use super::*;
use crate::tools::session::{Config, Mode, Session, Snapshot};

#[derive(Clone, Debug, PartialEq)]
enum Source {
    Rack(u64),
    Preset {
        id: String,
        name: String,
        effects: Vec<EffectSpec>,
    },
}
pub(super) struct TestUi {
    pub open: bool,
    config: Config,
    sent: Option<Config>,
    session: Option<Session>,
    source: Option<Source>,
    generation: u64,
    stopping: bool,
    simulated: bool,
    snapshot: Snapshot,
    message: String,
}
impl Default for TestUi {
    fn default() -> Self {
        Self {
            open: false,
            config: Config {
                mode: Mode::Voice,
                level_db: -12.,
                ..Default::default()
            },
            sent: None,
            session: None,
            source: None,
            generation: 0,
            stopping: false,
            simulated: false,
            snapshot: Default::default(),
            message: String::new(),
        }
    }
}
impl TestUi {
    pub fn stop(&mut self) {
        if let Some(session) = &self.session {
            session.stop();
            self.stopping = true;
        }
        self.simulated = false;
        self.snapshot.running = false;
    }
    pub fn busy(&self) -> bool {
        self.session.is_some() || self.simulated
    }
    fn active(&self) -> bool {
        (self.session.is_some() && !self.stopping) || self.simulated
    }
    pub fn testing_preset(&self) -> bool {
        self.active() && matches!(self.source, Some(Source::Preset { .. }))
    }
    pub fn stop_preset(&mut self) {
        if matches!(self.source, Some(Source::Preset { .. })) {
            self.stop();
        }
    }
}

impl PirateWaveApp {
    fn test_effects(&self, source: &Source) -> Result<Vec<EffectSpec>, String> {
        match source {
            Source::Rack(id) => self
                .project
                .nodes
                .iter()
                .find(|n| n.id == *id && piratewave_core::effect_presets::supports_rack(&n.kind))
                .map(|n| n.effects.clone())
                .ok_or_else(|| "The test rack no longer exists".into()),
            Source::Preset { effects, .. } => Ok(effects.clone()),
        }
    }
    fn begin_effect_test(&mut self, source: Source) -> Result<(), String> {
        if self.test_ui.stopping {
            return Err(
                "The previous test is releasing its devices. Try again when it stops".into(),
            );
        }
        let mut config = self.test_ui.config.clone();
        config.effects = self.test_effects(&source)?;
        config.validate()?;
        // Test and audio workbench are independent of the workspace, but share one
        // user-facing audition lease so they cannot accidentally monitor twice.
        self.tools_ui.stop();
        if self.tools_ui.busy() {
            return Err(
                "The audio tool is releasing its devices. Try Test again when it stops".into(),
            );
        }
        if let Some(session) = &self.test_ui.session {
            session.update(config.clone())?;
        } else if !self.smoke {
            self.test_ui.session = Some(Session::start(config.clone())?);
        }
        self.test_ui.simulated = self.smoke;
        self.test_ui.source = Some(source);
        self.test_ui.generation = self.controller.generation;
        self.test_ui.sent = Some(config.clone());
        self.test_ui.config = config;
        self.test_ui.open = true;
        self.test_ui.message = if self.smoke {
            "Screenshot fixture: no audio devices opened.".into()
        } else {
            String::new()
        };
        Ok(())
    }
    pub(super) fn test_preset(&mut self, preset: &piratewave_core::effect_presets::Preset) {
        let result = preset.instantiate(&self.registry).and_then(|effects| {
            self.begin_effect_test(Source::Preset {
                id: preset.id.clone(),
                name: preset.name.clone(),
                effects,
            })
        });
        if let Err(error) = result {
            self.test_ui.message = error;
            self.test_ui.open = true;
        }
    }
    pub(super) fn test_rack_button(&mut self, ui: &mut egui::Ui, index: usize) {
        if !piratewave_core::effect_presets::supports_rack(&self.project.nodes[index].kind) {
            return;
        }
        let id = self.project.nodes[index].id;
        let running = self.test_ui.active() && self.test_ui.source == Some(Source::Rack(id));
        if ui
            .button(if running { "Stop test" } else { "Test" })
            .on_hover_text(
                "Hear this rack through the default input and output devices; no routing changes",
            )
            .clicked()
        {
            if running {
                self.test_ui.stop();
            } else if let Err(error) = self.begin_effect_test(Source::Rack(id)) {
                self.test_ui.message = error;
                self.test_ui.open = true;
            }
        }
        if self.test_ui.active() && ui.small_button("Test controls…").clicked() {
            self.test_ui.open = true;
        }
    }
    pub(super) fn poll_effect_test(&mut self) {
        if let Some(session) = &self.test_ui.session {
            self.test_ui.snapshot = (**session.state.load()).clone();
            if session.finished() {
                self.test_ui.message = self.test_ui.snapshot.message.clone();
                self.test_ui.session = None;
                self.test_ui.stopping = false;
                self.test_ui.sent = None;
            }
        }
        if !self.test_ui.active() {
            return;
        }
        if self.test_ui.generation != self.controller.generation {
            self.test_ui.stop();
            self.test_ui.message = "Test stopped because the workspace changed.".into();
            return;
        }
        if let Some(source) = &self.test_ui.source {
            match self.test_effects(source) {
                Ok(effects) => self.test_ui.config.effects = effects,
                Err(error) => {
                    self.test_ui.stop();
                    self.test_ui.message = error;
                    return;
                }
            }
        }
        if self.test_ui.sent.as_ref() != Some(&self.test_ui.config) {
            let result = if let Some(session) = &self.test_ui.session {
                session.update(self.test_ui.config.clone())
            } else {
                self.test_ui.config.validate()
            };
            match result {
                Ok(()) => self.test_ui.sent = Some(self.test_ui.config.clone()),
                Err(error) => {
                    self.test_ui.message = error;
                    self.test_ui.stop();
                }
            }
        }
    }
    pub(super) fn effect_test_window(&mut self, ctx: &egui::Context) {
        self.poll_effect_test();
        if !self.test_ui.open {
            return;
        }
        let label = match &self.test_ui.source {
            Some(Source::Rack(id)) => self
                .project
                .nodes
                .iter()
                .find(|n| n.id == *id)
                .map(|n| format!("Rack: {}", n.name))
                .unwrap_or_else(|| "Removed rack".into()),
            Some(Source::Preset { name, .. }) => format!("Preset: {name}"),
            None => "Effect test".into(),
        };
        let mut open = true;
        let mut start = false;
        egui::Window::new("Effect test").id(egui::Id::new("effect-test-controls")).open(&mut open)
            .default_width(390.).default_pos(Pos2::new(920.,90.)).resizable(true)
            .max_width((ctx.screen_rect().width()-30.).max(280.))
            .max_height((ctx.screen_rect().height()-60.).max(240.)).vscroll(true).show(ctx,|ui| {
                ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Wrap);
                let state=&mut self.test_ui;let active=state.active();
                ui.strong(label);
                ui.label("Speak into your microphone to hear the effects. Use headphones to avoid speaker feedback.");
                ui.small("Test has its own level and bypass. It does not change workspace routing, rack bypass, or saved presets.");
                if self.status.running { ui.small("The main mix is also running. Stop main audio to hear only the test."); }
                ui.add_enabled_ui(state.session.is_none() && !state.simulated,|ui| {
                    picker(ui,"Test input",&mut state.config.input,&self.devices.inputs);
                    picker(ui,"Test output",&mut state.config.output,&self.devices.outputs);
                });
                ui.small("Stop the test to change devices. Default devices are resolved each time Test starts.");
                ui.add(egui::Slider::new(&mut state.config.level_db,-60.0..=0.0).text("Test level · dB"));
                ui.checkbox(&mut state.config.dry,"Dry / bypass test effects");
                if matches!(state.source,Some(Source::Preset { .. })) { ui.small("While testing presets, select another preset to hear it without applying it."); }
                ui.horizontal(|ui| {
                    if active {
                        if ui.button("Stop test").clicked() { state.stop(); }
                    } else if ui.add_enabled(!state.stopping && state.source.is_some(),egui::Button::new("Start test")).clicked() { start=true; }
                    if state.stopping { ui.spinner();ui.label("Releasing test devices…"); }
                });
                if active && !state.simulated {
                    let peak=state.snapshot.reading.peak_db;
                    ui.add(egui::ProgressBar::new(((peak+60.)/60.).clamp(0.,1.)).text(format!("Input {peak:.1} dBFS")));
                    ui.small(format!("Input {} Hz · Output {} Hz · {} output channels",state.snapshot.input_rate,state.snapshot.output_rate,state.snapshot.output_channels));
                    ui.small(&state.snapshot.message);
                }
                if !state.message.is_empty() { ui.label(&state.message); }
            });
        self.test_ui.open = open;
        if !open {
            self.test_ui.stop();
        }
        if start {
            if let Some(source) = self.test_ui.source.clone() {
                if let Err(error) = self.begin_effect_test(source) {
                    self.test_ui.message = error;
                }
            }
        }
    }
}
fn picker(
    ui: &mut egui::Ui,
    label: &str,
    selected: &mut Option<String>,
    devices: &[audio_io::DeviceInfo],
) {
    ui.horizontal_wrapped(|ui| {
        ui.label(label);
        egui::ComboBox::from_id_salt(label)
            .width(240.)
            .selected_text(match selected {
                None => "System default",
                Some(id) => devices
                    .iter()
                    .find(|d| d.id == *id)
                    .map_or("Unavailable device", |d| d.name.as_str()),
            })
            .show_ui(ui, |ui| {
                ui.selectable_value(selected, None, "System default");
                for device in devices {
                    ui.selectable_value(selected, Some(device.id.clone()), &device.name);
                }
            });
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn default_devices_and_preset_switching_leave_workspace_and_library_untouched() {
        let mut app = super::super::tests::app();
        assert_eq!(app.test_ui.config.input, None);
        assert_eq!(app.test_ui.config.output, None);
        let before = serde_json::to_value(&app.project).unwrap();
        let personal = app.preset_ui.store.personal().to_vec();
        let presets = app.preset_ui.store.builtins.clone();
        app.test_preset(&presets[0]);
        assert!(app.test_ui.testing_preset());
        app.test_preset(&presets[1]);
        app.poll_effect_test();
        assert!(matches!(&app.test_ui.source,Some(Source::Preset{id,..}) if id==&presets[1].id));
        assert_eq!(serde_json::to_value(&app.project).unwrap(), before);
        assert_eq!(app.preset_ui.store.personal(), personal);
        app.test_ui.stop_preset();
        assert!(!app.test_ui.active());
    }
    #[test]
    fn rack_edits_follow_live_and_deleted_racks_and_workspace_changes_stop_test() {
        let mut app = super::super::tests::app();
        let mut node = Node::new(9876, "Test", NodeKind::Processor, [0., 0.]);
        node.effects
            .push(EffectSpec::new(app.registry.get("gain").unwrap()));
        app.project.nodes.push(node);
        app.begin_effect_test(Source::Rack(9876)).unwrap();
        app.project.nodes.last_mut().unwrap().effects[0].enabled = false;
        app.poll_effect_test();
        assert!(!app.test_ui.config.effects[0].enabled);
        app.project.nodes.pop();
        app.poll_effect_test();
        assert!(!app.test_ui.active());
        let p = app.preset_ui.store.builtins[0].clone();
        app.test_preset(&p);
        app.controller.generation += 1;
        app.poll_effect_test();
        assert!(!app.test_ui.active());
    }
}
