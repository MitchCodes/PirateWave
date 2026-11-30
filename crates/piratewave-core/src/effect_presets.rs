//! Portable snapshots of built-in effect chains; no devices, bindings or DSP state.
use crate::{
    effects::{EffectRegistry, EffectSpec},
    project::{NodeKind, Project},
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};

pub const FORMAT: &str = "piratewave-effect-presets";
pub const VERSION: u32 = 1;
pub const MAX_PRESETS: usize = 1024;
pub const MAX_FILE_BYTES: usize = 8 * 1024 * 1024;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PresetEffect {
    pub kind: String,
    pub enabled: bool,
    pub parameters: BTreeMap<String, f32>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Preset {
    pub id: String,
    pub name: String,
    pub description: String,
    pub category: String,
    pub effects: Vec<PresetEffect>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PresetFile {
    pub format: String,
    pub version: u32,
    pub presets: Vec<Preset>,
}
impl Default for PresetFile {
    fn default() -> Self {
        Self {
            format: FORMAT.into(),
            version: VERSION,
            presets: vec![],
        }
    }
}

fn text(value: &str, limit: usize, required: bool) -> bool {
    (!required || !value.trim().is_empty())
        && value.len() <= limit
        && !value.chars().any(|c| c.is_control())
}

impl PresetEffect {
    fn instantiate(&self, registry: &EffectRegistry) -> Result<EffectSpec, String> {
        if self.kind.contains('/') {
            return Err("Effect presets support built-in effects only, not extensions".into());
        }
        let factory = registry
            .get(&self.kind)
            .ok_or_else(|| format!("Unsupported built-in effect: {}", self.kind))?;
        let mut spec = EffectSpec::new(factory);
        if spec.extension.is_some() || spec.extension_descriptor.is_some() {
            return Err("Extension effects cannot be stored in effect presets".into());
        }
        spec.enabled = self.enabled;
        spec.parameters.extend(self.parameters.clone());
        registry.validate(&spec)?;
        for (id, value) in &spec.parameters {
            let choices = crate::voice_effects::choices(&self.kind, id)
                .or_else(|| crate::rack_processors::choices(&self.kind, id))
                .or_else(|| {
                    if self.kind == crate::voice_correction::EFFECT_ID {
                        crate::voice_correction::choices(id)
                    } else {
                        None
                    }
                });
            if choices.is_some() && value.fract() != 0.0 {
                return Err(format!(
                    "{} / {id} must be a whole-number choice",
                    self.kind
                ));
            }
        }
        Ok(spec)
    }
}

impl Preset {
    pub fn validate(&self, registry: &EffectRegistry) -> Result<(), String> {
        if !text(&self.id, 128, true)
            || !text(&self.name, 120, true)
            || !text(&self.description, 1024, false)
            || !text(&self.category, 64, true)
        {
            return Err("Preset needs an ID, name (up to 120 bytes), category (64 bytes), and description (1024 bytes), without control characters".into());
        }
        if self.effects.is_empty() || self.effects.len() > 16 {
            return Err("A preset must contain between 1 and 16 effects".into());
        }
        for effect in &self.effects {
            effect.instantiate(registry)?;
        }
        Ok(())
    }

    pub fn capture(
        id: String,
        name: String,
        description: String,
        category: String,
        effects: &[EffectSpec],
        registry: &EffectRegistry,
    ) -> Result<Self, String> {
        if effects
            .iter()
            .any(|e| e.extension.is_some() || e.extension_descriptor.is_some())
        {
            return Err(
                "This chain contains extensions. Save a chain of built-in effects only".into(),
            );
        }
        let mut preset = Self {
            id,
            name: name.trim().into(),
            description: description.trim().into(),
            category: category.trim().into(),
            effects: effects
                .iter()
                .map(|e| PresetEffect {
                    kind: e.kind.clone(),
                    enabled: e.enabled,
                    parameters: e.parameters.clone(),
                })
                .collect(),
        };
        preset.normalize(registry)?;
        Ok(preset)
    }

    pub fn normalize(&mut self, registry: &EffectRegistry) -> Result<(), String> {
        self.validate(registry)?;
        for effect in &mut self.effects {
            effect.parameters = effect.instantiate(registry)?.parameters;
        }
        Ok(())
    }

    pub fn instantiate(&self, registry: &EffectRegistry) -> Result<Vec<EffectSpec>, String> {
        self.validate(registry)?;
        self.effects
            .iter()
            .map(|e| e.instantiate(registry))
            .collect()
    }
}

impl PresetFile {
    pub fn validate(&self, registry: &EffectRegistry) -> Result<(), String> {
        if self.format != FORMAT || self.version != VERSION {
            return Err(format!(
                "Unsupported effect preset format/version: {} / {}",
                self.format, self.version
            ));
        }
        if self.presets.len() > MAX_PRESETS {
            return Err("A library supports up to 1024 presets".into());
        }
        let mut ids = HashSet::new();
        let mut names = HashSet::new();
        for p in &self.presets {
            p.validate(registry)
                .map_err(|e| format!("Preset '{}': {e}", p.name))?;
            if !ids.insert(&p.id) || !names.insert(p.name.trim().to_lowercase()) {
                return Err("Preset file contains duplicate IDs or names".into());
            }
        }
        Ok(())
    }

    pub fn decode(bytes: &[u8], registry: &EffectRegistry) -> Result<Self, String> {
        if bytes.len() > MAX_FILE_BYTES {
            return Err("Preset files must be at most 8 MiB".into());
        }
        let mut file: Self =
            serde_json::from_slice(bytes).map_err(|e| format!("Invalid preset file: {e}"))?;
        file.validate(registry)?;
        for p in &mut file.presets {
            p.normalize(registry)?;
        }
        Ok(file)
    }
}

pub fn builtins(registry: &EffectRegistry) -> Vec<Preset> {
    let mut presets: Vec<Preset> =
        serde_json::from_str(include_str!("effect_presets_builtin.json"))
            .expect("Bundled preset JSON");
    for p in &mut presets {
        p.normalize(registry).expect("Valid bundled preset");
    }
    presets
}

pub fn supports_rack(kind: &NodeKind) -> bool {
    !matches!(
        kind,
        NodeKind::Output { .. } | NodeKind::VoiceChanger | NodeKind::AutoDucking | NodeKind::Switch
    )
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ApplyMode {
    Replace,
    Append,
}

/// Validate the complete candidate before publishing any change. Node identity and
/// all non-rack fields are preserved. The caller records one UI undo transaction.
pub fn applied(
    project: &Project,
    node_id: u64,
    preset: &Preset,
    mode: ApplyMode,
    registry: &EffectRegistry,
) -> Result<Project, String> {
    let mut next = project.clone();
    let node = next
        .nodes
        .iter_mut()
        .find(|n| n.id == node_id)
        .ok_or("Preset target no longer exists")?;
    if !supports_rack(&node.kind) {
        return Err("This node cannot host an effect rack".into());
    }
    let effects = preset.instantiate(registry)?;
    match mode {
        ApplyMode::Replace => node.effects = effects,
        ApplyMode::Append => node.effects.extend(effects),
    }
    crate::graph::validate_with_registry(&next, registry)?;
    Ok(next)
}

/// Names are case-insensitively unique; reserve suffix space for bounded UTF-8 names.
pub fn unique_name(base: &str, names: impl Iterator<Item = String>) -> String {
    let names: HashSet<_> = names.map(|s| s.trim().to_lowercase()).collect();
    let base = base.trim();
    if !names.contains(&base.to_lowercase()) {
        return base.into();
    }
    for number in 2.. {
        let suffix = format!(" ({number})");
        let mut end = base.len().min(120 - suffix.len());
        while !base.is_char_boundary(end) {
            end -= 1;
        }
        let name = format!("{}{suffix}", &base[..end]);
        if !names.contains(&name.to_lowercase()) {
            return name;
        }
    }
    unreachable!()
}

#[cfg(test)]
#[path = "effect_presets_tests.rs"]
mod tests;
