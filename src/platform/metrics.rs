use crate::protocol::Telemetry;
use anyhow::Result;
use std::{
    collections::VecDeque,
    io::{self, BufRead, Write},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::{Duration, Instant},
};
pub fn worker() -> Result<()> {
    let enabled = Arc::new(AtomicBool::new(false));
    let running = enabled.clone();
    thread::spawn(move || {
        for line in io::stdin().lock().lines().map_while(Result::ok) {
            if let Ok(v) = serde_json::from_str::<serde_json::Value>(&line) {
                running.store(v["audio"].as_bool().unwrap_or(false), Ordering::Relaxed);
            }
        }
        std::process::exit(0);
    });
    let gpu = Arc::new(Mutex::new((None, Instant::now())));
    let g = gpu.clone();
    thread::spawn(move || {
        if let Ok(n) = nvml_wrapper::Nvml::init() {
            if let Ok(d) = n.device_by_index(0) {
                loop {
                    let result =
                        d.utilization_rates()
                            .ok()
                            .zip(d.memory_info().ok())
                            .map(|(u, m)| {
                                (
                                    u.gpu as f32,
                                    m.used as f64 / 1073741824.,
                                    m.total as f64 / 1073741824.,
                                )
                            });
                    *g.lock().unwrap() = (result, Instant::now());
                    thread::sleep(Duration::from_secs(1));
                }
            }
        }
    });
    let audio = Arc::new(Mutex::new((vec![0.; 32], Instant::now())));
    let a = audio.clone();
    let active = enabled.clone();
    thread::spawn(move || {
        let _ = wasapi::initialize_mta();
        loop {
            if !active.load(Ordering::Relaxed) {
                thread::sleep(Duration::from_millis(200));
                continue;
            }
            if let Err(e) = capture(&active, &a) {
                eprintln!("Audio loopback: {e:#}");
                thread::sleep(Duration::from_secs(3));
            }
        }
    });
    let mut system = sysinfo::System::new();
    system.refresh_memory();
    system.refresh_cpu_usage();
    let mut state = Telemetry::default();
    let mut next_stats = Instant::now();
    loop {
        let now = Instant::now();
        if now >= next_stats {
            next_stats = now + Duration::from_secs(1);
            system.refresh_memory();
            system.refresh_cpu_usage();
            state.cpu = system.global_cpu_usage();
            state.ram_total = system.total_memory() as f64 / 1073741824.;
            state.ram_used = system.used_memory() as f64 / 1073741824.;
            state.ram = if state.ram_total > 0. {
                (100. * state.ram_used / state.ram_total) as f32
            } else {
                0.
            };
            let g = gpu.lock().unwrap();
            let current = if g.1.elapsed() < Duration::from_secs(3) {
                g.0
            } else {
                None
            };
            state.gpu = current.map(|g| g.0);
            state.gpu_used = current.map(|g| g.1);
            state.gpu_total = current.map(|g| g.2);
        }
        let a = audio.lock().unwrap();
        for (i, level) in state.levels.iter_mut().enumerate() {
            *level =
                if enabled.load(Ordering::Relaxed) && a.1.elapsed() < Duration::from_millis(300) {
                    a.0[i].max(*level * 0.72)
                } else {
                    *level * 0.72
                };
        }
        drop(a);
        serde_json::to_writer(io::stdout().lock(), &state)?;
        println!();
        io::stdout().flush()?;
        thread::sleep(Duration::from_millis(if enabled.load(Ordering::Relaxed) {
            50
        } else {
            500
        }));
    }
}
fn capture(enabled: &AtomicBool, levels: &Mutex<(Vec<f32>, Instant)>) -> Result<()> {
    use wasapi::*;
    let device = get_default_device(&Direction::Render)?;
    let mut client = device.get_iaudioclient()?;
    let mix = client.get_mixformat()?;
    let rate = mix.get_samplespersec();
    let channels = mix.get_nchannels() as usize;
    let format = WaveFormat::new(32, 32, &SampleType::Float, rate as usize, channels, None);
    let (_, period) = client.get_periods()?;
    client.initialize_client(
        &format,
        period,
        &Direction::Capture,
        &ShareMode::Shared,
        true,
    )?;
    let event = client.set_get_eventhandle()?;
    let reader = client.get_audiocaptureclient()?;
    client.start_stream()?;
    let mut bytes = VecDeque::new();
    let chunk = 2048 * channels * 4;
    let mut planner = rustfft::FftPlanner::<f32>::new();
    let fft = planner.plan_fft_forward(2048);
    let mut last = Instant::now();
    let result = (|| -> Result<()> {
        while enabled.load(Ordering::Relaxed) {
            reader.read_from_device_to_deque(&mut bytes)?;
            if bytes.len() > chunk * 10 {
                bytes.drain(..bytes.len() - chunk);
            }
            while bytes.len() >= chunk {
                let block: Vec<u8> = bytes.drain(..chunk).collect();
                let mut input = Vec::with_capacity(2048);
                for (i, frame) in block.chunks_exact(channels * 4).enumerate() {
                    let value = frame
                        .chunks_exact(4)
                        .map(|b| f32::from_le_bytes(b.try_into().unwrap()))
                        .filter(|v| v.is_finite())
                        .sum::<f32>()
                        / channels as f32;
                    let hann = 0.5 * (1. - (std::f32::consts::TAU * i as f32 / 2047.).cos());
                    input.push(rustfft::num_complex::Complex::new(value * hann, 0.));
                }
                fft.process(&mut input);
                let mut bars = vec![0f32; 32];
                for (i, b) in bars.iter_mut().enumerate() {
                    let lo = 35. * (18000f32 / 35.).powf(i as f32 / 32.);
                    let hi = 35. * (18000f32 / 35.).powf((i + 1) as f32 / 32.);
                    let a = (lo * 2048. / rate as f32) as usize;
                    let z = ((hi * 2048. / rate as f32) as usize).max(a + 1).min(1024);
                    let amp = input[a.min(1023)..z]
                        .iter()
                        .map(|v| v.norm() * 2. / 2048.)
                        .fold(0f32, f32::max);
                    *b = ((20. * (amp + 1e-7).log10() + 68.) / 65.).clamp(0., 1.);
                }
                *levels.lock().unwrap() = (bars, Instant::now());
                last = Instant::now();
            }
            let _ = event.wait_for_event(100);
            if last.elapsed() > Duration::from_secs(5) {
                break;
            }
        }
        Ok(())
    })();
    let _ = client.stop_stream();
    result
}
