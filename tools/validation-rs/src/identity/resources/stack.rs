//! Measure the lowest overwritten byte on a caller-owned pthread stack.
//! Both worker entry and OS startup are included. Preparation uses the parent stack.
use super::*;
use std::{ffi::c_void, mem::MaybeUninit};
unsafe extern "C" {
    fn pthread_attr_setstack(
        attr: *mut libc::pthread_attr_t,
        address: *mut c_void,
        bytes: usize,
    ) -> i32;
}
struct Work<'a> {
    state: &'a mut Stereo,
    frames: &'a [Host],
    passed: bool,
}
extern "C" fn worker(arg: *mut c_void) -> *mut c_void {
    // SAFETY: one exclusively borrowed Work lives through pthread_join below.
    let w = unsafe { &mut *arg.cast::<Work>() };
    w.passed = true;
    for (t, h) in w.frames.iter().enumerate() {
        if t == 6100 {
            w.state.lanes[0].monitor.phase = f64::INFINITY;
        }
        if black_box(w.state.tick(h)).is_err() {
            w.passed = false;
            break;
        }
    }
    std::ptr::null_mut()
}
pub(crate) fn watermark<F: FnMut() + Send>(mut task: F) -> Result<usize> {
    extern "C" fn invoke<F: FnMut()>(raw: *mut c_void) -> *mut c_void {
        // The caller keeps the task alive and waits for this worker to finish.
        unsafe { (&mut *raw.cast::<F>())() };
        std::ptr::null_mut()
    }
    const BYTES: usize = 1024 * 1024;
    let page = unsafe { libc::sysconf(libc::_SC_PAGESIZE) };
    ensure(page > 0, "stack page size")?;
    let layout = Layout::from_size_align(BYTES, page as usize)?;
    // SAFETY: page-aligned writable allocation meets the platform stack size.
    // The parent neither inspects nor frees it until the worker has joined.
    unsafe {
        let ptr = std::alloc::alloc(layout);
        ensure(!ptr.is_null(), "stack allocation")?;
        std::ptr::write_bytes(ptr, 0xa5, BYTES);
        let mut attr = MaybeUninit::uninit();
        let init = libc::pthread_attr_init(attr.as_mut_ptr());
        if init != 0 {
            std::alloc::dealloc(ptr, layout);
            return Err("pthread stack attributes".into());
        }
        let mut attr = attr.assume_init();
        let mut thread = MaybeUninit::uninit();
        let set = pthread_attr_setstack(&mut attr, ptr.cast(), BYTES);
        let create = if set == 0 {
            libc::pthread_create(
                thread.as_mut_ptr(),
                &attr,
                invoke::<F>,
                (&mut task as *mut F).cast(),
            )
        } else {
            set
        };
        libc::pthread_attr_destroy(&mut attr);
        if create != 0 {
            std::alloc::dealloc(ptr, layout);
            return Err(format!("pthread custom stack {create}").into());
        }
        // A join error would leave borrowed storage accessible to the worker.
        if libc::pthread_join(thread.assume_init(), std::ptr::null_mut()) != 0 {
            std::process::abort();
        }
        let bytes = std::slice::from_raw_parts(ptr, BYTES);
        let used = BYTES - bytes.iter().position(|&x| x != 0xa5).unwrap_or(BYTES);
        std::alloc::dealloc(ptr, layout);

        Ok(used)
    }
}
fn used(work: &mut Work) -> Result<usize> {
    let observed = watermark(|| {
        worker((work as *mut Work).cast());
    })?;
    ensure(work.passed, "stack workload")?;
    Ok(observed)
}
pub(super) fn scan(input: &[Host]) -> Result<Value> {
    let mut state = Stereo::prepare(48000.).unwrap();
    let baseline = used(&mut Work {
        state: &mut state,
        frames: &[],
        passed: false,
    })?;
    let observed = used(&mut Work {
        state: &mut state,
        frames: input,
        passed: false,
    })?;
    ensure(observed >= baseline, "stack watermark")?;
    Ok(
        json!({"empty_worker_bytes":baseline,"worker_with_stereo_tick_bytes":observed,"observed_extra_bytes":observed-baseline}),
    )
}
