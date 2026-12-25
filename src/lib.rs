//! What every backend of a NAS application does before its own routes. It admits only the launcher
//! on its socket, replaces a stale one and serves the built interface.

mod launcher_only;
mod socket;
mod ui;

pub use launcher_only::LauncherOnly;
pub use socket::prepare_socket;
pub use ui::serve_static;
