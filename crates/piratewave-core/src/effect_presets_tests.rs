use super::*;
use crate::project::Node;

fn preset() -> Preset {
    let registry = EffectRegistry::default();
    let mut effect = EffectSpec::new(registry.get("gain").unwrap());
    effect.parameters.insert("gain".into(), -9.);
    effect.enabled = false;
    effect
        .keybinds
        .insert(crate::shortcuts::EffectAction::Toggle, "F8".into());
    Preset::capture(
        "test".into(),
        "Quiet".into(),
        "Test".into(),
        "Utility".into(),
        &[effect],
        &registry,
    )
    .unwrap()
}

#[test]
fn portable_roundtrip_has_no_runtime_identity_or_bindings_and_materializes_defaults() {
    let registry = EffectRegistry::default();
    let mut p = preset();
    p.effects[0].parameters.clear();
    let file = PresetFile {
        presets: vec![p],
        ..Default::default()
    };
    let bytes = serde_json::to_vec(&file).unwrap();
    let decoded = PresetFile::decode(&bytes, &registry).unwrap();
    assert_eq!(decoded.presets[0].effects[0].parameters["gain"], 0.);
    let a = decoded.presets[0].instantiate(&registry).unwrap();
    let b = decoded.presets[0].instantiate(&registry).unwrap();
    assert_ne!(a[0].id, b[0].id);
    assert!(!a[0].enabled);
    assert!(a[0].keybinds.is_empty() && a[0].extension_keybinds.is_empty());
    assert!(a[0].extension.is_none() && a[0].extension_descriptor.is_none());
    let effect_json = serde_json::to_value(&decoded.presets[0].effects[0]).unwrap();
    assert_eq!(effect_json.as_object().unwrap().len(), 3);
    assert_eq!(
        PresetFile::decode(&serde_json::to_vec(&decoded).unwrap(), &registry).unwrap(),
        decoded
    );
}

#[test]
fn rejects_invalid_imports_without_silent_coercion() {
    let registry = EffectRegistry::default();
    let good = PresetFile {
        presets: vec![preset()],
        ..Default::default()
    };
    let json = serde_json::to_value(&good).unwrap();
    for (path, value) in [
        (vec!["version"], serde_json::json!(2)),
        (vec!["format"], serde_json::json!("workspace")),
    ] {
        let mut broken = json.clone();
        broken[path[0]] = value;
        assert!(PresetFile::decode(&serde_json::to_vec(&broken).unwrap(), &registry).is_err());
    }
    for field in ["keybinds", "extension", "id", "voice_model"] {
        let mut broken = json.clone();
        broken["presets"][0]["effects"][0][field] = serde_json::json!({});
        assert!(PresetFile::decode(&serde_json::to_vec(&broken).unwrap(), &registry).is_err());
    }
    for kind in ["missing", "vendor/processor", "VoiceChanger"] {
        let mut p = preset();
        p.effects[0].kind = kind.into();
        assert!(p.validate(&registry).is_err());
    }
    for value in [f32::NAN, f32::INFINITY, -61., 25.] {
        let mut p = preset();
        p.effects[0].parameters.insert("gain".into(), value);
        assert!(p.validate(&registry).is_err());
    }
    let mut p = preset();
    p.effects[0].parameters.insert("typo".into(), 0.);
    assert!(p.validate(&registry).is_err());
    let mut p = preset();
    p.effects[0] = PresetEffect {
        kind: "vocoder".into(),
        enabled: true,
        parameters: [("mode".into(), 0.5)].into(),
    };
    assert!(p.validate(&registry).is_err());
    let mut p = preset();
    p.effects.clear();
    assert!(p.validate(&registry).is_err());
    let mut p = preset();
    p.effects = vec![p.effects[0].clone(); 17];
    assert!(p.validate(&registry).is_err());
    let mut file = good.clone();
    file.presets.push(file.presets[0].clone());
    assert!(file.validate(&registry).is_err());
    assert!(PresetFile::decode(&vec![b' '; MAX_FILE_BYTES + 1], &registry).is_err());
    assert!(PresetFile::decode(b"{bad", &registry).is_err());
    let mut p = preset();
    p.name = " \n".into();
    assert!(p.validate(&registry).is_err());
    let mut file = good;
    file.presets = vec![preset(); MAX_PRESETS + 1];
    assert!(file.validate(&registry).is_err());
}

#[test]
fn apply_is_transactional_preserves_node_state_and_enforces_both_limits() {
    let registry = EffectRegistry::default();
    let p = preset();
    let mut project = Project::default();
    let mut node = Node::new(9000, "Processor", NodeKind::Processor, [1., 2.]);
    node.gain_db = -12.;
    node.mute = true;
    node.effects_disabled = true;
    node.keybinds
        .insert(crate::shortcuts::NodeAction::ToggleDisabled, "F9".into());
    node.effects = p.instantiate(&registry).unwrap();
    project.nodes.push(node.clone());
    let original = serde_json::to_value(&project).unwrap();
    let added = applied(&project, node.id, &p, ApplyMode::Append, &registry).unwrap();
    let mut added_node = added.nodes.last().unwrap().clone();
    assert_eq!(added_node.effects.len(), 2);
    assert_ne!(added_node.effects[0].id, added_node.effects[1].id);
    added_node.effects = node.effects.clone();
    assert_eq!(added_node, node);
    let replaced = applied(&added, node.id, &p, ApplyMode::Replace, &registry).unwrap();
    assert_eq!(replaced.nodes.last().unwrap().effects.len(), 1);
    assert_eq!(serde_json::to_value(&project).unwrap(), original);
    let mut full = project.clone();
    full.nodes.last_mut().unwrap().effects = (0..16)
        .map(|_| p.instantiate(&registry).unwrap().remove(0))
        .collect();
    assert!(applied(&full, node.id, &p, ApplyMode::Append, &registry).is_err());
    assert!(applied(&full, node.id, &p, ApplyMode::Replace, &registry).is_ok());
    for id in 9001..9008 {
        let mut n = Node::new(id, "More", NodeKind::Processor, [0.; 2]);
        n.effects = (0..16)
            .map(|_| p.instantiate(&registry).unwrap().remove(0))
            .collect();
        full.nodes.push(n);
    }
    full.nodes
        .push(Node::new(9010, "Empty", NodeKind::Processor, [0.; 2]));
    assert!(applied(&full, 9010, &p, ApplyMode::Replace, &registry).is_err());
    for kind in [
        NodeKind::VoiceChanger,
        NodeKind::AutoDucking,
        NodeKind::Switch,
        NodeKind::Output { device: None },
    ] {
        let mut q = project.clone();
        q.nodes.last_mut().unwrap().kind = kind;
        assert!(applied(&q, node.id, &p, ApplyMode::Replace, &registry).is_err());
    }
    assert!(applied(&project, 999999, &p, ApplyMode::Replace, &registry).is_err());
}

#[test]
fn unique_names_remain_bounded_and_unicode_safe() {
    let name = "é".repeat(60);
    let next = unique_name(&name, [name.clone()].into_iter());
    assert!(next.len() <= 120 && next.ends_with(" (2)"));
    assert_eq!(
        unique_name("Test", ["test".into(), "Test (2)".into()].into_iter()),
        "Test (3)"
    );
}

#[test]
fn bundled_library_is_distinct_portable_and_stable_on_audio() {
    let registry = EffectRegistry::default();
    let presets = builtins(&registry);
    assert!(
        (12..=20).contains(&presets.len()),
        "Curated library must ship 12–20 verified presets"
    );
    PresetFile {
        presets: presets.clone(),
        ..Default::default()
    }
    .validate(&registry)
    .unwrap();
    let mut chains = HashSet::new();
    for p in &presets {
        assert!(p.id.starts_with("builtin."));
        assert!(
            chains.insert(serde_json::to_string(&p.effects).unwrap()),
            "Duplicate chain: {}",
            p.name
        );
        for rate in [8000., 44100., 48000., 96000., 384000.] {
            let specs = p.instantiate(&registry).unwrap();
            let mut processors: Vec<_> = specs
                .iter()
                .map(|s| registry.create(s, rate).unwrap())
                .collect();
            // Silence, voiced/formant-rich bursts, loud transients, and tail; irregular blocks.
            let length = (rate * 0.6) as usize;
            let mut audio: Vec<crate::Frame> = (0..length)
                .map(|i| {
                    let t = i as f32 / rate;
                    let v = if t < 0.05 || t > 0.4 {
                        0.
                    } else if t > 0.3 {
                        if i % 71 == 0 {
                            3.
                        } else {
                            0.
                        }
                    } else {
                        0.25 * ((t * 130. * std::f32::consts::TAU).sin()
                            + 0.4 * (t * 780. * std::f32::consts::TAU).sin())
                    };
                    [v, v * 0.8]
                })
                .collect();
            for block in audio.chunks_mut(73) {
                for (spec, processor) in specs.iter().zip(processors.iter_mut()) {
                    if spec.enabled {
                        processor.process(block);
                    }
                    assert!(!processor.faulted(), "{} failed at {rate}", p.name);
                }
                assert!(
                    block
                        .iter()
                        .flatten()
                        .all(|v| v.is_finite() && v.abs() < 16.),
                    "Unstable {} at {rate}",
                    p.name
                );
            }
            for processor in &mut processors {
                processor.reset();
                assert!(!processor.faulted());
            }
        }
    }
}
