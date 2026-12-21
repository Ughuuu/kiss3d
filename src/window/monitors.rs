//! The window's size, place and monitor, changed while it is open.

use std::convert::TryFrom;

use winit::dpi::{LogicalSize, PhysicalPosition};
use winit::monitor::MonitorHandle;
use winit::window::{Fullscreen, Window};

use super::WgpuCanvas;

/// A monitor the window may sit on, as the system reports it.
#[derive(Clone, Debug, PartialEq)]
pub struct Monitor {
    /// The system's name for it, where it gives one.
    pub name: Option<String>,
    /// Its top left corner on the desktop, in physical pixels.
    pub position: (i32, i32),
    /// Its size in physical pixels.
    pub size: (u32, u32),
    /// Physical pixels per logical one.
    pub scale_factor: f64,
}

impl Monitor {
    fn of(handle: &MonitorHandle) -> Self {
        let (position, size) = (handle.position(), handle.size());
        Self {
            name: handle.name(),
            position: (position.x, position.y),
            size: (size.width, size.height),
            scale_factor: handle.scale_factor(),
        }
    }
}

impl WgpuCanvas {
    /// Every monitor the system offers, in its order; empty where it names
    /// none, as on a phone.
    pub fn monitors(&self) -> Vec<Monitor> {
        self.window.as_ref().map_or_else(Vec::new, |window| {
            window
                .available_monitors()
                .map(|m| Monitor::of(&m))
                .collect()
        })
    }

    /// Where in [`Self::monitors`] the window sits.
    pub fn current_monitor(&self) -> Option<usize> {
        let window = self.window.as_ref()?;
        let current = window.current_monitor()?;
        window.available_monitors().position(|m| m == current)
    }

    /// Ask for an inner size in logical pixels; the system may give another,
    /// which the next resize reports.
    pub fn set_inner_size(&self, width: f64, height: f64) {
        self.change_window(move |window| {
            let _ = window.request_inner_size(LogicalSize::new(width, height));
        });
    }

    /// Keep the window's inner size at least `width` by `height` logical
    /// pixels while the user resizes it; zero on either side lifts that limit.
    pub fn set_min_inner_size(&self, width: f64, height: f64) {
        let min = (width > 0.0 && height > 0.0).then(|| LogicalSize::new(width, height));
        self.change_window(move |window| window.set_min_inner_size(min));
    }

    /// Put the window's top left corner at `x`, `y` on the desktop, in
    /// physical pixels. Ignored where the system places windows itself, as on
    /// Wayland and the web.
    pub fn set_outer_position(&self, x: i32, y: i32) {
        self.change_window(move |window| window.set_outer_position(PhysicalPosition::new(x, y)));
    }

    /// Move the window onto monitor `index` of [`Self::monitors`]: centred
    /// there, or fullscreen there in the mode it is fullscreen in.
    pub fn move_to_monitor(&self, index: usize) {
        self.change_window(move |window| {
            if let Some(monitor) = window.available_monitors().nth(index) {
                onto(window, &monitor);
            }
        });
    }
}

// Centred with its frame, which `outer_size` counts in; a desktop alone.
#[allow(clippy::disallowed_methods)]
fn onto(window: &Window, monitor: &MonitorHandle) {
    match window.fullscreen() {
        Some(Fullscreen::Borderless(_)) => {
            window.set_fullscreen(Some(Fullscreen::Borderless(Some(monitor.clone()))));
        }
        Some(Fullscreen::Exclusive(_)) => window.set_fullscreen(Some(super::exclusive_on(monitor))),
        None => {
            let (at, room, size) = (monitor.position(), monitor.size(), window.outer_size());
            let centred = |start: i32, room: u32, size: u32| {
                start.saturating_add(i32::try_from(room.saturating_sub(size) / 2).unwrap_or(0))
            };
            window.set_outer_position(PhysicalPosition::new(
                centred(at.x, room.width, size.width),
                centred(at.y, room.height, size.height),
            ));
        }
    }
}
