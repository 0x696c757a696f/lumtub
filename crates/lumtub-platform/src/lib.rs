//! The platform layer: process trees, the system's secret store and proxy,
//! PAC files, 7z unpacking, the libmpv copies Windows downloads, log
//! redaction and the last run's marker.

pub mod atomic;
pub mod cache_folders;
pub mod folders;
pub mod last_run;
pub mod libmpv_copies;
pub mod memory;
pub mod pac;
pub mod process_cpu;
pub mod process_tree;
pub mod redact;
pub mod seven_zip;
pub mod system_proxy;
pub mod vault;
