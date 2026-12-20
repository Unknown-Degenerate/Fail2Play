//! Adapter for the official NetHack tty engine; not a reimplementation.
#[cfg(all(target_os="linux", any(target_arch="x86_64",target_arch="aarch64")))]
pub(super) mod sandbox;
#[cfg(all(target_os="linux", any(target_arch="x86_64",target_arch="aarch64")))]
mod keys;
#[cfg(all(target_os="linux", any(target_arch="x86_64",target_arch="aarch64")))]
mod session;
#[cfg(all(target_os="linux", any(target_arch="x86_64",target_arch="aarch64")))]
pub use session::launch;

#[cfg(not(all(target_os="linux", any(target_arch="x86_64",target_arch="aarch64"))))]
pub fn launch() -> std::io::Result<()> {
    Err(std::io::Error::new(std::io::ErrorKind::Unsupported,"NetHack requires Linux x86-64 or aarch64 confinement"))
}
