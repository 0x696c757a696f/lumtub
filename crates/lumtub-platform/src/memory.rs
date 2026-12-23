//! How much memory the device has (lib/device_memory.dart). Only phones,
//! tablets and TVs size their caches by it.

use std::sync::LazyLock;

/// 3 GB and the little more such a device may report.
const LOW_MB: u64 = 3 * 1024 + 256;

/// A phone, tablet or TV with 3 GB of memory or less (iPhone 8, X, XR, SE 2
/// and older; Android Go and low-end TVs): caches stay at their smallest.
pub fn low() -> bool {
    static LOW: LazyLock<bool> = LazyLock::new(|| {
        cfg!(any(target_os = "android", target_os = "ios")) && total_mb().is_some_and(is_low)
    });
    *LOW
}

fn is_low(mb: u64) -> bool {
    mb > 0 && mb <= LOW_MB
}

/// The device's memory in MiB, where this can read it.
pub fn total_mb() -> Option<u64> {
    #[cfg(any(target_os = "android", target_os = "linux"))]
    {
        meminfo_mb(&std::fs::read_to_string("/proc/meminfo").ok()?)
    }
    #[cfg(any(target_os = "ios", target_os = "macos"))]
    {
        let mut bytes = 0u64;
        let mut size = std::mem::size_of::<u64>();
        // SAFETY: `hw.memsize` is a 64-bit number, `bytes` and `size` are
        // valid for its length, and nothing is written to the system.
        let read = unsafe {
            libc::sysctlbyname(
                c"hw.memsize".as_ptr(),
                (&raw mut bytes).cast(),
                &mut size,
                std::ptr::null_mut(),
                0,
            )
        };
        (read == 0).then_some(bytes >> 20)
    }
    #[cfg(not(any(
        target_os = "android",
        target_os = "linux",
        target_os = "ios",
        target_os = "macos"
    )))]
    {
        None
    }
}

/// `MemTotal` of `/proc/meminfo`, in MiB.
#[cfg_attr(not(any(target_os = "android", target_os = "linux")), allow(dead_code))]
fn meminfo_mb(text: &str) -> Option<u64> {
    let line = text.lines().find_map(|l| l.strip_prefix("MemTotal:"))?;
    let kb: u64 = line.split_whitespace().next()?.parse().ok()?;
    Some(kb >> 10)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn three_gigabytes_or_less_is_little() {
        assert_eq!(
            meminfo_mb("MemTotal:        2048000 kB\nMemFree: 1 kB"),
            Some(2000)
        );
        assert_eq!(meminfo_mb("MemFree: 1 kB"), None);
        assert!(is_low(3072) && is_low(3328) && !is_low(3329) && !is_low(0));
    }
}
