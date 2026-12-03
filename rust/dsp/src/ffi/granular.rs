//! ABI for the granular processor. Only this boundary turns external pointers
//! into Rust borrows or transfers ownership to and from the native loader.
use crate::granular::{COUNT, Descriptor, Engine, PARAMETERS, Sample};
use std::{ptr, slice};

#[unsafe(no_mangle)]
pub extern "C" fn eb_granular_parameter(index: i32) -> *const Descriptor {
    PARAMETERS.get(index as usize).map_or(ptr::null(), |p| p)
}
#[unsafe(no_mangle)]
pub extern "C" fn eb_sample_create(rate: f64, frames: u64, channels: i32) -> *mut Sample {
    Sample::new(rate, frames, channels).map_or(ptr::null_mut(), |s| Box::into_raw(Box::new(s)))
}
/// # Safety
/// Caller exclusively owns the sample during access and publication.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn eb_sample_channel(sample: *mut Sample, channel: i32) -> *mut f32 {
    unsafe { sample.as_mut() }
        .and_then(|s| s.channel_mut(channel as usize))
        .map_or(ptr::null_mut(), |c| c.as_mut_ptr())
}
/// # Safety
/// Supply null or transfer an exclusively owned sample off the audio thread.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn eb_sample_destroy(sample: *mut Sample) {
    if !sample.is_null() {
        drop(unsafe { Box::from_raw(sample) });
    }
}
#[unsafe(no_mangle)]
pub extern "C" fn eb_granular_create(rate: f64) -> *mut Engine {
    Engine::new(rate).map_or(ptr::null_mut(), |e| Box::into_raw(Box::new(e)))
}
/// # Safety
/// Supply null or an exclusively borrowed engine off the audio thread.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn eb_granular_prepare(engine: *mut Engine, rate: f64) -> i32 {
    i32::from(unsafe { engine.as_mut() }.is_some_and(|e| e.prepare(rate)))
}
/// # Safety
/// Supply null or an exclusively borrowed engine.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn eb_granular_reset(engine: *mut Engine) {
    if let Some(e) = unsafe { engine.as_mut() } {
        e.reset();
    }
}
/// # Safety
/// Transfer exclusive engine ownership off the audio thread once workers have stopped.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn eb_granular_destroy(engine: *mut Engine) {
    if !engine.is_null() {
        drop(unsafe { Box::from_raw(engine) });
    }
}
/// # Safety
/// Serialize engine access. Transfer exclusive sample ownership (or null). The
/// returned allocation belongs to the caller and must be reclaimed off-thread.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn eb_granular_swap_sample(
    engine: *mut Engine,
    slot: i32,
    next: *mut Sample,
) -> *mut Sample {
    let Some(e) = (unsafe { engine.as_mut() }) else {
        return next;
    };
    if !(0..2).contains(&slot) {
        return next;
    }
    let sample = if next.is_null() {
        None
    } else {
        Some(unsafe { Box::from_raw(next) })
    };
    e.swap(slot as usize, sample)
        .map_or(ptr::null_mut(), Box::into_raw)
}
/// # Safety
/// Supply null or an exclusively borrowed engine during preset application.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn eb_granular_clear_freeze(engine: *mut Engine) {
    if let Some(e) = unsafe { engine.as_mut() } {
        e.clear_freeze();
    }
}
/// # Safety
/// Pass a live serialized handle and three writable floats.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn eb_granular_get_freeze(engine: *const Engine, context: *mut f32) -> i32 {
    let Some(e) = (unsafe { engine.as_ref() }) else {
        return 0;
    };
    let Some(c) = e.restored.or(e.frozen) else {
        return 0;
    };
    if context.is_null() {
        return 0;
    }
    unsafe { ptr::copy_nonoverlapping(c.as_ptr(), context, 3) };
    1
}
/// # Safety
/// Pass a live serialized handle and three readable normalized floats.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn eb_granular_set_freeze(engine: *mut Engine, context: *const f32) -> i32 {
    let Some(e) = (unsafe { engine.as_mut() }) else {
        return 0;
    };
    if context.is_null() {
        return 0;
    }
    let ctx = unsafe { context.cast::<[f32; 3]>().read() };
    if ctx.iter().any(|v| !(0.0..=1.0).contains(v)) {
        return 0;
    }
    e.restored = Some(ctx);
    1
}
/// # Safety
/// Supply 25 readable floats and, for nonempty blocks, one or two disjoint
/// channel spans. Arrays and audio cannot alias the engine or its owned sample storage.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn eb_granular_process(
    engine: *mut Engine,
    in_out: *const *mut f32,
    channels: i32,
    frames: i32,
    values: *const f32,
) -> i32 {
    let Some(e) = (unsafe { engine.as_mut() }) else {
        return 0;
    };
    if values.is_null() || frames < 0 || !(1..=2).contains(&channels) {
        return 0;
    }
    let values = unsafe { &*values.cast::<[f32; COUNT]>() };
    if frames == 0 {
        return i32::from(values.iter().all(|v| v.is_finite()));
    }
    if in_out.is_null() {
        return 0;
    }
    let ptrs = unsafe { slice::from_raw_parts(in_out, channels as usize) };
    let len = frames as usize;
    let Some(bytes) = len
        .checked_mul(size_of::<f32>())
        .filter(|n| *n <= isize::MAX as usize)
    else {
        return 0;
    };
    if ptrs
        .iter()
        .any(|p| p.is_null() || !p.is_aligned() || p.addr().checked_add(bytes).is_none())
    {
        return 0;
    }
    if let [a, b] = ptrs
        && a.addr().abs_diff(b.addr()) < bytes
    {
        return 0;
    }
    if !e.controls(values) {
        return 0;
    }
    let left = unsafe { slice::from_raw_parts_mut(ptrs[0], len) };
    if channels == 1 {
        for x in left {
            *x = e.frame([*x, *x], true)[0];
        }
    } else {
        let right = unsafe { slice::from_raw_parts_mut(ptrs[1], len) };
        for (l, r) in left.iter_mut().zip(right) {
            [*l, *r] = e.frame([*l, *r], false);
        }
    }
    1
}
