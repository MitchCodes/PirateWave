//! Independent live rack audition. Building/replacing chains is control-thread work.
use crate::{
    effects::{AudioEffect, EffectRegistry, EffectSpec},
    Frame, BLOCK_SIZE,
};

pub struct Chain {
    specs: Vec<EffectSpec>,
    current: Vec<Box<dyn AudioEffect>>,
    previous: Vec<Box<dyn AudioEffect>>,
    fade_left: usize,
    fade_length: usize,
    rate: f32,
}
impl Chain {
    pub fn new(
        specs: &[EffectSpec],
        dry: bool,
        rate: f32,
        registry: &EffectRegistry,
    ) -> Result<Self, String> {
        let mut chain = Self {
            specs: vec![],
            current: vec![],
            previous: vec![],
            fade_left: 0,
            fade_length: (rate * 0.05).max(1.) as usize,
            rate,
        };
        chain.update(specs, dry, registry)?;
        // Initial output gain fades up in the device worker; do not leak dry speech
        // while starting a new audition with an initially empty prior chain.
        chain.fade_left = 0;
        Ok(chain)
    }
    pub fn update(
        &mut self,
        specs: &[EffectSpec],
        dry: bool,
        registry: &EffectRegistry,
    ) -> Result<(), String> {
        if specs.len() > 16 {
            return Err("A test supports up to 16 rack effects".into());
        }
        for spec in specs {
            registry.validate(spec)?;
        }
        let enabled: Vec<_> = specs
            .iter()
            .filter(|s| s.enabled && !dry)
            .cloned()
            .collect();
        if enabled == self.specs {
            return Ok(());
        }
        if enabled.len() == self.specs.len()
            && enabled
                .iter()
                .zip(&self.specs)
                .all(|(a, b)| a.id == b.id && a.kind == b.kind)
        {
            for (effect, spec) in self.current.iter_mut().zip(&enabled) {
                registry.configure(effect.as_mut(), spec)?;
            }
        } else {
            let next = enabled
                .iter()
                .map(|s| registry.create(s, self.rate))
                .collect::<Result<Vec<_>, _>>()?;
            self.previous = std::mem::replace(&mut self.current, next);
            self.fade_left = self.fade_length;
        }
        self.specs = enabled;
        Ok(())
    }
    pub fn process(&mut self, audio: &mut [Frame]) -> Result<(), String> {
        for block in audio.chunks_mut(BLOCK_SIZE) {
            let mut old = [[0.; 2]; BLOCK_SIZE];
            if self.fade_left > 0 {
                old[..block.len()].copy_from_slice(block);
            }
            for effect in &mut self.current {
                effect.process(block);
                if effect.faulted() {
                    return Err("An audition effect failed; test stopped".into());
                }
            }
            if self.fade_left > 0 {
                for effect in &mut self.previous {
                    effect.process(&mut old[..block.len()]);
                    if effect.faulted() {
                        return Err("An audition effect failed; test stopped".into());
                    }
                }
                for (frame, prior) in block.iter_mut().zip(old) {
                    let mix = 1. - self.fade_left as f32 / self.fade_length as f32;
                    for c in 0..2 {
                        frame[c] = prior[c] * (1. - mix) + frame[c] * mix;
                    }
                    self.fade_left = self.fade_left.saturating_sub(1);
                }
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn disabled_effects_dry_comparison_and_parameter_changes_are_audible_without_resetting_identity(
    ) {
        let r = EffectRegistry::default();
        let mut spec = EffectSpec::new(r.get("gain").unwrap());
        spec.parameters.insert("gain".into(), -20.);
        let mut chain = Chain::new(&[spec.clone()], false, 48000., &r).unwrap();
        let render = |chain: &mut Chain| {
            let mut audio = vec![[0.5; 2]; 4096];
            chain.process(&mut audio).unwrap();
            audio[4095][0]
        };
        assert!((render(&mut chain) - 0.05).abs() < 1e-5);
        spec.enabled = false;
        chain.update(&[spec.clone()], false, &r).unwrap();
        assert!((render(&mut chain) - 0.5).abs() < 1e-5);
        spec.enabled = true;
        chain.update(&[spec.clone()], false, &r).unwrap();
        assert!((render(&mut chain) - 0.05).abs() < 1e-5);
        chain.update(&[spec.clone()], true, &r).unwrap();
        assert!((render(&mut chain) - 0.5).abs() < 1e-5);
        chain.update(&[spec.clone()], false, &r).unwrap();
        let _ = render(&mut chain);
        spec.parameters.insert("gain".into(), -6.);
        chain.update(&[spec], false, &r).unwrap();
        assert!((render(&mut chain) - 0.2505936).abs() < 1e-5);
    }
    #[test]
    fn replacement_crossfades_and_invalid_updates_leave_the_previous_chain() {
        let r = EffectRegistry::default();
        let mut s = EffectSpec::new(r.get("gain").unwrap());
        s.parameters.insert("gain".into(), -20.);
        let mut chain = Chain::new(&[], false, 48000., &r).unwrap();
        chain.update(&[s.clone()], false, &r).unwrap();
        let mut audio = vec![[0.5; 2]; 2500];
        chain.process(&mut audio).unwrap();
        assert_eq!(audio[0], [0.5; 2]);
        assert!(audio.windows(2).all(|p| (p[1][0] - p[0][0]).abs() < 0.001));
        assert!((audio[2499][0] - 0.05).abs() < 1e-5);
        s.parameters.insert("invalid".into(), 1.);
        assert!(chain.update(&[s], false, &r).is_err());
        let mut audio = [[0.5; 2]; 128];
        chain.process(&mut audio).unwrap();
        assert!((audio[0][0] - 0.05).abs() < 1e-5);
    }
}
