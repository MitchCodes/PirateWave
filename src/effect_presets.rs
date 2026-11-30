//! Personal preset storage. Never runs on an audio thread.
use piratewave_core::{
    effect_presets::{self as model, Preset, PresetFile},
    effects::EffectRegistry,
};
use std::{
    io::Read,
    path::{Path, PathBuf},
};

pub struct Store {
    pub builtins: Vec<Preset>,
    personal: PresetFile,
    path: Option<PathBuf>,
    pub load_error: Option<String>,
}

pub fn default_path() -> PathBuf {
    crate::storage::default_path().with_file_name("effect-presets.json")
}

pub fn read_file(path: &Path, registry: &EffectRegistry) -> Result<PresetFile, String> {
    let file = std::fs::File::open(path).map_err(|e| format!("Reading {}: {e}", path.display()))?;
    let mut bytes = Vec::new();
    file.take(model::MAX_FILE_BYTES as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    PresetFile::decode(&bytes, registry)
}

fn new_id() -> Result<String, String> {
    let mut bytes = [0u8; 16];
    getrandom::fill(&mut bytes).map_err(|e| format!("Cannot create preset identity: {e}"))?;
    Ok(format!(
        "user.{}",
        bytes.iter().map(|b| format!("{b:02x}")).collect::<String>()
    ))
}

impl Store {
    pub fn new(path: Option<PathBuf>, registry: &EffectRegistry) -> Self {
        let mut store = Self {
            builtins: model::builtins(registry),
            personal: PresetFile::default(),
            path,
            load_error: None,
        };
        store.reload(registry);
        store
    }
    pub fn reload(&mut self, registry: &EffectRegistry) {
        let Some(path) = &self.path else {
            return;
        };
        match std::fs::File::open(path) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                self.personal = PresetFile::default();
                self.load_error = None;
            }
            Err(e) => self.load_error = Some(format!("Cannot open {}: {e}. Personal changes are disabled; repair the file and Reload. Built-in presets remain available.", path.display())),
            Ok(_) => match read_file(path, registry) {
                Ok(file) => { self.personal = file; self.load_error = None; }
                Err(e) => self.load_error = Some(format!("{e}. The original file is untouched. Personal changes are disabled; repair or move {} and Reload. Built-in presets remain available.", path.display())),
            }
        }
    }
    pub fn personal(&self) -> &[Preset] {
        &self.personal.presets
    }
    pub fn find(&self, id: &str, builtin: bool) -> Option<&Preset> {
        if builtin {
            &self.builtins
        } else {
            &self.personal.presets
        }
        .iter()
        .find(|p| p.id == id)
    }
    fn commit(&mut self, next: PresetFile, registry: &EffectRegistry) -> Result<(), String> {
        if self.load_error.is_some() {
            return Err("Repair the personal library and Reload before changing presets".into());
        }
        next.validate(registry)?;
        let bytes = serde_json::to_vec_pretty(&next).map_err(|e| e.to_string())?;
        if bytes.len() > model::MAX_FILE_BYTES {
            return Err("The personal library exceeds 8 MiB".into());
        }
        if let Some(path) = &self.path {
            crate::storage::save_json(path, &next).map_err(|e| format!("{e:#}"))?;
        }
        self.personal = next;
        Ok(())
    }
    /// Copies only; imported identity and any apparent built-in provenance grant no privileges.
    pub fn import(
        &mut self,
        file: PresetFile,
        registry: &EffectRegistry,
    ) -> Result<Vec<String>, String> {
        file.validate(registry)?;
        let mut next = self.personal.clone();
        let mut ids = vec![];
        for mut preset in file.presets {
            preset.id = new_id()?;
            preset.name = model::unique_name(
                &preset.name,
                self.builtins
                    .iter()
                    .chain(next.presets.iter())
                    .map(|p| p.name.clone()),
            );
            preset.normalize(registry)?;
            ids.push(preset.id.clone());
            next.presets.push(preset);
        }
        self.commit(next, registry)?;
        Ok(ids)
    }
    pub fn save_copy(
        &mut self,
        preset: Preset,
        registry: &EffectRegistry,
    ) -> Result<String, String> {
        Ok(self
            .import(
                PresetFile {
                    presets: vec![preset],
                    ..Default::default()
                },
                registry,
            )?
            .remove(0))
    }
    pub fn update(&mut self, mut preset: Preset, registry: &EffectRegistry) -> Result<(), String> {
        preset.name = preset.name.trim().into();
        preset.description = preset.description.trim().into();
        preset.category = preset.category.trim().into();
        preset.normalize(registry)?;
        if self
            .builtins
            .iter()
            .any(|p| p.name.eq_ignore_ascii_case(&preset.name))
        {
            return Err("Choose a personal preset name different from a built-in preset".into());
        }
        let mut next = self.personal.clone();
        let slot = next
            .presets
            .iter_mut()
            .find(|p| p.id == preset.id)
            .ok_or("Only personal presets can be updated")?;
        *slot = preset;
        self.commit(next, registry)
    }
    pub fn delete(&mut self, id: &str, registry: &EffectRegistry) -> Result<(), String> {
        if !self.personal.presets.iter().any(|p| p.id == id) {
            return Err("Only personal presets can be deleted".into());
        }
        let mut next = self.personal.clone();
        next.presets.retain(|p| p.id != id);
        self.commit(next, registry)
    }
    pub fn export(
        &self,
        presets: Vec<Preset>,
        path: &Path,
        registry: &EffectRegistry,
    ) -> Result<(), String> {
        // Do not let Export overwrite the live library or its atomic-write temporary file.
        if let Some(library) = &self.path {
            let resolve = |p: &Path| p.canonicalize().unwrap_or_else(|_| p.to_owned());
            if resolve(path) == resolve(library)
                || resolve(path) == resolve(&library.with_extension("json.tmp"))
            {
                return Err("Choose an export file outside the active personal library".into());
            }
        }
        let file = PresetFile {
            presets,
            ..Default::default()
        };
        file.validate(registry)?;
        if serde_json::to_vec_pretty(&file)
            .map_err(|e| e.to_string())?
            .len()
            > model::MAX_FILE_BYTES
        {
            return Err("Export exceeds 8 MiB".into());
        }
        crate::storage::save_json(path, &file).map_err(|e| format!("Export failed: {e:#}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use piratewave_core::effects::EffectSpec;
    struct Sandbox(PathBuf);
    impl Sandbox {
        fn new() -> Self {
            let path =
                std::env::temp_dir().join(format!("piratewave-presets-{}", new_id().unwrap()));
            std::fs::create_dir_all(&path).unwrap();
            Self(path)
        }
        fn file(&self) -> PathBuf {
            self.0.join("effect-presets.json")
        }
    }
    impl Drop for Sandbox {
        fn drop(&mut self) {
            assert!(self
                .0
                .canonicalize()
                .unwrap()
                .starts_with(std::env::temp_dir().canonicalize().unwrap()));
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
    fn sample(registry: &EffectRegistry) -> Preset {
        Preset::capture(
            "test".into(),
            "Example".into(),
            String::new(),
            "Custom".into(),
            &[EffectSpec::new(registry.get("gain").unwrap())],
            registry,
        )
        .unwrap()
    }
    #[test]
    fn personal_lifecycle_import_export_and_restart_are_independent_copies() {
        let sandbox = Sandbox::new();
        let r = EffectRegistry::default();
        let mut store = Store::new(Some(sandbox.file()), &r);
        let builtin_before = store.builtins.clone();
        let p = sample(&r);
        let id = store.save_copy(p.clone(), &r).unwrap();
        assert_ne!(id, p.id);
        let id2 = store.save_copy(p, &r).unwrap();
        assert_ne!(id, id2);
        assert_eq!(store.personal()[1].name, "Example (2)");
        let mut edited = store.find(&id, false).unwrap().clone();
        edited.name = "Renamed".into();
        edited.effects[0].parameters.insert("gain".into(), -6.);
        store.update(edited.clone(), &r).unwrap();
        assert_eq!(store.find(&id, false), Some(&edited));
        assert_eq!(store.personal()[1].effects[0].parameters["gain"], 0.);
        let export = sandbox.0.join("export.piratewave-presets.json");
        store
            .export(store.personal().to_vec(), &export, &r)
            .unwrap();
        let imported = store.import(read_file(&export, &r).unwrap(), &r).unwrap();
        assert_eq!(imported.len(), 2);
        assert_eq!(store.personal()[2].name, "Renamed (2)");
        let restarted = Store::new(Some(sandbox.file()), &r);
        assert_eq!(store.personal(), restarted.personal());
        store.delete(&id, &r).unwrap();
        assert!(store.find(&id, false).is_none());
        assert_eq!(store.builtins, builtin_before);
        assert!(store.delete("builtin.fake", &r).is_err());
        edited.id = "builtin.fake".into();
        assert!(store.update(edited, &r).is_err());
        assert!(store
            .export(store.personal().to_vec(), &sandbox.file(), &r)
            .is_err());
    }
    #[test]
    fn corrupt_library_is_preserved_and_blocks_all_mutations_until_repaired() {
        let sandbox = Sandbox::new();
        let r = EffectRegistry::default();
        std::fs::write(sandbox.file(), b"broken-json").unwrap();
        let mut store = Store::new(Some(sandbox.file()), &r);
        assert!(store.load_error.is_some());
        assert!(store.save_copy(sample(&r), &r).is_err());
        assert_eq!(std::fs::read(sandbox.file()).unwrap(), b"broken-json");
        std::fs::rename(sandbox.file(), sandbox.0.join("broken-backup.json")).unwrap();
        store.reload(&r);
        assert!(store.load_error.is_none());
        store.save_copy(sample(&r), &r).unwrap();
        assert_eq!(
            std::fs::read(sandbox.0.join("broken-backup.json")).unwrap(),
            b"broken-json"
        );
    }
    #[test]
    fn invalid_batch_and_failed_save_leave_memory_and_disk_unchanged() {
        let sandbox = Sandbox::new();
        let r = EffectRegistry::default();
        let mut store = Store::new(Some(sandbox.file()), &r);
        store.save_copy(sample(&r), &r).unwrap();
        let before = store.personal().to_vec();
        let bytes = std::fs::read(sandbox.file()).unwrap();
        let mut invalid = sample(&r);
        invalid.id = "different".into();
        invalid.name = "Invalid".into();
        invalid.effects[0].parameters.insert("unknown".into(), 1.);
        assert!(store
            .import(
                PresetFile {
                    presets: vec![sample(&r), invalid],
                    ..Default::default()
                },
                &r
            )
            .is_err());
        assert_eq!(store.personal(), before);
        assert_eq!(std::fs::read(sandbox.file()).unwrap(), bytes);
        // Force atomic-write failure by occupying its temporary path with a directory.
        std::fs::create_dir(sandbox.file().with_extension("json.tmp")).unwrap();
        assert!(store.save_copy(sample(&r), &r).is_err());
        assert_eq!(store.personal(), before);
        assert_eq!(std::fs::read(sandbox.file()).unwrap(), bytes);
    }
    #[test]
    fn builtins_are_immutable_and_exports_import_as_personal() {
        let sandbox = Sandbox::new();
        let r = EffectRegistry::default();
        let mut store = Store::new(Some(sandbox.file()), &r);
        assert!(!store.builtins.is_empty());
        let builtin = store.builtins[0].clone();
        assert!(store.delete(&builtin.id, &r).is_err());
        assert!(store.update(builtin.clone(), &r).is_err());
        let path = sandbox.0.join("builtin.json");
        store.export(vec![builtin.clone()], &path, &r).unwrap();
        let ids = store.import(read_file(&path, &r).unwrap(), &r).unwrap();
        let personal = store.find(&ids[0], false).unwrap();
        assert_eq!(personal.effects, builtin.effects);
        assert_ne!(personal.id, builtin.id);
        assert_ne!(personal.name, builtin.name);
        assert_eq!(store.find(&builtin.id, true), Some(&builtin));
    }
}
