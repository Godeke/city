//! Zero-dependency OS process memory & runtime telemetry collector.

use std::collections::VecDeque;
use std::time::Instant;

use crate::util::json::{Json, f32_round};

#[derive(Clone, Copy, Debug, Default)]
pub struct ProcessMemory {
    pub rss_bytes: u64,
    pub peak_rss_bytes: u64,
    pub private_bytes: u64,
}

#[cfg(windows)]
pub fn read_process_memory() -> ProcessMemory {
    #[repr(C)]
    #[allow(non_snake_case)]
    struct ProcessMemoryCounters {
        cb: u32,
        PageFaultCount: u32,
        PeakWorkingSetSize: usize,
        WorkingSetSize: usize,
        QuotaPeakPagedPoolUsage: usize,
        QuotaPagedPoolUsage: usize,
        QuotaPeakNonPagedPoolUsage: usize,
        QuotaNonPagedPoolUsage: usize,
        PagefileUsage: usize,
        PeakPagefileUsage: usize,
    }

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetCurrentProcess() -> *mut core::ffi::c_void;
        fn K32GetProcessMemoryInfo(
            process: *mut core::ffi::c_void,
            ppsmem_counters: *mut ProcessMemoryCounters,
            cb: u32,
        ) -> i32;
    }

    let mut pmc = ProcessMemoryCounters {
        cb: std::mem::size_of::<ProcessMemoryCounters>() as u32,
        PageFaultCount: 0,
        PeakWorkingSetSize: 0,
        WorkingSetSize: 0,
        QuotaPeakPagedPoolUsage: 0,
        QuotaPagedPoolUsage: 0,
        QuotaPeakNonPagedPoolUsage: 0,
        QuotaNonPagedPoolUsage: 0,
        PagefileUsage: 0,
        PeakPagefileUsage: 0,
    };

    let ok = unsafe { K32GetProcessMemoryInfo(GetCurrentProcess(), &mut pmc, pmc.cb) };
    if ok != 0 {
        ProcessMemory {
            rss_bytes: pmc.WorkingSetSize as u64,
            peak_rss_bytes: pmc.PeakWorkingSetSize as u64,
            private_bytes: pmc.PagefileUsage as u64,
        }
    } else {
        ProcessMemory::default()
    }
}

#[cfg(target_os = "linux")]
pub fn read_process_memory() -> ProcessMemory {
    let mut out = ProcessMemory::default();
    if let Ok(txt) = std::fs::read_to_string("/proc/self/status") {
        for line in txt.lines() {
            let parse_kb = |s: &str| -> u64 {
                s.split_whitespace()
                    .nth(1)
                    .and_then(|v| v.parse::<u64>().ok())
                    .unwrap_or(0)
                    * 1024
            };
            if line.starts_with("VmRSS:") {
                out.rss_bytes = parse_kb(line);
            } else if line.starts_with("VmHWM:") {
                out.peak_rss_bytes = parse_kb(line);
            } else if line.starts_with("VmData:") {
                out.private_bytes = parse_kb(line);
            }
        }
    }
    out
}

#[cfg(not(any(windows, target_os = "linux")))]
pub fn read_process_memory() -> ProcessMemory {
    ProcessMemory::default()
}

#[derive(Clone, Debug)]
pub struct MemorySample {
    pub uptime_sec: u64,
    pub rss_mb: f32,
    pub private_mb: f32,
    pub relations: usize,
    pub facts: usize,
    pub ws_clients: usize,
}

pub struct ServerMetrics {
    pub started_at: Instant,
    pub total_ticks: u64,
    pub samples: VecDeque<MemorySample>,
    pub last_sample_sec: u64,
}

impl ServerMetrics {
    pub fn new() -> Self {
        Self {
            started_at: Instant::now(),
            total_ticks: 0,
            samples: VecDeque::with_capacity(120),
            last_sample_sec: 0,
        }
    }

    pub fn uptime_sec(&self) -> u64 {
        self.started_at.elapsed().as_secs()
    }

    pub fn record_sample(&mut self, mem: ProcessMemory, relations: usize, facts: usize, ws_clients: usize) {
        let up = self.uptime_sec();
        let rss_mb = (mem.rss_bytes as f64 / (1024.0 * 1024.0)) as f32;
        let private_mb = (mem.private_bytes as f64 / (1024.0 * 1024.0)) as f32;
        if self.samples.len() >= 120 {
            self.samples.pop_front();
        }
        self.samples.push_back(MemorySample {
            uptime_sec: up,
            rss_mb,
            private_mb,
            relations,
            facts,
            ws_clients,
        });
        self.last_sample_sec = up;
    }

    pub fn history_json(&self) -> Json {
        Json::arr(
            self.samples
                .iter()
                .map(|s| {
                    let mut o = Json::obj();
                    o.push_kv("t", Json::Int(s.uptime_sec as i64));
                    o.push_kv("rss_mb", f32_round(s.rss_mb, 100.0));
                    o.push_kv("priv_mb", f32_round(s.private_mb, 100.0));
                    o.push_kv("rel", Json::Int(s.relations as i64));
                    o.push_kv("facts", Json::Int(s.facts as i64));
                    o.push_kv("ws", Json::Int(s.ws_clients as i64));
                    o
                })
                .collect(),
        )
    }
}
