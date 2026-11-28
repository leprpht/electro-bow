//! Measure the prepared stereo transaction outside the host/plugin graph.
use crate::{Result, ensure, evidence};
use electrobow_dsp::i1_replay::{
    Controller, Host, Receipt, Stereo, Update,
    capture::Gesture,
    projection::{Support, Token},
};
use serde_json::{Value, json};
use std::{
    alloc::{GlobalAlloc, Layout, System},
    cell::Cell,
    hint::black_box,
    path::Path,
    time::{Duration, Instant},
};

#[cfg(unix)]
mod stack;
struct Measured;
thread_local! {static COUNTERS:Cell<Option<[usize;5]>>=const {Cell::new(None)};}
#[cfg(target_os = "macos")]
unsafe extern "C" {
    fn malloc_size(ptr: *const u8) -> usize;
    fn pthread_set_qos_class_self_np(class: u32, priority: i32) -> i32;
    fn pthread_cpu_number_np(out: *mut usize) -> i32;
}
fn record(i: usize, size: usize, ptr: *mut u8) {
    let _ = COUNTERS.try_with(|cell| {
        if let Some(mut v) = cell.get() {
            v[i] += 1;
            if i == 0 {
                v[3] += size;
                #[cfg(target_os = "macos")]
                if !ptr.is_null() {
                    // SAFETY: System has just returned a live allocation on Darwin.
                    v[4] += unsafe { malloc_size(ptr) };
                }
            }
            cell.set(Some(v));
        }
    });
}
// SAFETY: forward every call to System with its original pointer and layout.
// The counters use scalar thread-local storage and never allocate.
unsafe impl GlobalAlloc for Measured {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        let p = unsafe { System.alloc(l) };
        record(0, l.size(), p);
        p
    }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 {
        let p = unsafe { System.realloc(p, l, n) };
        record(1, n, p);
        p
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        record(2, 0, p);
        unsafe { System.dealloc(p, l) }
    }
}
#[global_allocator]
static ALLOC: Measured = Measured;
fn measure<T>(f: impl FnOnce() -> T) -> (T, [usize; 5]) {
    COUNTERS.set(Some([0; 5]));
    let value = f();
    let counts = COUNTERS.replace(None).unwrap();
    (value, counts)
}
fn frame(t: u64, origin: u64, generation: u64, fs: f64, hop: u64) -> Host {
    let age = t - origin;
    let signal = (std::f64::consts::TAU * 196. * age as f64 / fs).cos();
    let owner = Token {
        generation,
        serial: 1,
    };
    let mut f = Controller {
        hz: 196.,
        speed: 0.1,
        force: 1.8 * 0.1 / 1.65,
        depth: 0.5 + 0.4 * signal,
        signed_gain: 1.,
        energy: if age < 2 * hop { 0. } else { 0.75 },
        observed: true,
        ..Default::default()
    };
    f.events.generation = generation;
    if age == 0 {
        f.events.gesture = Gesture::Pick(owner);
    }
    if (age + 1).is_multiple_of(hop) {
        f.identity_stamp = Some((generation, t));
        f.support = Some(Support {
            owner,
            tick: t,
            hz: 196.,
            quality: 0.95,
            amplitude: 0.1,
            floor: 0.00032,
            movement: 0.5,
            compatible: true,
            supported: true,
        });
    }
    if age + 1 == 2 * hop {
        f.events.confirm = Some((owner, t));
        f.events.launch = Some((owner, 1));
        f.receipt = Update::Grant(Receipt {
            generation,
            epoch: 1,
            rate: fs,
            issued: t,
            through: u64::MAX,
            ranges: [[65., 1320.], [0., 0.16], [0., 1.], [0., 1.]],
        });
    }
    let mut host = Host {
        lanes: [f; 2],
        pre_swell_pairs: [[0.; 2]; 2],
        pre_swell: [0.15 * signal + 0.04 * (2. * signal * signal - 1.); 2],
        direct: [0.25, -0.125],
        character: 0.8,
        reset: t == origin && t > 0,
    };
    host.lanes[1].signed_gain = -1.4;
    host
}
pub fn memory() -> Result<Value> {
    let mut rows = Vec::new();
    let mut rates = vec![32000., 32008.333333333336, 192000.];
    for r in (40000..=192000).step_by(8000) {
        rates.extend([f64::from(r).next_down(), f64::from(r)]);
    }
    for fs in rates {
        let (stream, prep) =
            measure(|| electrobow_dsp::i1_replay::stream::Stream::prepare(fs, 8192).unwrap());
        let state = &stream.stereo;
        let scratch = stream.scratch_bytes();
        let physical = 4 * ((fs / 65.).ceil() as usize + 4) * size_of::<f64>();
        let analysis_heap = state.prepared.i1.bytes()
            + state.prepared.a1.bytes()
            + state
                .lanes
                .iter()
                .map(|l| l.capture.heap_bytes())
                .sum::<usize>();
        ensure(
            analysis_heap + physical + scratch.iter().sum::<usize>() == prep[3]
                && prep[1..3] == [0, 0],
            "allocation inventory",
        )?;
        let inline = size_of_val(&stream);
        let analysis = inline + analysis_heap;
        let total = inline + prep[3];
        ensure(
            analysis <= 65536 && total <= 838860,
            "actual memory ceilings",
        )?;
        rows.push(json!({"rate":fs,"stream_bytes":inline,"stream_alignment":align_of::<Stereo>(),"physical_ring_bytes":physical,"analysis_heap":analysis_heap,
            "analysis_including_descriptors":analysis,"total":total,"prepare_alloc_realloc_free":&prep[..3],"allocated_bytes":prep[3],
            "allocator_usable_bytes":cfg!(target_os="macos").then_some(prep[4]),"band_raw_host_allocated_bytes":scratch}));
    }
    let mut s = Stereo::prepare(48000.).unwrap();
    let count = 20000;
    let mut input = Vec::new();
    for t in 0..count {
        input.push(frame(
            t,
            if t >= 11000 { 11000 } else { 0 },
            u64::from(t >= 11000),
            48000.,
            240,
        ));
    }
    let mut expected = vec![[0.; 2]; count as usize];
    let mut result = expected.clone();
    let mut operations = [0; 3];
    let execute = |s: &mut Stereo,
                   frames: &[Host],
                   out: &mut [[f32; 2]],
                   ops: &mut [usize; 3]|
     -> Result<()> {
        let (done, c) = measure(|| s.process(frames, out));
        done.map_err(|e| format!("measured process {e}"))?;
        for i in 0..3 {
            ops[i] += c[i];
        }
        Ok(())
    };
    for t in 0..count as usize {
        if t == 6100 {
            s.lanes[0].monitor.phase = f64::INFINITY;
        }
        execute(&mut s, &input[t..=t], &mut expected[t..=t], &mut operations)?;
    }
    for parts in [
        &[0, 17, 64, 127, 1, 256, 1024, 4097, 8193][..],
        &[8193],
        &[64],
    ] {
        let mut other = Stereo::prepare(48000.).unwrap();
        let mut t = 0;
        for n in parts.iter().cycle() {
            if t == 6100 {
                other.lanes[0].monitor.phase = f64::INFINITY;
            }
            let limit = if t < 6100 { 6100 } else { input.len() };
            let end = (t + n).min(limit);
            execute(
                &mut other,
                &input[t..end],
                &mut result[t..end],
                &mut operations,
            )?;
            if let Some(off) = expected[t..end]
                .iter()
                .zip(&result[t..end])
                .position(|(a, b)| a.map(f32::to_bits) != b.map(f32::to_bits))
            {
                return Err(format!("partition word at {}", t + off).into());
            }
            t = end;
            if t == input.len() {
                break;
            }
        }
        ensure(
            other.lanes[0].invalidations == 1
                && other.lanes[1].invalidations == 0
                && other.clock.tick == count,
            "partition fault ownership",
        )?;
    }
    // Exercise all sixteen prepared planar buffers, including a reset within
    // an oversized host partition, with the same sample-timestamped controls.
    let src: Vec<f32> = input.iter().map(|h| h.pre_swell[0] as f32).collect();
    let mut reference = [vec![0.; src.len()], vec![0.; src.len()]];
    for length in [1, 17, 64, 8193] {
        let mut stream = electrobow_dsp::i1_replay::stream::Stream::prepare(48000., 64).unwrap();
        let mut dest = [vec![0.; src.len()], vec![0.; src.len()]];
        for start in (0..src.len()).step_by(length) {
            let end = (start + length).min(src.len());
            let (done, c) = measure(|| {
                let [l, r] = &mut dest;
                stream.process(
                    &input[start..end],
                    [&src[start..end]; 2],
                    [&mut l[start..end], &mut r[start..end]],
                    50.,
                )
            });
            done.map_err(|v| format!("planar process site {v}"))?;
            for i in 0..3 {
                operations[i] += c[i];
            }
        }
        if length == 1 {
            reference = dest;
        } else {
            ensure(dest == reference, "planar partition output")?;
        }
    }
    #[cfg(unix)]
    let stack = stack::scan(&input)?;
    #[cfg(not(unix))]
    let stack = Value::Null;
    ensure(operations == [0; 3], "live heap operations")?;
    Ok(
        json!({"inventory":rows,"live_alloc_realloc_free":operations,"stack_high_water":stack,"partition_samples":count,"fault":6100,"reset":11000}),
    )
}

#[cfg(target_os = "macos")]
fn cpu() -> Option<usize> {
    let mut n = 0;
    // SAFETY: Darwin writes one CPU identifier to the supplied live word.
    (unsafe { pthread_cpu_number_np(&mut n) } == 0).then_some(n)
}
#[cfg(not(target_os = "macos"))]
fn cpu() -> Option<usize> {
    None
}

mod matrix;
pub fn timing(dir: &Path) -> Result<Value> {
    matrix::run(dir)
}
pub fn denormal(dir: &Path) -> Result<Value> {
    let mut records = Vec::new();
    #[cfg(target_arch = "aarch64")]
    let fpcr = {
        let value: u64;
        // SAFETY: MRS reads this thread's floating-point control register.
        unsafe {
            std::arch::asm!("mrs {v}, fpcr",v=out(reg)value,options(nomem,nostack,preserves_flags))
        };
        Some(value)
    };
    #[cfg(not(target_arch = "aarch64"))]
    let fpcr: Option<u64> = None;
    for seed in [0., f64::MIN_POSITIVE * 0.25] {
        let mut s = Stereo::prepare(48000.).unwrap();
        let mut times = Vec::new();
        let mut seen = [false; 2];
        let mut actual = 0u64;
        for _ in 0..9 {
            let start = Instant::now();
            for t in 0..240000 {
                if t % 128 == 0 {
                    for lane in &mut s.lanes {
                        lane.seed_electrical_tail(black_box(seed));
                    }
                }
                let q = s.passive_tick().map_err(|v| format!("tail site {v}"))?;
                actual += u64::from(q[0].is_subnormal());
                if t % 128 == 8 {
                    for (v, has) in seen.iter_mut().zip(s.subnormal_histories()) {
                        *v |= has;
                    }
                }
                if seed == 0. {
                    ensure(q == [0.; 2], "exact silent wet")?;
                }
                black_box(q);
            }
            times.push(start.elapsed().as_nanos() as u64);
        }
        ensure(
            (actual > 0) == (seed != 0.) && seen == [seed != 0.; 2],
            "actual nonzero subnormal histories",
        )?;
        let mut sorted = times.clone();
        sorted.sort_unstable();
        records.push(json!({"seed_bits":seed.to_bits(),"subnormal_output_ticks":actual,"histories":seen,"batch_ns":times,"median_ns":sorted[4]}));
    }
    let ratio =
        records[1]["median_ns"].as_f64().unwrap() / records[0]["median_ns"].as_f64().unwrap();
    let result = json!({"batches":records,"median_ratio":ratio,"aarch64_fpcr":fpcr,"frames_per_batch":240000});
    evidence::atomic(&dir.join("denormal.json"), &result)?;
    ensure(ratio <= 2., "active subnormal median ratio")?;
    Ok(result)
}

pub fn stress(dir: &Path) -> Result<Value> {
    let fs = 48000.;
    let mut s = Stereo::prepare(fs).unwrap();
    let hop = 240;
    let mut input = vec![Host::default(); 8193];
    let mut output = vec![[0.; 2]; 8193];
    let mut physical = [0u64; 2];
    let mut max_ns = 0;
    let mut misses = 0;
    let mut blocks = 0;
    let mut heap = [0; 3];
    let mut generation = 0;
    let mut origin = 0;
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(600) {
        let len = [64, 127, 17, 1, 8193][blocks % 5];
        for (i, h) in input[..len].iter_mut().enumerate() {
            let t = s.clock.tick + i as u64;
            if t - origin == 24000 {
                origin = t;
                generation += 1;
            }
            *h = frame(t, origin, generation, fs, hop);
            let age = t - origin;
            for (j, f) in h.lanes.iter_mut().enumerate() {
                let token = Token {
                    generation,
                    serial: 2,
                };
                if age >= 12000 {
                    f.hz = 196. * (1. + 0.00001 * ((age - 12000) % 2400) as f64);
                    if let Some(stamp) = &mut f.support {
                        stamp.owner = token;
                    }
                }
                match age {
                    6000 => f.events.gesture = Gesture::Hold,
                    8400 => f.events.gesture = Gesture::Compatible,
                    12000 => f.events.gesture = Gesture::Change(token),
                    12479 => {
                        f.energy = 0.;
                        f.events.dispose = Some(1);
                        f.events.confirm = Some((token, t));
                        f.events.launch = Some((token, 2));
                    }
                    15000..16000 => f.force = 0.,
                    18000 if j == generation as usize % 2 => f.signed_gain = f64::INFINITY,
                    _ => {}
                }
            }
        }
        let mark = Instant::now();
        let (res, counts) = measure(|| s.process(&input[..len], &mut output[..len]));
        let ns = mark.elapsed().as_nanos();
        for i in 0..3 {
            heap[i] += counts[i];
        }
        res.map_err(|v| format!("stress host {} site {v}", s.clock.tick))?;
        max_ns = max_ns.max(ns);
        misses += usize::from(ns as f64 >= len as f64 * 1e9 / fs);
        for (j, l) in s.lanes.iter().enumerate() {
            physical[j] = l.physical;
        }
        blocks += 1;
    }
    let result = json!({"seconds":start.elapsed().as_secs_f64(),"samples":s.clock.tick,"blocks":blocks,"rate":fs,"max_ns":max_ns,"misses":misses,
        "resets":generation,"physical":physical,"faults":s.lanes.each_ref().map(|l|l.invalidations),"heap":heap});
    evidence::atomic(&dir.join("stress.json"), &result)?;
    ensure(
        heap == [0; 3] && s.lanes.iter().all(|l| l.invalidations >= 10),
        "stress event and heap coverage",
    )?;
    ensure(misses == 0, "stress deadline misses")?;
    Ok(result)
}
