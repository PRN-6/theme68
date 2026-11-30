use crate::to_wide_null;
use std::time::{Instant, SystemTime, UNIX_EPOCH};
use theme68_common::{StorageVolumeInfo, SystemMetrics};
use windows::core::PCWSTR;
use windows::Win32::Foundation::{CloseHandle, FILETIME};
use windows::Win32::Graphics::Dxgi::{CreateDXGIFactory1, IDXGIAdapter1, IDXGIFactory1};
use windows::Win32::NetworkManagement::IpHelper::{FreeMibTable, GetIfTable2, MIB_IF_ROW2};
use windows::Win32::NetworkManagement::Ndis::IfOperStatusUp;
use windows::Win32::Storage::FileSystem::{
    GetDiskFreeSpaceExW, GetDriveTypeW, GetLogicalDriveStringsW,
};
use windows::Win32::System::Performance::{
    PdhAddEnglishCounterW, PdhCloseQuery, PdhCollectQueryData, PdhGetFormattedCounterValue,
    PdhOpenQueryW, PDH_FMT_COUNTERVALUE, PDH_FMT_DOUBLE, PDH_HCOUNTER, PDH_HQUERY,
};
use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
use windows::Win32::System::ProcessStatus::{
    EmptyWorkingSet, GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS,
};
use windows::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
use windows::Win32::System::Threading::{
    GetCurrentProcess, GetSystemTimes, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION,
};

const DRIVE_FIXED: u32 = 3;

#[derive(Clone, Copy)]
struct CpuSample {
    idle: u64,
    kernel: u64,
    user: u64,
}

#[derive(Clone, Copy)]
struct NetSample {
    rx_bytes: u64,
    tx_bytes: u64,
    at: Instant,
}

struct PdhGpuProbe {
    query: PDH_HQUERY,
    counter: PDH_HCOUNTER,
    primed: bool,
}

// SAFETY: PDH handles are exclusively accessed while serialized behind a Mutex or single owner.
unsafe impl Send for PdhGpuProbe {}

impl PdhGpuProbe {
    fn try_new() -> Option<Self> {
        unsafe {
            let mut query = PDH_HQUERY::default();
            if PdhOpenQueryW(PCWSTR::null(), 0, &mut query) != 0 || query.is_invalid() {
                return None;
            }
            let path = to_wide_null(r"\GPU Engine(*engtype_3D)\Utilization Percentage");
            let mut counter = PDH_HCOUNTER::default();
            if PdhAddEnglishCounterW(query, PCWSTR(path.as_ptr()), 0, &mut counter) != 0 {
                let _ = PdhCloseQuery(query);
                return None;
            }
            let primed = PdhCollectQueryData(query) == 0;
            Some(Self {
                query,
                counter,
                primed,
            })
        }
    }

    fn sample(&mut self) -> Option<f32> {
        unsafe {
            if PdhCollectQueryData(self.query) != 0 {
                return None;
            }
            if !self.primed {
                self.primed = true;
                return None;
            }
            let mut value = PDH_FMT_COUNTERVALUE::default();
            if PdhGetFormattedCounterValue(self.counter, PDH_FMT_DOUBLE, None, &mut value) == 0 {
                let raw = value.Anonymous.doubleValue;
                if raw.is_finite() && raw >= 0.0 {
                    return Some((raw as f32).clamp(0.0, 100.0));
                }
            }
            None
        }
    }
}

impl Drop for PdhGpuProbe {
    fn drop(&mut self) {
        if !self.query.is_invalid() {
            unsafe {
                let _ = PdhCloseQuery(self.query);
            }
        }
    }
}

/// Shared native system & process metrics collector using Win32, DXGI, and PDH APIs.
pub struct SystemMetricsCollector {
    prev_cpu: Option<CpuSample>,
    prev_net: Option<NetSample>,
    gpu_probed: bool,
    gpu_name: Option<String>,
    gpu_probe: Option<PdhGpuProbe>,
}

impl SystemMetricsCollector {
    /// Creates a lightweight collector without loading DXGI or PDH DLLs until full telemetry is requested.
    pub fn new() -> Self {
        Self {
            prev_cpu: read_cpu_sample(),
            prev_net: None,
            gpu_probed: false,
            gpu_name: None,
            gpu_probe: None,
        }
    }

    fn ensure_gpu_probes(&mut self) {
        if !self.gpu_probed {
            self.gpu_probed = true;
            self.gpu_name = query_primary_gpu_name();
            self.gpu_probe = PdhGpuProbe::try_new();
        }
    }

    /// Drops heavy DXGI/PDH telemetry handles and trims clean working-set pages when idle.
    pub fn release_heavy_probes(&mut self) {
        self.gpu_probe = None;
        self.gpu_probed = false;
        self.gpu_name = None;
        trim_current_process_working_set();
    }

    /// Cheap power + CPU + RAM probe suitable for low-frequency tray background checks.
    pub fn sample_lightweight(&mut self) -> (f32, f32, Option<bool>, bool) {
        let cpu = self.sample_cpu_percent();
        let (_used, _total, ram_pct) = read_memory_status();
        let (_batt, on_ac, saver) = read_power_status();
        (cpu, ram_pct, on_ac, saver)
    }

    /// Collects full real system and process metrics (lazily initializing DXGI/PDH on first request).
    pub fn sample(
        &mut self,
        dashboard_pid: Option<u32>,
        renderer_working_set_bytes: u64,
    ) -> SystemMetrics {
        self.ensure_gpu_probes();
        let cpu_usage_percent = self.sample_cpu_percent();
        let (ram_used_bytes, ram_total_bytes, ram_usage_percent) = read_memory_status();
        let (battery_percent, on_ac_power, battery_saver) = read_power_status();
        let (network_rx_kbps, network_tx_kbps) = self.sample_network_kbps();
        let gpu_usage_percent = self.gpu_probe.as_mut().and_then(|probe| probe.sample());
        let storage_volumes = read_storage_volumes();
        let core_working_set_bytes = read_current_process_working_set();
        let dashboard_working_set_bytes = dashboard_pid.and_then(read_process_working_set);
        let measured_at_unix_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_millis() as u64)
            .unwrap_or(0);

        SystemMetrics {
            cpu_usage_percent,
            ram_used_bytes,
            ram_total_bytes,
            ram_usage_percent,
            gpu_usage_percent,
            gpu_name: self.gpu_name.clone(),
            battery_percent,
            on_ac_power,
            battery_saver,
            network_rx_kbps,
            network_tx_kbps,
            storage_volumes,
            core_working_set_bytes,
            dashboard_working_set_bytes,
            renderer_working_set_bytes,
            measured_at_unix_ms,
        }
    }

    fn sample_cpu_percent(&mut self) -> f32 {
        let Some(curr) = read_cpu_sample() else {
            return 0.0;
        };
        let pct = if let Some(prev) = self.prev_cpu {
            let idle_delta = curr.idle.saturating_sub(prev.idle);
            let kernel_delta = curr.kernel.saturating_sub(prev.kernel);
            let user_delta = curr.user.saturating_sub(prev.user);
            let total = kernel_delta.saturating_add(user_delta);
            if total > 0 {
                let busy = total.saturating_sub(idle_delta);
                ((busy as f64 / total as f64) * 100.0).clamp(0.0, 100.0) as f32
            } else {
                0.0
            }
        } else {
            0.0
        };
        self.prev_cpu = Some(curr);
        pct
    }

    fn sample_network_kbps(&mut self) -> (f64, f64) {
        let Some(curr) = read_net_sample() else {
            return (0.0, 0.0);
        };
        let rates = if let Some(prev) = self.prev_net {
            let secs = curr.at.duration_since(prev.at).as_secs_f64();
            if secs > 0.05 {
                let rx_delta = curr.rx_bytes.saturating_sub(prev.rx_bytes) as f64;
                let tx_delta = curr.tx_bytes.saturating_sub(prev.tx_bytes) as f64;
                ((rx_delta / 1024.0) / secs, (tx_delta / 1024.0) / secs)
            } else {
                (0.0, 0.0)
            }
        } else {
            (0.0, 0.0)
        };
        self.prev_net = Some(curr);
        rates
    }
}

impl Default for SystemMetricsCollector {
    fn default() -> Self {
        Self::new()
    }
}

fn filetime_to_u64(ft: FILETIME) -> u64 {
    ((ft.dwHighDateTime as u64) << 32) | (ft.dwLowDateTime as u64)
}

fn read_cpu_sample() -> Option<CpuSample> {
    let mut idle = FILETIME::default();
    let mut kernel = FILETIME::default();
    let mut user = FILETIME::default();
    // SAFETY: Valid mutable pointers to stack FILETIME structs.
    unsafe {
        if GetSystemTimes(Some(&mut idle), Some(&mut kernel), Some(&mut user)).is_err() {
            return None;
        }
    }
    Some(CpuSample {
        idle: filetime_to_u64(idle),
        kernel: filetime_to_u64(kernel),
        user: filetime_to_u64(user),
    })
}

fn read_memory_status() -> (u64, u64, f32) {
    let mut mem = MEMORYSTATUSEX {
        dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32,
        ..Default::default()
    };
    unsafe {
        if GlobalMemoryStatusEx(&mut mem).is_ok() {
            let total = mem.ullTotalPhys;
            let used = total.saturating_sub(mem.ullAvailPhys);
            let pct = if total > 0 {
                (used as f64 / total as f64 * 100.0) as f32
            } else {
                0.0
            };
            return (used, total, pct);
        }
    }
    (0, 0, 0.0)
}

fn read_power_status() -> (Option<u8>, Option<bool>, bool) {
    let mut status = SYSTEM_POWER_STATUS::default();
    unsafe {
        if GetSystemPowerStatus(&mut status).is_ok() {
            let battery_pct = if status.BatteryLifePercent <= 100 {
                Some(status.BatteryLifePercent)
            } else {
                None
            };
            let on_ac = match status.ACLineStatus {
                0 => Some(false),
                1 => Some(true),
                _ => None,
            };
            let saver = (status.SystemStatusFlag & 1) != 0;
            return (battery_pct, on_ac, saver);
        }
    }
    (None, None, false)
}

fn read_net_sample() -> Option<NetSample> {
    unsafe {
        let mut table = std::ptr::null_mut();
        if GetIfTable2(&mut table).is_err() || table.is_null() {
            return None;
        }
        let num_entries = (*table).NumEntries as usize;
        let rows: &[MIB_IF_ROW2] = std::slice::from_raw_parts((*table).Table.as_ptr(), num_entries);
        let mut rx_bytes = 0u64;
        let mut tx_bytes = 0u64;
        for row in rows {
            // Skip software loopback (Type 24) and inactive interfaces.
            if row.OperStatus == IfOperStatusUp && row.Type != 24 {
                rx_bytes = rx_bytes.saturating_add(row.InOctets);
                tx_bytes = tx_bytes.saturating_add(row.OutOctets);
            }
        }
        FreeMibTable(table.cast());
        Some(NetSample {
            rx_bytes,
            tx_bytes,
            at: Instant::now(),
        })
    }
}

fn read_storage_volumes() -> Vec<StorageVolumeInfo> {
    let mut volumes = Vec::new();
    let mut buf = [0u16; 512];
    unsafe {
        let len = GetLogicalDriveStringsW(Some(&mut buf));
        if len == 0 || (len as usize) >= buf.len() {
            return volumes;
        }
        for slice in buf[..len as usize].split(|&c| c == 0) {
            if slice.is_empty() {
                continue;
            }
            let wide: Vec<u16> = slice.iter().copied().chain(std::iter::once(0)).collect();
            if GetDriveTypeW(PCWSTR(wide.as_ptr())) != DRIVE_FIXED {
                continue;
            }
            let mut free_avail = 0u64;
            let mut total_bytes = 0u64;
            let mut total_free = 0u64;
            if GetDiskFreeSpaceExW(
                PCWSTR(wide.as_ptr()),
                Some(&mut free_avail),
                Some(&mut total_bytes),
                Some(&mut total_free),
            )
            .is_ok()
            {
                volumes.push(StorageVolumeInfo {
                    mount_point: String::from_utf16_lossy(slice),
                    total_bytes,
                    free_bytes: free_avail,
                });
            }
        }
    }
    volumes
}

pub fn read_current_process_working_set() -> u64 {
    unsafe { read_working_set_for_handle(GetCurrentProcess()) }
}

/// Asks Windows to trim unreferenced clean working-set pages from the current process.
pub fn trim_current_process_working_set() {
    unsafe {
        let _ = EmptyWorkingSet(GetCurrentProcess());
    }
}

pub fn read_process_working_set(pid: u32) -> Option<u64> {
    unsafe {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let bytes = read_working_set_for_handle(handle);
        let _ = CloseHandle(handle);
        Some(bytes)
    }
}

unsafe fn read_working_set_for_handle(handle: windows::Win32::Foundation::HANDLE) -> u64 {
    let mut counters = PROCESS_MEMORY_COUNTERS {
        cb: std::mem::size_of::<PROCESS_MEMORY_COUNTERS>() as u32,
        ..Default::default()
    };
    if GetProcessMemoryInfo(
        handle,
        &mut counters,
        std::mem::size_of::<PROCESS_MEMORY_COUNTERS>() as u32,
    )
    .is_ok()
    {
        counters.WorkingSetSize as u64
    } else {
        0
    }
}

fn query_primary_gpu_name() -> Option<String> {
    unsafe {
        let factory: IDXGIFactory1 = CreateDXGIFactory1().ok()?;
        let adapter: IDXGIAdapter1 = factory.EnumAdapters1(0).ok()?;
        let desc = adapter.GetDesc1().ok()?;
        let end = desc
            .Description
            .iter()
            .position(|&c| c == 0)
            .unwrap_or(desc.Description.len());
        let name = String::from_utf16_lossy(&desc.Description[..end])
            .trim()
            .to_string();
        if name.is_empty() {
            None
        } else {
            Some(name)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn collects_real_memory_and_process_metrics() {
        let mut collector = SystemMetricsCollector::new();
        let m = collector.sample(None, 0);
        assert!(m.ram_total_bytes > 0);
        assert!(m.core_working_set_bytes > 0);
    }
}
