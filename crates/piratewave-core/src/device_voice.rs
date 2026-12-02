//! Independently authored microphone/radio coloration; no vendor assets or models.
use crate::{
    effects::{AudioEffect, EffectFactory, ParameterDescriptor},
    Frame,
};
use std::f32::consts::TAU;
const fn p(
    id: &'static str,
    label: &'static str,
    min: f32,
    max: f32,
    default: f32,
    unit: &'static str,
) -> ParameterDescriptor {
    ParameterDescriptor {
        id,
        label,
        min,
        max,
        default,
        unit,
    }
}
const PARAMS: &[ParameterDescriptor] = &[
    p("low_cut", "Low cut", 40., 2000., 300., "Hz"),
    p("high_cut", "High cut", 2200., 18000., 3400., "Hz"),
    p("drive", "Drive", 1., 20., 2., ""),
    p("bits", "Bit depth", 4., 16., 16., "bits"),
    p("rate", "Sample hold rate", 2000., 48000., 48000., "Hz"),
    p("noise", "Speech-gated static", 0., 0.15, 0., ""),
    p("crackle", "Crackle", 0., 1., 0., ""),
    p("dropouts", "Signal dropouts", 0., 1., 0., ""),
    p("output", "Output", -30., 0., -6., "dB"),
    p("mix", "Wet / dry", 0., 1., 1., ""),
];
pub fn factory() -> EffectFactory {
    EffectFactory{id:"device_voice",name:"Device Voice",description:"Band-limited microphone and radio color with saturation, bit crushing, sample hold and speech-gated interference",parameters:PARAMS,create:|r|Box::new(Device::new(r))}
}
#[derive(Clone, Copy)]
struct Filter {
    b: [f32; 3],
    a: [f32; 2],
    z: [[f32; 2]; 2],
}
impl Filter {
    fn new() -> Self {
        Self {
            b: [1., 0., 0.],
            a: [0.; 2],
            z: [[0.; 2]; 2],
        }
    }
    fn tune(&mut self, rate: f32, hz: f32, high: bool) {
        let w = TAU * hz.min(rate * 0.45) / rate;
        let c = w.cos();
        let alpha = w.sin() / 2_f32.sqrt();
        let a0 = 1. + alpha;
        self.b = if high {
            [(1. + c) / 2., -(1. + c), (1. + c) / 2.]
        } else {
            [(1. - c) / 2., 1. - c, (1. - c) / 2.]
        };
        for b in &mut self.b {
            *b /= a0;
        }
        self.a = [-2. * c / a0, (1. - alpha) / a0];
    }
    fn tick(&mut self, x: f32, c: usize) -> f32 {
        let y = self.b[0] * x + self.z[c][0];
        self.z[c][0] = self.b[1] * x - self.a[0] * y + self.z[c][1];
        self.z[c][1] = self.b[2] * x - self.a[1] * y;
        y
    }
}
struct Device {
    rate: f32,
    values: [f32; 10],
    high: Filter,
    low: Filter,
    envelope: f32,
    phase: f32,
    held: Frame,
    random: u32,
    dropout: usize,
    gate: f32,
}
impl Device {
    fn new(rate: f32) -> Self {
        let mut s = Self {
            rate,
            values: std::array::from_fn(|i| PARAMS[i].default),
            high: Filter::new(),
            low: Filter::new(),
            envelope: 0.,
            phase: 1.,
            held: [0.; 2],
            random: 0x7a63ab12,
            dropout: 0,
            gate: 1.,
        };
        s.tune();
        s
    }
    fn tune(&mut self) {
        self.high.tune(self.rate, self.values[0], true);
        self.low.tune(self.rate, self.values[1], false);
    }
    fn random(&mut self) -> f32 {
        self.random ^= self.random << 13;
        self.random ^= self.random >> 17;
        self.random ^= self.random << 5;
        self.random as f32 / u32::MAX as f32
    }
}
impl AudioEffect for Device {
    fn set_parameter(&mut self, id: &str, v: f32) -> Result<(), String> {
        let i = PARAMS
            .iter()
            .position(|p| p.id == id)
            .ok_or_else(|| format!("Unknown parameter {id}"))?;
        if !v.is_finite() || !(PARAMS[i].min..=PARAMS[i].max).contains(&v) {
            return Err(format!("Invalid {id}"));
        }
        self.values[i] = v;
        if i < 2 {
            self.tune();
        }
        Ok(())
    }
    fn process(&mut self, frames: &mut [Frame]) {
        let [_, _, drive, bits, rate, noise, crackle, dropouts, output, mix] = self.values;
        let quant = (2_f32.powf(bits.round() - 1.) - 1.).max(1.);
        let gain = 10_f32.powf(output / 20.);
        let release = (-1. / (self.rate * 0.06)).exp();
        let gate_step = 1. / (self.rate * 0.002);
        for frame in frames {
            let dry = *frame;
            let peak = dry[0].abs().max(dry[1].abs());
            self.envelope = peak.max(self.envelope * release);
            let speech = ((self.envelope - 0.002) * 60.).clamp(0., 1.);
            let r = self.random();
            let hiss = (self.random() * 2. - 1.) * noise * speech;
            let click = if r < crackle * 30. / self.rate {
                (self.random() * 2. - 1.) * 0.5 * speech
            } else {
                0.
            };
            if self.dropout == 0 && r > 1. - dropouts * 8. / self.rate {
                self.dropout = (self.rate * 0.012) as usize;
            }
            let target = if self.dropout > 0 {
                self.dropout -= 1;
                0.15
            } else {
                1.
            };
            self.gate += (target - self.gate).clamp(-gate_step, gate_step);
            let capture = self.phase >= 1.;
            if capture {
                self.phase -= 1.;
            }
            self.phase += rate.min(self.rate) / self.rate;
            for c in 0..2 {
                let x = self.high.tick(dry[c], c);
                let x = (x * drive).tanh();
                if capture {
                    self.held[c] = (x * quant).round() / quant;
                }
                let wet = self.low.tick(self.held[c] * self.gate + hiss + click, c) * gain;
                frame[c] = dry[c] * (1. - mix) + wet * mix;
            }
        }
    }
    fn reset(&mut self) {
        self.high.z = [[0.; 2]; 2];
        self.low.z = [[0.; 2]; 2];
        self.envelope = 0.;
        self.phase = 1.;
        self.held = [0.; 2];
        self.random = 0x7a63ab12;
        self.dropout = 0;
        self.gate = 1.;
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn silence_reset_partition_and_extremes() {
        for rate in [16000., 44100., 48000., 96000.] {
            let mut a = Device::new(rate);
            for p in PARAMS {
                a.set_parameter(p.id, p.max).unwrap();
            }
            let mut silent = vec![[0.; 2]; 4096];
            a.process(&mut silent);
            assert!(silent.iter().flatten().all(|x| *x == 0.));
            let source: Vec<_> = (0..8192)
                .map(|i| [(i as f32 * 0.11).sin() * 0.4; 2])
                .collect();
            let mut full = source.clone();
            a.reset();
            a.process(&mut full);
            let mut split = source.clone();
            a.reset();
            for chunk in split.chunks_mut(137) {
                a.process(chunk);
            }
            assert_eq!(full, split);
            // Filter overshoot and added interference need headroom; preset limiters
            // bound final output. The processor itself must remain stable.
            assert!(full.iter().flatten().all(|x| x.is_finite() && x.abs() < 4.));
            assert!(a.set_parameter("bits", f32::NAN).is_err());
        }
    }
    #[test]
    fn bandwidth_rejects_bass_and_treble_and_dry_is_exact() {
        let render = |hz: f32| {
            let mut d = Device::new(48000.);
            d.set_parameter("drive", 1.).unwrap();
            let mut f: Vec<_> = (0..48000)
                .map(|i| [(TAU * hz * i as f32 / 48000.).sin() * 0.1; 2])
                .collect();
            d.process(&mut f);
            f[24000..].iter().map(|f| f[0] * f[0]).sum::<f32>()
        };
        let mid = render(1000.);
        assert!(render(60.) < mid * 0.02);
        assert!(render(12000.) < mid * 0.02);
        let mut d = Device::new(48000.);
        d.set_parameter("mix", 0.).unwrap();
        let mut f = [[0.2, -0.3]; 256];
        d.process(&mut f);
        assert_eq!(f, [[0.2, -0.3]; 256]);
    }
}
