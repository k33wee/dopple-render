//! Virtual devices remote input is injected through.
//!
//! The input handler only talks to [`Devices`], so tests can swap the uinput
//! devices for recorders and assert the exact event stream a compositor would
//! see, without `/dev/uinput` or a display.

#[cfg(test)]
use std::sync::{Arc, Mutex};
use uinput::event::Event;

/// One virtual input device, written in event order.
pub trait VirtualDevice: Send {
    /// Queues one event. Nothing reaches the compositor until [`VirtualDevice::sync`].
    fn emit(&mut self, event: Event, value: i32);
    /// Flushes the queued events as one input frame.
    fn sync(&mut self);
}

/// A real `/dev/uinput` device.
pub struct UinputDevice(pub(crate) uinput::Device);

impl VirtualDevice for UinputDevice {
    fn emit(&mut self, event: Event, value: i32) {
        let _ = self.0.send(event, value);
    }

    fn sync(&mut self) {
        let _ = self.0.synchronize();
    }
}

/// The pair of devices remote input is injected with.
pub struct Devices {
    /// Absolute mouse: pointer motion, buttons, and wheel.
    pub mouse: Box<dyn VirtualDevice>,
    /// Tablet stylus: position, pressure, and tilt.
    pub pen: Box<dyn VirtualDevice>,
}

impl Devices {
    pub fn new(mouse: uinput::Device, pen: uinput::Device) -> Self {
        Self {
            mouse: Box::new(UinputDevice(mouse)),
            pen: Box::new(UinputDevice(pen)),
        }
    }
}

/// Read end of a [`RecordingDevice`].
#[cfg(test)]
#[derive(Clone)]
pub struct RecordingHandle(Arc<Mutex<Vec<Recorded>>>);

#[cfg(test)]
impl RecordingHandle {
    /// Everything written so far, in order.
    pub fn recorded(&self) -> Vec<Recorded> {
        self.0.lock().expect("recording lock").clone()
    }

    /// Written events grouped by the [`Recorded::Sync`] that flushed them.
    /// A trailing group without a sync is dropped: the compositor never saw it.
    pub fn frames(&self) -> Vec<Vec<(Event, i32)>> {
        let mut frames = Vec::new();
        let mut current = Vec::new();
        for recorded in self.recorded() {
            match recorded {
                Recorded::Event { event, value } => current.push((event, value)),
                Recorded::Sync => frames.push(std::mem::take(&mut current)),
            }
        }
        frames
    }
}

/// A device that records what was written to it instead of emitting anything.
#[cfg(test)]
pub struct RecordingDevice(RecordingHandle);

#[cfg(test)]
impl RecordingDevice {
    /// The device, and the handle that reads it back.
    pub fn new() -> (Self, RecordingHandle) {
        let handle = RecordingHandle(Arc::new(Mutex::new(Vec::new())));
        (Self(handle.clone()), handle)
    }
}

#[cfg(test)]
impl VirtualDevice for RecordingDevice {
    fn emit(&mut self, event: Event, value: i32) {
        self.0
            .0
            .lock()
            .expect("recording lock")
            .push(Recorded::Event { event, value });
    }

    fn sync(&mut self) {
        self.0
            .0
            .lock()
            .expect("recording lock")
            .push(Recorded::Sync);
    }
}

/// One write to a [`RecordingDevice`].
#[cfg(test)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Recorded {
    Event { event: Event, value: i32 },
    Sync,
}
