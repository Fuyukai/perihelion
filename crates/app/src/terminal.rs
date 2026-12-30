//! Tells the player what went wrong, also where the program has no terminal.

#[cfg(not(windows))]
pub use elsewhere::{answer, open, report};
#[cfg(windows)]
pub use on_windows::{answer, open, report};

#[cfg(not(windows))]
mod elsewhere {
    /// Prepares the output of the program.
    pub const fn open() {}

    /// Shows an answer to the arguments, unless a terminal will.
    pub const fn answer(_: &clap::Error) {}

    /// Tells why the program ends.
    pub fn report(problem: &str) {
        eprintln!("{problem}");
    }
}

#[cfg(windows)]
#[allow(
    unsafe_code,
    reason = "only the system can show messages and find the terminal"
)]
mod on_windows {
    use std::{panic, ptr, sync::OnceLock};

    use windows_sys::Win32::{
        System::Console::{ATTACH_PARENT_PROCESS, AttachConsole},
        UI::WindowsAndMessaging::{MB_ICONERROR, MB_OK, MessageBoxW},
    };

    /// Whether the program was started from a terminal, which shows its output then.
    static HAS_TERMINAL: OnceLock<bool> = OnceLock::new();

    /// Prepares the output of the program, which goes to the terminal that it was started from.
    pub fn open() {
        // SAFETY: This takes no pointers, and fails without one.
        let has_terminal = unsafe { AttachConsole(ATTACH_PARENT_PROCESS) } != 0;
        if HAS_TERMINAL.set(has_terminal).is_err() || has_terminal {
            return;
        }

        let usual = panic::take_hook();
        panic::set_hook(Box::new(move |problem| {
            usual(problem);
            show(&problem.to_string());
        }));
    }

    /// Shows an answer to the arguments, unless a terminal will.
    pub fn answer(answer: &clap::Error) {
        if HAS_TERMINAL.get() != Some(&true) {
            show(&answer.to_string());
        }
    }

    /// Tells why the program ends, in a message if there is no terminal.
    pub fn report(problem: &str) {
        eprintln!("{problem}");
        if HAS_TERMINAL.get() != Some(&true) {
            show(problem);
        }
    }

    /// Shows a message, and waits until it is closed.
    fn show(text: &str) {
        let [text, title] = [text, "Perihelion"].map(|text| {
            let units = text.encode_utf16().filter(|unit| *unit != 0);
            units.chain([0]).collect::<Vec<u16>>()
        });
        // SAFETY: Both texts end with a zero, and live until the message is closed.
        unsafe {
            MessageBoxW(
                ptr::null_mut(),
                text.as_ptr(),
                title.as_ptr(),
                MB_OK | MB_ICONERROR,
            )
        };
    }
}
