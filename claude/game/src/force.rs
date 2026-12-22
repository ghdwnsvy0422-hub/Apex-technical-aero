use winit::window::Window;

#[cfg(windows)]
mod native {
    use std::ffi::c_void;
    use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use winit::window::Window;

    extern "C" {
        fn apex_force_open(window: *mut c_void) -> *mut c_void;
        fn apex_force_push(force: *mut c_void, turn: f32) -> bool;
        fn apex_force_close(force: *mut c_void);
    }

    pub struct Motor(*mut c_void);

    impl Motor {
        pub fn open(window: &Window) -> Option<Motor> {
            let Ok(RawWindowHandle::Win32(handle)) = window.window_handle().map(|handle| handle.as_raw()) else { return None };
            let force = unsafe { apex_force_open(handle.hwnd.get() as *mut c_void) };
            (!force.is_null()).then_some(Motor(force))
        }

        pub fn push(&mut self, turn: f32) -> bool {
            unsafe { apex_force_push(self.0, turn.clamp(-1.0, 1.0)) }
        }
    }

    impl Drop for Motor {
        fn drop(&mut self) {
            unsafe { apex_force_close(self.0) }
        }
    }
}

#[cfg(not(windows))]
mod native {
    use winit::window::Window;

    pub struct Motor;

    impl Motor {
        pub fn open(_: &Window) -> Option<Motor> {
            None
        }

        pub fn push(&mut self, _: f32) -> bool {
            false
        }
    }
}

#[derive(Default)]
pub struct Force {
    motor: Option<native::Motor>,
    sent: f32,
}

impl Force {
    pub fn find(&mut self, window: &Window) {
        self.motor = None;
        self.motor = native::Motor::open(window);
        self.sent = 0.0;
    }

    pub fn push(&mut self, turn: f32) {
        if turn == self.sent {
            return;
        }
        self.sent = turn;
        if self.motor.as_mut().is_some_and(|motor| !motor.push(turn)) {
            self.motor = None;
        }
    }
}
