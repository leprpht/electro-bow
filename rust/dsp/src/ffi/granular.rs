//! ABI for the granular processor. Only this boundary turns external pointers
//! into Rust borrows or transfers ownership to and from the native loader.
use crate::granular::{COUNT, Descriptor, Engine, PARAMETERS, Sample};
use std::{ptr, slice};

/// Returns a pointer to a static descriptor for a zero-based control index, or null.
#[unsafe(no_mangle)]
pub extern "C" fn eb_granular_parameter(index: i32) -> *const Descriptor {
    PARAMETERS.get(index as usize).map_or(ptr::null(), |p| p)
}
/// Allocates zeroed planar storage at the source sample rate, in Hz.
/// The caller owns the returned handle until publication or destruction.
/// Invalid dimensions and allocation failure return null.
#[unsafe(no_mangle)]
pub extern "C" fn eb_sample_create(rate: f64, frames: u64, channels: i32) -> *mut Sample {
    Sample::new(rate, frames, channels).map_or(ptr::null_mut(), |s| Box::into_raw(Box::new(s)))
}
/// Borrows the writable audio frames of one zero-based channel for decoding.
/// Returns null for a null sample or an invalid channel.
///
/// # Safety
/// A non-null sample must be live and exclusively owned by the caller. Distinct planes can be filled concurrently by the decoder.
/// Finish decoding before publishing or destroying the sample.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn eb_sample_channel(sample: *mut Sample, channel: i32) -> *mut f32 {
    unsafe { sample.as_mut() }
        .and_then(|s| s.channel_ptr(channel as usize))
        .unwrap_or(ptr::null_mut())
}
/// # Safety
/// Supply null or transfer an exclusively owned sample off the audio thread.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn eb_sample_destroy(sample: *mut Sample) {
    if !sample.is_null() {
        drop(unsafe { Box::from_raw(sample) });
    }
}
/// Creates an engine at the host sample rate, in Hz, or returns null for an
/// unsupported rate. Call off the audio thread to initialize the filter tables.
#[unsafe(no_mangle)]
pub extern "C" fn eb_granular_create(rate: f64) -> *mut Engine {
    Engine::new(rate).map_or(ptr::null_mut(), |e| Box::into_raw(Box::new(e)))
}
/// Sets the host sample rate and resets stream history while keeping loaded
/// samples. Returns 1 on success and 0 for a null engine or unsupported rate.
///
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
/// Replaces a zero-based slot's source. A null `next` clears the slot.
/// Returns the previous source, or returns `next` if the engine or slot is invalid.
///
/// # Safety
/// Serialize access to a non-null live engine. A non-null `next` must be a live
/// sample handle exclusively owned by the caller, with all decoder access finished.
/// Any returned allocation belongs to the caller for off-thread reclamation.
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
/// Copies the pending or active Freeze context as intensity, slot A position,
/// and slot B position. Returns 1 if it writes a context and 0 otherwise.
///
/// # Safety
/// Pass a live serialized handle and three writable floats disjoint from the engine.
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
/// Stages a saved context for the next control tick. All three values must be
/// in 0..=1. The global Freeze parameter determines whether the context takes
/// effect. Returns 1 if accepted.
///
/// # Safety
/// Pass a live serialized handle and three readable floats disjoint from the engine.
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
/// Adds the granular layers in place to mono or stereo audio. Pass the control
/// values in descriptor order and in their physical units. Returns 1 on success.
/// With zero frames, finite controls are validated without advancing the engine.
///
/// # Safety
/// Serialize access to a live, non-null engine. Supply 25 readable floats and,
/// for nonempty blocks, a readable array of `channels` pointers. Each pointer
/// must address `frames` initialized, writable floats. The channel spans must
/// be disjoint from each other, the control array, and the pointer array.
/// All caller buffers must be disjoint from the engine and its owned samples.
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

/// Returns the normalized center of the most recently launched grain, or -1.
///
/// # Safety
/// Query a live serialized engine from the processing thread.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn eb_granular_read_center(engine: *const Engine, slot: i32) -> f32 {
    unsafe { engine.as_ref() }
        .and_then(|e| e.layers.get(slot as usize))
        .and_then(|layer| layer.read_center)
        .unwrap_or(-1.)
}
