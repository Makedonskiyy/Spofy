//! Local, bounded diagnostics. No raw tracing fields: they can contain chat,
//! invites, passwords, user paths or endpoints. Only the writer touches disk.
use std::fmt::Write as _;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::mpsc::{self, SyncSender};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const LIMIT: u64 = 2 * 1024 * 1024;
const INTERVAL: Duration = Duration::from_secs(2);
const CAP: usize = 128;
static TX: OnceLock<SyncSender<Event>> = OnceLock::new();
static LOST: AtomicU64 = AtomicU64::new(0);
static LAST_FRAME: AtomicU64 = AtomicU64::new(0);
static LAST_HITCH: AtomicU64 = AtomicU64::new(0);

#[derive(Clone, Copy)]
enum Entry {
    Code(&'static str, Option<u64>),
    Page(crate::menu::SubmenuId),
}
struct Event {
    at: SystemTime,
    entry: Entry,
    source: &'static std::panic::Location<'static>,
}

#[inline]
fn enabled() -> bool {
    TX.get().is_some() && crate::proxy_log_enabled()
}

#[track_caller]
fn emit(entry: Entry) {
    if let Some(tx) = TX.get()
        && crate::proxy_log_enabled()
        && tx
            .try_send(Event {
                at: SystemTime::now(),
                entry,
                source: std::panic::Location::caller(),
            })
            .is_err()
    {
        LOST.fetch_add(1, Relaxed);
    }
}

#[track_caller]
pub(crate) fn value(code: &'static str, n: u64) {
    emit(Entry::Code(code, Some(n)));
}

#[track_caller]
pub(crate) fn event(code: &'static str) {
    emit(Entry::Code(code, None));
}

#[track_caller]
pub(crate) fn page(sub: crate::menu::SubmenuId) {
    emit(Entry::Page(sub));
}

// Keep tracing for embedding applications while mirroring only safe warning IDs.
macro_rules! diagnostic_warn {
    ($id:literal, $($args:tt)*) => {{
        $crate::diagnostics::event($id);
        tracing::warn!($($args)*)
    }};
}
pub(crate) use diagnostic_warn as report_warning;

pub(crate) struct Metric {
    count: AtomicU64,
    sum: AtomicU64,
    peak: AtomicU64,
}
impl Metric {
    const fn new() -> Self {
        Self {
            count: AtomicU64::new(0),
            sum: AtomicU64::new(0),
            peak: AtomicU64::new(0),
        }
    }
    pub(crate) fn add(&self, n: u64) {
        if enabled() {
            self.sum.fetch_add(n, Relaxed);
            self.peak.fetch_max(n, Relaxed);
            self.count.fetch_add(1, Relaxed);
        }
    }
    pub(crate) fn time(&'static self) -> Timer {
        Timer(self, enabled().then(Instant::now))
    }
    fn drain(&self, name: &str, line: &mut String) {
        let n = self.count.swap(0, Relaxed);
        if n != 0 {
            let avg = self.sum.swap(0, Relaxed) / n;
            let peak = self.peak.swap(0, Relaxed);
            let _ = write!(line, " {name}={n}/{avg}/{peak}");
        }
    }
}
pub(crate) struct Timer(&'static Metric, Option<Instant>);
impl Drop for Timer {
    fn drop(&mut self) {
        if let Some(t) = self.1 {
            self.0.add(t.elapsed().as_micros() as u64);
        }
    }
}
macro_rules! metrics {
    ($($m:ident),+) => {
        $(pub(crate) static $m: Metric = Metric::new();)+
        fn drain(line: &mut String) {
            $($m.drain(stringify!($m), line);)+
        }
    };
}
metrics!(
    GAP_MS,
    MENU_WAIT_US,
    MENU_REUSED,
    FENCE_US,
    FENCE_FAILED,
    OVERLAY_US,
    PAGE_US,
    POINTER_US,
    PRESENT_CPU_US,
    UPLOAD_KIB,
    POLL_US,
    TRAINER_US,
    COOP_US,
    NETWORK_US,
    FG_PASS,
    NET_BUSY,
    QUEUE_DROP,
    EXPIRED,
    TX_ERR,
    RX_ERR,
    NATIVE_POINTER,
    FULL_UPLOAD,
    CACHE_HIT
);

/// The proxy recognized an auxiliary Present. This is not an output FPS count.
pub fn note_fg_pass() {
    FG_PASS.add(1);
}

/// Measure CPU wall time blocked on the allocator fence, not GPU rendering time.
pub fn wait_for_allocator(wait: impl FnOnce() -> bool) -> bool {
    let _timer = FENCE_US.time();
    let ready = wait();
    if !ready {
        FENCE_FAILED.add(1);
    }
    ready
}

pub(crate) fn present() {
    if !enabled() {
        return;
    }
    let now = crate::monotonic_ms();
    let prev = LAST_FRAME.swap(now, Relaxed);
    if prev == 0 {
        return;
    }
    let gap = now.saturating_sub(prev);
    GAP_MS.add(gap);
    let last = LAST_HITCH.load(Relaxed);
    if gap >= 65
        && (last == 0 || now.saturating_sub(last) >= 500)
        && LAST_HITCH
            .compare_exchange(last, now, Relaxed, Relaxed)
            .is_ok()
    {
        value("present.gap_ms", gap);
    }
}

fn stamp(time: SystemTime) -> u128 {
    time.duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis()
}

fn append(dir: &Path, text: &str, limit: u64) -> io::Result<()> {
    let path = dir.join("menyoo_diagnostics.log");
    if std::fs::metadata(&path).is_ok_and(|m| m.len() + text.len() as u64 > limit) {
        std::fs::rename(&path, dir.join("menyoo_diagnostics.previous.log"))?;
    }
    std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)?
        .write_all(text.as_bytes())
}

pub(crate) fn start(dir: &Path) {
    if cfg!(test) || TX.get().is_some() || !crate::proxy_log_enabled() {
        return;
    }
    let dir = dir.to_owned();
    let (tx, rx) = mpsc::sync_channel(CAP);
    if std::thread::Builder::new()
        .name("menyoo-diagnostics".into())
        .spawn(move || writer(dir, rx))
        .is_ok()
    {
        let _ = TX.set(tx);
    }
}

#[derive(Clone, Copy)]
struct CpuTimes {
    total: u64,
    idle: u64,
    process: u64,
}

impl CpuTimes {
    fn sample() -> Option<Self> {
        use windows_sys::Win32::{
            Foundation::FILETIME,
            System::Threading::{GetCurrentProcess, GetProcessTimes, GetSystemTimes},
        };
        let [
            mut idle,
            mut kernel,
            mut user,
            mut create,
            mut exit,
            mut pk,
            mut pu,
        ] = [FILETIME::default(); 7];
        // SAFETY: all output pointers refer to separate initialized FILETIMEs.
        unsafe {
            if GetSystemTimes(&mut idle, &mut kernel, &mut user) == 0
                || GetProcessTimes(
                    GetCurrentProcess(),
                    &mut create,
                    &mut exit,
                    &mut pk,
                    &mut pu,
                ) == 0
            {
                return None;
            }
        }
        let ticks = |v: FILETIME| ((v.dwHighDateTime as u64) << 32) | v.dwLowDateTime as u64;
        Some(Self {
            total: ticks(kernel) + ticks(user),
            idle: ticks(idle),
            process: ticks(pk) + ticks(pu),
        })
    }

    fn percentages(self, prev: Self) -> Option<(f64, f64)> {
        let total = self.total.checked_sub(prev.total)?;
        let busy = total.checked_sub(self.idle.checked_sub(prev.idle)?)?;
        let process = self.process.checked_sub(prev.process)?;
        if total == 0 {
            return None;
        }
        let pct = |n: u64| 100.0 * n.min(total) as f64 / total as f64;
        Some((pct(busy), pct(process)))
    }
}

fn host_usage(prev: &mut Option<CpuTimes>, line: &mut String) {
    use windows_sys::Win32::System::{
        ProcessStatus::{K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS},
        Threading::GetCurrentProcess,
    };
    if let Some(now) = CpuTimes::sample()
        && let Some(old) = prev.replace(now)
        && let Some((system, process)) = now.percentages(old)
    {
        let _ = write!(
            line,
            " system_cpu_pct={system:.1} process_cpu_pct={process:.1}"
        );
    }
    let size = std::mem::size_of::<PROCESS_MEMORY_COUNTERS>() as u32;
    let mut mem = PROCESS_MEMORY_COUNTERS {
        cb: size,
        ..Default::default()
    };
    // SAFETY: the pseudo-handle is local, and cb exactly covers mem.
    if unsafe { K32GetProcessMemoryInfo(GetCurrentProcess(), &mut mem, size) } != 0 {
        let _ = write!(
            line,
            " process_working_set_mib={}",
            mem.WorkingSetSize / 1048576
        );
    }
}

fn writer(dir: PathBuf, rx: mpsc::Receiver<Event>) {
    let _ = std::fs::create_dir_all(&dir);
    let mut line = format!(
        "{} start version={} pid={} UTC_unix_ms metrics=count/avg/max\n",
        stamp(SystemTime::now()),
        env!("CARGO_PKG_VERSION"),
        std::process::id()
    );
    let _ = append(&dir, &line, LIMIT);
    line.clear();
    let mut cpu = CpuTimes::sample();
    let mut last = Instant::now();
    loop {
        // Bound both the producer queue and the amount of output per period.
        std::thread::sleep(INTERVAL);
        let elapsed = last.elapsed().as_millis();
        last = Instant::now();
        if !crate::proxy_log_enabled() {
            for _ in rx.try_iter().take(CAP) {}
            line.clear();
            drain(&mut line);
            line.clear();
            cpu = None;
            LAST_FRAME.store(0, Relaxed);
            continue;
        }
        for e in rx.try_iter().take(CAP) {
            let _ = write!(line, "{} ", stamp(e.at));
            match e.entry {
                Entry::Code(id, value) => {
                    let _ = write!(line, "{id}");
                    if let Some(value) = value {
                        let _ = write!(line, " value={value}");
                    }
                }
                Entry::Page(sub) => {
                    let _ = write!(line, "menu.page={sub:?}");
                }
            }
            let file = Path::new(e.source.file()).file_name().unwrap_or_default();
            let _ = writeln!(line, " {}:{}", file.to_string_lossy(), e.source.line());
        }
        let _ = write!(
            line,
            "{} window_ms={elapsed} menu={} dropped_events={}",
            stamp(SystemTime::now()),
            crate::is_open(),
            LOST.swap(0, Relaxed)
        );
        host_usage(&mut cpu, &mut line);
        drain(&mut line);
        #[cfg(feature = "coop")]
        crate::coop::append_diagnostics(&mut line);
        line.push('\n');
        if crate::proxy_log_enabled() {
            let _ = append(&dir, &line, LIMIT);
        }
        line.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cpu_load_uses_system_capacity_and_excludes_idle() {
        let a = CpuTimes {
            total: 100,
            idle: 20,
            process: 30,
        };
        let b = CpuTimes {
            total: 500,
            idle: 60,
            process: 230,
        };
        assert_eq!(b.percentages(a), Some((90.0, 50.0)));
        assert_eq!(a.percentages(a), None);
        assert_eq!(a.percentages(b), None);
    }

    #[test]
    fn bounded_rotation_and_metric_reset() {
        let temp = tempfile::tempdir().unwrap();
        let dir = temp.path();
        for s in ["aaaa", "bb", "ccc", "dddd"] {
            append(dir, s, 4).unwrap();
        }
        assert_eq!(
            std::fs::read_to_string(dir.join("menyoo_diagnostics.log")).unwrap(),
            "dddd"
        );
        assert_eq!(
            std::fs::read_to_string(dir.join("menyoo_diagnostics.previous.log")).unwrap(),
            "ccc"
        );
        let m = Metric::new();
        m.count.store(2, Relaxed);
        m.sum.store(28, Relaxed);
        m.peak.store(20, Relaxed);
        let mut line = String::new();
        m.drain("TEST", &mut line);
        m.drain("TEST", &mut line);
        assert_eq!(line, " TEST=2/14/20");
    }
}
