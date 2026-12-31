mod client;
mod protocol;

pub use client::exec;
pub use protocol::{
    exec_shell, list_devices, open_shell_stream, read_device_list_update, subscribe_track_devices,
};

pub use crate::infra::shell_quote as shell_escape;
