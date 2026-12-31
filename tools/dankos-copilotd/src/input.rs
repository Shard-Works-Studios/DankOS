use evdev::uinput::VirtualDevice;
use evdev::{AttributeSet, Device, EventType, InputEvent, KeyCode};
use std::io;
use std::os::fd::AsRawFd;

pub const NAME_PREFIX_VIRTUAL: &str = "dankos-copilot";

pub struct Listener {
    devices: Vec<Device>,
}

impl Listener {
    pub fn open() -> io::Result<Self> {
        let mut devices = Vec::new();
        for (_, dev) in evdev::enumerate() {
            let name = dev.name().unwrap_or_default();
            if name.starts_with(NAME_PREFIX_VIRTUAL) {
                continue;
            }
            let keys = dev.supported_keys();
            let interesting = keys.is_some_and(|k| {
                k.contains(KeyCode::KEY_LEFTMETA) || k.contains(KeyCode::KEY_RIGHTMETA)
            });
            if interesting {
                dev.set_nonblocking(true)?;
                devices.push(dev);
            }
        }
        if devices.is_empty() {
            return Err(io::Error::new(
                io::ErrorKind::NotFound,
                "no readable keyboard devices (need uaccess on ID_INPUT_KEYBOARD event nodes)",
            ));
        }
        Ok(Self { devices })
    }

    pub fn device_count(&self) -> usize {
        self.devices.len()
    }

    pub fn wait(&self, timeout_ms: i32) -> io::Result<()> {
        let mut fds: Vec<libc::pollfd> = self
            .devices
            .iter()
            .map(|d| libc::pollfd {
                fd: d.as_raw_fd(),
                events: libc::POLLIN,
                revents: 0,
            })
            .collect();
        let rc = unsafe { libc::poll(fds.as_mut_ptr(), fds.len() as _, timeout_ms) };
        if rc < 0 {
            let err = io::Error::last_os_error();
            if err.kind() != io::ErrorKind::Interrupted {
                return Err(err);
            }
        }
        Ok(())
    }

    pub fn drain(&mut self) -> (Vec<bool>, bool) {
        let mut supers = Vec::new();
        let mut other = false;
        for dev in &mut self.devices {
            let Ok(events) = dev.fetch_events() else {
                continue;
            };
            for ev in events {
                if ev.event_type() != EventType::KEY || ev.value() == 2 {
                    continue;
                }
                let code = KeyCode::new(ev.code());
                let pressed = ev.value() == 1;
                if code == KeyCode::KEY_LEFTMETA || code == KeyCode::KEY_RIGHTMETA {
                    supers.push(pressed);
                } else if pressed {
                    other = true;
                }
            }
        }
        (supers, other)
    }
}

pub struct MenuCancel {
    dev: VirtualDevice,
}

impl MenuCancel {
    pub fn new() -> io::Result<Self> {
        let mut keys = AttributeSet::<KeyCode>::new();
        keys.insert(KeyCode::KEY_F24);
        let dev = VirtualDevice::builder()?
            .name(NAME_PREFIX_VIRTUAL)
            .with_keys(&keys)?
            .build()?;
        Ok(Self { dev })
    }

    pub fn tap(&mut self) -> io::Result<()> {
        let key = EventType::KEY.0;
        self.dev.emit(&[
            InputEvent::new(key, KeyCode::KEY_F24.0, 1),
            InputEvent::new(key, KeyCode::KEY_F24.0, 0),
        ])
    }
}
