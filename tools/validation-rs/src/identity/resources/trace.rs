//! Optional synchronization for an external Instruments recorder. All markers
//! and handshakes are outside the measured row and its callback brackets.
use super::{Result, distribution::wall_ns, ensure, evidence, json};
use std::{
    ffi::CString,
    path::{Path, PathBuf},
    thread,
    time::{Duration, Instant},
};

unsafe extern "C" {
    fn notify_register_check(name: *const libc::c_char, token: *mut i32) -> u32;
    fn notify_check(token: i32, changed: *mut i32) -> u32;
    fn notify_cancel(token: i32) -> u32;
}

fn anchors() -> [[u64; 2]; 4] {
    std::array::from_fn(|_| {
        let before = wall_ns();
        // Invalid descriptor deliberately generates an identifiable syscall.
        unsafe { libc::dup(-1) };
        [before, wall_ns()]
    })
}

pub(super) struct Trace {
    path: PathBuf,
    before: [[u64; 2]; 4],
    thread_id: u64,
}

pub(super) fn start(run: &Path, rate: u32, block: usize, activity: &str) -> Result<Option<Trace>> {
    let Some(control) = std::env::var_os("ELECTROBOW_PROBE_TRACE_DIR") else {
        return Ok(None);
    };
    let cell = format!("{rate}-{block}-{activity}");
    let pid = std::process::id();
    let name = CString::new(format!("local.electrobow.probe.{pid}.{cell}"))?;
    let mut token = 0;
    let mut changed = 0;
    let mut tid = 0;
    // Darwin takes caller-owned output pointers and a NUL-terminated name.
    ensure(
        unsafe { libc::pthread_threadid_np(0, &mut tid) } == 0,
        "trace thread id",
    )?;
    ensure(
        unsafe { notify_register_check(name.as_ptr(), &mut token) } == 0,
        "trace registration",
    )?;
    let ready = (|| -> Result<()> {
        ensure(
            unsafe { notify_check(token, &mut changed) } == 0,
            "trace initial check",
        )?;
        evidence::atomic(
            &Path::new(&control).join(format!("{cell}.ready")),
            &json!({"pid":pid,"notify":name.to_str()?}),
        )?;
        let wait = Instant::now();
        loop {
            ensure(
                unsafe { notify_check(token, &mut changed) } == 0,
                "trace notification",
            )?;
            if changed != 0 {
                break;
            }
            ensure(
                wait.elapsed() < Duration::from_secs(90),
                "trace start timeout",
            )?;
            thread::sleep(Duration::from_millis(25));
        }
        Ok(())
    })();
    unsafe { notify_cancel(token) };
    ready?;
    thread::sleep(Duration::from_millis(500));
    Ok(Some(Trace {
        path: run.join(format!("{cell}.anchors.json")),
        thread_id: tid,
        before: anchors(),
    }))
}

impl Trace {
    pub(super) fn finish(self) -> Result<()> {
        let after = anchors();
        evidence::atomic(
            &self.path,
            &json!({"thread_id":self.thread_id,"pid":std::process::id(),"before":self.before,"after":after}),
        )
    }
}
