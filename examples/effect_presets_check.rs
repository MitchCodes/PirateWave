//! Render every bundled preset on the repository speech fixture and measure allocations.
//! cargo run --release --example effect_presets_check --locked
use piratewave_core::{effect_presets, effects::EffectRegistry, Frame};
use std::{
    alloc::{GlobalAlloc, Layout, System},
    sync::atomic::{AtomicBool, AtomicUsize, Ordering},
};
struct Measured;
static TRACK: AtomicBool = AtomicBool::new(false);
static ALLOCATIONS: AtomicUsize = AtomicUsize::new(0);
unsafe impl GlobalAlloc for Measured {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        if TRACK.load(Ordering::Relaxed) {
            ALLOCATIONS.fetch_add(1, Ordering::Relaxed);
        }
        System.alloc(l)
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        System.dealloc(p, l)
    }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, size: usize) -> *mut u8 {
        if TRACK.load(Ordering::Relaxed) {
            ALLOCATIONS.fetch_add(1, Ordering::Relaxed);
        }
        System.realloc(p, l, size)
    }
}
#[global_allocator]
static ALLOCATOR: Measured = Measured;

fn main() -> anyhow::Result<()> {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let output = root.join("dist/preset-auditions");
    std::fs::create_dir_all(&output)?;
    let reader = hound::WavReader::open(root.join("docs/audio/voice-clean.wav"))?;
    let format = reader.spec();
    let samples: Vec<f32> = match format.sample_format {
        hound::SampleFormat::Float => reader.into_samples::<f32>().collect::<Result<_, _>>()?,
        hound::SampleFormat::Int => reader
            .into_samples::<i32>()
            .map(|s| s.map(|v| v as f32 / 2_f32.powi(format.bits_per_sample as i32 - 1)))
            .collect::<Result<_, _>>()?,
    };
    let mut input: Vec<Frame> = samples
        .chunks(format.channels as usize)
        .map(|s| [s[0], *s.get(1).unwrap_or(&s[0])])
        .collect();
    input.extend(vec![[0.; 2]; format.sample_rate as usize]);
    let r = EffectRegistry::default();
    let mut results = vec![];
    for preset in effect_presets::builtins(&r) {
        let specs = preset.instantiate(&r).map_err(anyhow::Error::msg)?;
        let mut effects = specs
            .iter()
            .map(|s| r.create(s, format.sample_rate as f32))
            .collect::<Result<Vec<_>, _>>()
            .map_err(anyhow::Error::msg)?;
        let mut audio = input.clone();
        ALLOCATIONS.store(0, Ordering::Relaxed);
        TRACK.store(true, Ordering::Relaxed);
        let start = std::time::Instant::now();
        for block in audio.chunks_mut(128) {
            for (spec, effect) in specs.iter().zip(&mut effects) {
                if spec.enabled {
                    effect.process(block);
                }
            }
        }
        let elapsed = start.elapsed();
        TRACK.store(false, Ordering::Relaxed);
        let allocations = ALLOCATIONS.load(Ordering::Relaxed);
        anyhow::ensure!(
            allocations == 0,
            "{} allocated during rendering",
            preset.name
        );
        anyhow::ensure!(
            effects.iter().all(|e| !e.faulted()),
            "{} processor fault",
            preset.name
        );
        anyhow::ensure!(
            audio.iter().flatten().all(|v| v.is_finite()),
            "{} nonfinite output",
            preset.name
        );
        let peak = audio
            .iter()
            .flatten()
            .map(|v| v.abs())
            .fold(0_f32, f32::max);
        let rms = (audio
            .iter()
            .flatten()
            .map(|v| (*v as f64).powi(2))
            .sum::<f64>()
            / (audio.len() * 2) as f64)
            .sqrt();
        anyhow::ensure!(
            peak <= 1.0 && rms > 0.00001,
            "{} clipped or silent: peak={peak} rms={rms}",
            preset.name
        );
        let path = output.join(format!("{}.wav", preset.id));
        let mut writer = hound::WavWriter::create(
            &path,
            hound::WavSpec {
                channels: 2,
                sample_rate: format.sample_rate,
                bits_per_sample: 32,
                sample_format: hound::SampleFormat::Float,
            },
        )?;
        for sample in audio.iter().flatten() {
            writer.write_sample(*sample)?;
        }
        writer.finalize()?;
        let realtime =
            elapsed.as_secs_f64() / (audio.len() as f64 / format.sample_rate as f64) * 100.;
        println!(
            "{}: zero allocations, peak {:.3}, RMS {:.4}, {:.2}% realtime",
            preset.name, peak, rms, realtime
        );
        results.push(serde_json::json!({"id":preset.id,"name":preset.name,"sample_rate":format.sample_rate,"peak":peak,"rms":rms,"processing_allocations":allocations,"realtime_percent":realtime,"path":path}));
    }
    std::fs::write(
        output.join("report.json"),
        serde_json::to_vec_pretty(&results)?,
    )?;
    Ok(())
}
