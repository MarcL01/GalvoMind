//! Map engine task roles to FreeRTOS cores and priorities.

use std::ffi::CStr;
use std::io;

use engine::{Spawner, TaskRole};
use esp_idf_svc::hal::cpu::Core;
use esp_idf_svc::hal::task::thread::ThreadSpawnConfiguration;

/// Spawns `std::thread`s pinned to a core with a role-specific priority.
///
/// Priorities are relative to ESP-IDF's own tasks (Wi-Fi ~23, lwIP ~18,
/// esp_timer 22). Streamers sit just below lwIP so network I/O never starves.
#[derive(Debug, Clone, Copy)]
pub struct PinnedSpawner;

fn plan(role: TaskRole) -> (Core, u8, usize, &'static CStr) {
    match role {
        TaskRole::Stream => (Core::Core1, 17, 12 * 1024, c"dac"),
        TaskRole::Render => (Core::Core1, 15, 24 * 1024, c"render"),
        TaskRole::Discovery => (Core::Core1, 5, 8 * 1024, c"discovery"),
    }
}

impl Spawner for PinnedSpawner {
    fn spawn(&self, name: &str, role: TaskRole, f: Box<dyn FnOnce() + Send>) -> io::Result<()> {
        let (core, priority, stack_size, task_name) = plan(role);
        let to_io = |e| io::Error::other(format!("{e}"));
        ThreadSpawnConfiguration {
            name: Some(task_name),
            stack_size,
            priority,
            pin_to_core: Some(core),
            ..Default::default()
        }
        .set()
        .map_err(to_io)?;
        let res = std::thread::Builder::new().name(name.into()).stack_size(stack_size).spawn(f);
        ThreadSpawnConfiguration::default().set().map_err(to_io)?;
        res.map(|_| ())
    }
}

/// Pin an arbitrary closure (used for audio).
pub fn spawn_on(core: Core, priority: u8, stack_size: usize, name: &'static CStr, f: impl FnOnce() + Send + 'static) -> anyhow::Result<()> {
    ThreadSpawnConfiguration { name: Some(name), stack_size, priority, pin_to_core: Some(core), ..Default::default() }.set()?;
    std::thread::Builder::new().stack_size(stack_size).spawn(f)?;
    ThreadSpawnConfiguration::default().set()?;
    Ok(())
}
