//! How much energy the app uses, measured by macOS and not guessed.
//!
//! - CPU: macOS counts the energy of every process. We add up ours and the cleanup
//!   server it starts.
//! - GPU: the chip has one energy counter for the whole GPU. We count it only while
//!   Wispr Blow is working (transcribing, cleaning up, summarising), so another app using
//!   the GPU at the same moment can add a little.
//!
//! The screen, the rest of the Mac and idle time of other apps are not included.

use std::collections::{HashMap, HashSet};
use std::ffi::{CString, c_char, c_int, c_void};
use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use core_foundation::array::{CFArrayGetCount, CFArrayGetValueAtIndex, CFArrayRef};
use core_foundation::base::{CFRelease, CFTypeRef, TCFType};
use core_foundation::dictionary::{CFDictionaryGetValue, CFDictionaryRef};
use core_foundation::string::{CFString, CFStringRef};
use serde::{Deserialize, Serialize};

unsafe extern "C" {
    fn dlopen(path: *const c_char, mode: c_int) -> *mut c_void;
    fn dlsym(handle: *mut c_void, name: *const c_char) -> *mut c_void;
    fn proc_pid_rusage(pid: c_int, flavor: c_int, buffer: *mut c_void) -> c_int;
}

/// One hour of use, in joules.
#[derive(Serialize, Deserialize, Clone, Default)]
pub struct Entry {
    /// Start of the hour, in milliseconds since 1970.
    pub hour: u64,
    pub cpu: f64,
    pub gpu: f64,
    /// Memory samples taken this hour: their sum (bytes), count and the biggest.
    #[serde(default)]
    pub mem_sum: f64,
    #[serde(default)]
    pub mem_n: u32,
    #[serde(default)]
    pub mem_peak: f64,
}

#[derive(Default)]
struct Pending {
    cpu: f64,
    gpu: f64,
    mem_sum: f64,
    mem_n: u32,
    mem_peak: f64,
}

static FILE: OnceLock<PathBuf> = OnceLock::new();
static PENDING: Mutex<Pending> = Mutex::new(Pending { cpu: 0.0, gpu: 0.0, mem_sum: 0.0, mem_n: 0, mem_peak: 0.0 });
static WORKING: AtomicU32 = AtomicU32::new(0);
static LAST_WORK_MS: AtomicU64 = AtomicU64::new(0);

fn now_ms() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64)
}

/// Held while the app does heavy work, so the GPU energy in that time counts as ours.
pub struct Working;

pub fn working() -> Working {
    WORKING.fetch_add(1, Ordering::Relaxed);
    LAST_WORK_MS.store(now_ms(), Ordering::Relaxed);
    Working
}

impl Drop for Working {
    fn drop(&mut self) {
        WORKING.fetch_sub(1, Ordering::Relaxed);
        LAST_WORK_MS.store(now_ms(), Ordering::Relaxed);
    }
}

// ---- GPU: the chip's own energy counter (IOReport, no admin rights needed) ----

type CreateSamples = unsafe extern "C" fn(*mut c_void, *mut c_void, CFTypeRef) -> CFDictionaryRef;
type CreateDelta = unsafe extern "C" fn(CFDictionaryRef, CFDictionaryRef, CFTypeRef) -> CFDictionaryRef;
type ChannelText = unsafe extern "C" fn(CFDictionaryRef) -> CFStringRef;
type ChannelValue = unsafe extern "C" fn(CFDictionaryRef, c_int) -> i64;

struct Gpu {
    subscription: *mut c_void,
    channels: *mut c_void,
    samples: CreateSamples,
    delta: CreateDelta,
    name: ChannelText,
    unit: ChannelText,
    value: ChannelValue,
    previous: CFDictionaryRef,
}

// Only the sampler thread uses it.
unsafe impl Send for Gpu {}

impl Gpu {
    fn open() -> Option<Gpu> {
        unsafe {
            let lib = dlopen(c"/usr/lib/libIOReport.dylib".as_ptr(), 2);
            if lib.is_null() {
                return None;
            }
            let find = |name: &str| {
                let name = CString::new(name).ok()?;
                let f = dlsym(lib, name.as_ptr());
                (!f.is_null()).then_some(f)
            };
            let copy: unsafe extern "C" fn(CFStringRef, CFStringRef, u64, u64, u64) -> *mut c_void =
                std::mem::transmute(find("IOReportCopyChannelsInGroup")?);
            let create: unsafe extern "C" fn(*mut c_void, *mut c_void, *mut *mut c_void, u64, CFTypeRef) -> *mut c_void =
                std::mem::transmute(find("IOReportCreateSubscription")?);
            let samples: CreateSamples = std::mem::transmute(find("IOReportCreateSamples")?);
            let group = CFString::new("Energy Model");
            let wanted = copy(group.as_concrete_TypeRef(), std::ptr::null(), 0, 0, 0);
            if wanted.is_null() {
                return None;
            }
            let mut channels: *mut c_void = std::ptr::null_mut();
            let subscription = create(std::ptr::null_mut(), wanted, &mut channels, 0, std::ptr::null());
            if subscription.is_null() || channels.is_null() {
                return None;
            }
            let previous = samples(subscription, channels, std::ptr::null());
            if previous.is_null() {
                return None;
            }
            Some(Gpu {
                subscription,
                channels,
                samples,
                delta: std::mem::transmute(find("IOReportCreateSamplesDelta")?),
                name: std::mem::transmute(find("IOReportChannelGetChannelName")?),
                unit: std::mem::transmute(find("IOReportChannelGetUnitLabel")?),
                value: std::mem::transmute(find("IOReportSimpleGetIntegerValue")?),
                previous,
            })
        }
    }

    /// Joules the GPU used since the last call.
    fn joules(&mut self) -> f64 {
        unsafe {
            let now = (self.samples)(self.subscription, self.channels, std::ptr::null());
            if now.is_null() {
                return 0.0;
            }
            let delta = (self.delta)(self.previous, now, std::ptr::null());
            CFRelease(self.previous as CFTypeRef);
            self.previous = now;
            if delta.is_null() {
                return 0.0;
            }
            let mut total = 0.0;
            let key = CFString::new("IOReportChannels");
            let list = CFDictionaryGetValue(delta, key.as_concrete_TypeRef() as *const c_void) as CFArrayRef;
            if !list.is_null() {
                for i in 0..CFArrayGetCount(list) {
                    let item = CFArrayGetValueAtIndex(list, i) as CFDictionaryRef;
                    let text = |f: ChannelText| {
                        let s = f(item);
                        if s.is_null() { String::new() } else { CFString::wrap_under_get_rule(s).to_string() }
                    };
                    if text(self.name) == "GPU Energy" {
                        total += (self.value)(item, 0) as f64 * unit_to_joules(&text(self.unit));
                    }
                }
            }
            CFRelease(delta as CFTypeRef);
            total
        }
    }
}

fn unit_to_joules(unit: &str) -> f64 {
    match unit {
        "nJ" => 1e-9,
        "uJ" => 1e-6,
        "mJ" => 1e-3,
        _ => 1.0,
    }
}

// ---- CPU: macOS's energy counter for each process ----

/// What macOS knows about one process, from `rusage_info_v6`.
struct Usage {
    /// Nanojoules used since the process started.
    nanojoules: u64,
    /// Memory held in RAM, in bytes. Model files that are mapped count here.
    resident: u64,
}

fn process_usage(pid: i32) -> Option<Usage> {
    let mut buffer = [0u8; 512];
    if unsafe { proc_pid_rusage(pid, 6, buffer.as_mut_ptr().cast()) } != 0 {
        return None;
    }
    let field = |at: usize| u64::from_ne_bytes(buffer[at..at + 8].try_into().unwrap());
    Some(Usage { resident: field(64), nanojoules: field(336) })
}

fn process_nanojoules(pid: i32) -> Option<u64> {
    process_usage(pid).map(|u| u.nanojoules)
}

fn ps_output() -> String {
    Command::new("/bin/ps")
        .args(["-axo", "pid=,ppid="])
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
        .unwrap_or_default()
}

/// Bytes of RAM the app and its helpers hold right now.
fn memory_now() -> u64 {
    let pids = family(&ps_output(), std::process::id() as i32);
    pids.into_iter().filter_map(process_usage).map(|u| u.resident).sum()
}

/// This process and everything it started, such as the cleanup server.
fn family(ps_output: &str, root: i32) -> HashSet<i32> {
    let mut children: HashMap<i32, Vec<i32>> = HashMap::new();
    for line in ps_output.lines() {
        let mut parts = line.split_whitespace().filter_map(|p| p.parse::<i32>().ok());
        if let (Some(pid), Some(parent)) = (parts.next(), parts.next()) {
            children.entry(parent).or_default().push(pid);
        }
    }
    let mut found = HashSet::from([root]);
    let mut queue = vec![root];
    while let Some(pid) = queue.pop() {
        for &child in children.get(&pid).into_iter().flatten() {
            if found.insert(child) {
                queue.push(child);
            }
        }
    }
    found
}

#[derive(Default)]
struct Cpu {
    last: HashMap<i32, u64>,
}

impl Cpu {
    /// Joules used by the app and its helpers since the last call.
    fn joules(&mut self) -> f64 {
        let pids = family(&ps_output(), std::process::id() as i32);
        let mut total = 0u64;
        let mut seen = HashMap::new();
        for pid in pids {
            let Some(now) = process_nanojoules(pid) else { continue };
            // A process we have not seen has used everything since it started.
            let before = self.last.get(&pid).copied().unwrap_or(0);
            total += now.saturating_sub(before);
            seen.insert(pid, now);
        }
        self.last = seen;
        total as f64 / 1e9
    }
}

// ---- The battery, to give the numbers a size ----

/// What this Mac's battery holds today, in watt-hours. None on a Mac without a battery.
pub fn battery_wh() -> Option<f64> {
    let out = Command::new("/usr/sbin/ioreg").args(["-rn", "AppleSmartBattery"]).output().ok()?;
    battery_from(&String::from_utf8_lossy(&out.stdout))
}

fn battery_from(ioreg: &str) -> Option<f64> {
    let number_after = |key: &str| -> Option<f64> {
        let rest = &ioreg[ioreg.find(key)? + key.len()..];
        let rest = rest.trim_start_matches([' ', '=']);
        let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
        digits.parse().ok()
    };
    let milliamp_hours = number_after("\"NominalChargeCapacity\"")?;
    let millivolts = number_after("\"Voltage\"")?;
    let wh = milliamp_hours * millivolts / 1e6;
    (wh > 5.0).then_some(wh)
}

// ---- Memory and disk, for the Insights page ----

#[derive(Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Footprint {
    ram_now: u64,
    ram_average: u64,
    ram_peak: u64,
    app_bytes: u64,
    models_bytes: u64,
    data_bytes: u64,
}

fn folder_size(path: &std::path::Path) -> u64 {
    let Ok(entries) = std::fs::read_dir(path) else { return 0 };
    entries
        .flatten()
        .map(|e| match e.metadata() {
            Ok(m) if m.is_dir() => folder_size(&e.path()),
            Ok(m) => m.len(),
            Err(_) => 0,
        })
        .sum()
}

pub fn footprint() -> Footprint {
    let entries = entries();
    let (sum, count) = entries.iter().fold((0.0, 0u64), |(s, n), e| (s + e.mem_sum, n + e.mem_n as u64));
    let data = FILE.get().and_then(|f| f.parent().map(|p| p.to_path_buf()));
    let models = data.as_ref().map_or(0, |d| folder_size(&d.join("models")));
    let all_data = data.as_ref().map_or(0, |d| folder_size(d));
    // .../Wispr Blow.app/Contents/MacOS/app
    let app = std::env::current_exe().ok().and_then(|exe| exe.ancestors().nth(3).map(|p| folder_size(p))).unwrap_or(0);
    Footprint {
        ram_now: memory_now(),
        ram_average: if count > 0 { (sum / count as f64) as u64 } else { 0 },
        ram_peak: entries.iter().map(|e| e.mem_peak).fold(0.0, f64::max) as u64,
        app_bytes: app,
        models_bytes: models,
        data_bytes: all_data.saturating_sub(models),
    }
}

// ---- Keeping the numbers ----

fn read(file: &PathBuf) -> Vec<Entry> {
    std::fs::read_to_string(file).ok().and_then(|json| serde_json::from_str(&json).ok()).unwrap_or_default()
}

/// Adds what was counted since the last save to the current hour.
pub fn flush() {
    let Some(file) = FILE.get() else { return };
    let now = std::mem::take(&mut *PENDING.lock().unwrap());
    if now.cpu == 0.0 && now.gpu == 0.0 && now.mem_n == 0 {
        return;
    }
    let hour = now_ms() / 3_600_000 * 3_600_000;
    let mut entries = read(file);
    match entries.last_mut() {
        Some(last) if last.hour == hour => {
            last.cpu += now.cpu;
            last.gpu += now.gpu;
            last.mem_sum += now.mem_sum;
            last.mem_n += now.mem_n;
            last.mem_peak = last.mem_peak.max(now.mem_peak);
        }
        _ => entries.push(Entry {
            hour,
            cpu: now.cpu,
            gpu: now.gpu,
            mem_sum: now.mem_sum,
            mem_n: now.mem_n,
            mem_peak: now.mem_peak,
        }),
    }
    if let Ok(json) = serde_json::to_string(&entries) {
        let _ = std::fs::write(file, json);
    }
}

pub fn clear() {
    *PENDING.lock().unwrap() = Pending::default();
    if let Some(file) = FILE.get() {
        let _ = std::fs::remove_file(file);
    }
}

pub fn entries() -> Vec<Entry> {
    flush();
    FILE.get().map(read).unwrap_or_default()
}

/// The counters, and what they have added up to since the app started.
struct Meter {
    gpu: Option<Gpu>,
    cpu: Cpu,
    total: f64,
}

impl Meter {
    fn gpu(&mut self) {
        let Some(gpu) = self.gpu.as_mut() else { return };
        let used = gpu.joules();
        // Count the GPU only while we work, plus a moment after.
        if WORKING.load(Ordering::Relaxed) > 0 || now_ms().saturating_sub(LAST_WORK_MS.load(Ordering::Relaxed)) < 1500 {
            PENDING.lock().unwrap().gpu += used;
            self.total += used;
        }
    }

    fn cpu(&mut self) {
        let used = self.cpu.joules();
        PENDING.lock().unwrap().cpu += used;
        self.total += used;
    }
}

static METER: Mutex<Option<Meter>> = Mutex::new(None);
static MARK: Mutex<f64> = Mutex::new(0.0);

/// Everything used so far, read now rather than at the next tick.
fn total() -> f64 {
    METER.lock().unwrap().as_mut().map_or(0.0, |meter| {
        meter.gpu();
        meter.cpu();
        meter.total
    })
}

/// Call when a dictation starts, and `since_mark` when its text is in.
pub fn mark() {
    let now = total();
    *MARK.lock().unwrap() = now;
}

pub fn since_mark() -> f64 {
    total() - *MARK.lock().unwrap()
}

/// Starts counting. Runs on its own thread for as long as the app lives.
pub fn start(file: PathBuf) {
    let _ = FILE.set(file);
    std::thread::spawn(|| {
        let mut meter = Meter { gpu: Gpu::open(), cpu: Cpu::default(), total: 0.0 };
        meter.cpu.joules(); // from now on, so earlier runs are not counted twice
        *METER.lock().unwrap() = Some(meter);
        for tick in 1u64.. {
            std::thread::sleep(Duration::from_secs(1));
            if let Some(meter) = METER.lock().unwrap().as_mut() {
                meter.gpu();
                if tick % 20 == 0 {
                    meter.cpu();
                    let memory = memory_now() as f64;
                    let mut pending = PENDING.lock().unwrap();
                    pending.mem_sum += memory;
                    pending.mem_n += 1;
                    pending.mem_peak = pending.mem_peak.max(memory);
                }
            }
            if tick % 60 == 0 {
                flush();
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_children_and_grandchildren_only() {
        let ps = "10 1\n11 10\n12 11\n20 1\n21 20\n";
        assert_eq!(family(ps, 10), HashSet::from([10, 11, 12]));
    }

    #[test]
    fn reads_the_battery_size() {
        let sample = r#"| "Voltage" = 11293
  | "BatteryData" = {"FullChargeCapacity"=4562,"NominalChargeCapacity"=4712,"DesignCapacity"=6075}"#;
        let wh = battery_from(sample).unwrap();
        assert!((wh - 53.2).abs() < 0.1, "{wh}");
        assert_eq!(battery_from("no battery here"), None);
    }

    #[test]
    fn reads_units() {
        assert_eq!(unit_to_joules("nJ"), 1e-9);
        assert_eq!(unit_to_joules("mJ"), 1e-3);
        assert_eq!(unit_to_joules("J"), 1.0);
    }

    #[test]
    fn this_mac_reports_gpu_and_process_energy() {
        let mut gpu = Gpu::open().expect("the GPU energy counter opens");
        std::thread::sleep(Duration::from_millis(500));
        let joules = gpu.joules();
        assert!((0.0..50.0).contains(&joules), "half a second used {joules} J");
        assert!(process_nanojoules(std::process::id() as i32).is_some());
    }
}
