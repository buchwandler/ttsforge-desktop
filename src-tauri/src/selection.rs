use std::process::{Command, Stdio};
use std::thread;
use std::time::Duration;

pub trait SelectionBackend {
    fn read_primary(&mut self) -> Result<Option<String>, String>;
    fn snapshot_clipboard(&mut self) -> Result<ClipboardSnapshot, String>;
    fn synthetic_copy(&mut self) -> Result<(), String>;
    fn wait_for_copy(&mut self, previous_text: &str) -> Result<String, String>;
    fn restore_clipboard(&mut self, snapshot: ClipboardSnapshot) -> Result<(), String>;
}

pub struct ClipboardSnapshot {
    pub text: String,
    pub safe_to_restore: bool,
}

pub fn capture(backend: &mut impl SelectionBackend) -> Result<String, String> {
    if let Some(text) = backend.read_primary()? {
        if !text.trim().is_empty() {
            return Ok(text);
        }
    }

    let snapshot = backend.snapshot_clipboard()?;
    if !snapshot.safe_to_restore {
        return Err(
            "Selection capture is unavailable because the clipboard contains formats that cannot be safely restored."
                .into(),
        );
    }
    let captured = backend
        .synthetic_copy()
        .and_then(|()| backend.wait_for_copy(&snapshot.text));
    let restored = backend.restore_clipboard(snapshot);
    match (captured, restored) {
        (Ok(text), Ok(())) if !text.trim().is_empty() => Ok(text),
        (Ok(_), Ok(())) => Err("No selected text was captured.".into()),
        (Err(_), Ok(())) => Err("Unable to capture selected text.".into()),
        (_, Err(_)) => Err("Clipboard restoration failed after selection capture.".into()),
    }
}

pub fn available() -> bool {
    #[cfg(target_os = "linux")]
    {
        if std::env::var_os("WAYLAND_DISPLAY").is_some() || std::env::var_os("DISPLAY").is_none() {
            return false;
        }
        command_available("xclip") && command_available("xdotool")
    }
    #[cfg(not(target_os = "linux"))]
    {
        false
    }
}

#[cfg(target_os = "linux")]
fn command_available(command: &str) -> bool {
    Command::new("which")
        .arg(command)
        .status()
        .is_ok_and(|status| status.success())
}

#[cfg(target_os = "linux")]
pub fn capture_system() -> Result<String, String> {
    if !available() {
        return Err(
            "Read Selection is unavailable in this desktop session. Use Read Clipboard instead."
                .into(),
        );
    }
    capture(&mut X11Selection)
}

#[cfg(not(target_os = "linux"))]
pub fn capture_system() -> Result<String, String> {
    Err("Read Selection is unavailable in this desktop session. Use Read Clipboard instead.".into())
}

#[cfg(target_os = "linux")]
struct X11Selection;

#[cfg(target_os = "linux")]
impl X11Selection {
    fn output(command: &str, args: &[&str]) -> Result<String, String> {
        let output = Command::new(command)
            .args(args)
            .output()
            .map_err(|_| "Selection capture is unavailable in this desktop session.".to_string())?;
        if !output.status.success() {
            return Err("Selection capture failed.".into());
        }
        String::from_utf8(output.stdout)
            .map_err(|_| "Selection does not contain readable text.".into())
    }
}

#[cfg(target_os = "linux")]
impl SelectionBackend for X11Selection {
    fn read_primary(&mut self) -> Result<Option<String>, String> {
        let output = Command::new("xclip")
            .args(["-selection", "primary", "-o"])
            .output()
            .map_err(|_| "Selection capture is unavailable in this desktop session.".to_string())?;
        if !output.status.success() {
            return Ok(None);
        }
        Ok(String::from_utf8(output.stdout).ok())
    }

    fn snapshot_clipboard(&mut self) -> Result<ClipboardSnapshot, String> {
        let targets = Self::output("xclip", &["-selection", "clipboard", "-o", "-t", "TARGETS"])?;
        let safe_to_restore = targets.split_whitespace().all(|target| {
            matches!(
                target,
                "TARGETS"
                    | "TIMESTAMP"
                    | "MULTIPLE"
                    | "SAVE_TARGETS"
                    | "UTF8_STRING"
                    | "STRING"
                    | "TEXT"
                    | "text/plain"
                    | "text/plain;charset=utf-8"
            )
        });
        let text = if safe_to_restore {
            Self::output("xclip", &["-selection", "clipboard", "-o"]).unwrap_or_default()
        } else {
            String::new()
        };
        Ok(ClipboardSnapshot {
            text,
            safe_to_restore,
        })
    }

    fn synthetic_copy(&mut self) -> Result<(), String> {
        let status = Command::new("xdotool")
            .args(["key", "--clearmodifiers", "ctrl+c"])
            .status()
            .map_err(|_| "Unable to request selected text.".to_string())?;
        if status.success() {
            Ok(())
        } else {
            Err("Unable to request selected text.".into())
        }
    }

    fn wait_for_copy(&mut self, previous_text: &str) -> Result<String, String> {
        thread::sleep(Duration::from_millis(120));
        let text = Self::output("xclip", &["-selection", "clipboard", "-o"])?;
        if text == previous_text {
            return Err("No selected text was captured.".into());
        }
        Ok(text)
    }

    fn restore_clipboard(&mut self, snapshot: ClipboardSnapshot) -> Result<(), String> {
        let mut child = Command::new("xclip")
            .args(["-selection", "clipboard", "-i"])
            .stdin(Stdio::piped())
            .spawn()
            .map_err(|_| "Clipboard restoration failed.".to_string())?;
        if let Some(mut stdin) = child.stdin.take() {
            use std::io::Write;
            stdin
                .write_all(snapshot.text.as_bytes())
                .map_err(|_| "Clipboard restoration failed.".to_string())?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::{capture, ClipboardSnapshot, SelectionBackend};

    #[derive(Default)]
    struct FakeSelection {
        primary: Option<String>,
        original: String,
        copied: String,
        safe_to_restore: bool,
        restored: bool,
        copy_fails: bool,
        restore_fails: bool,
    }

    impl SelectionBackend for FakeSelection {
        fn read_primary(&mut self) -> Result<Option<String>, String> {
            Ok(self.primary.clone())
        }

        fn snapshot_clipboard(&mut self) -> Result<ClipboardSnapshot, String> {
            Ok(ClipboardSnapshot {
                text: self.original.clone(),
                safe_to_restore: self.safe_to_restore,
            })
        }

        fn synthetic_copy(&mut self) -> Result<(), String> {
            if self.copy_fails {
                Err("private selection detail".into())
            } else {
                Ok(())
            }
        }

        fn wait_for_copy(&mut self, _previous_text: &str) -> Result<String, String> {
            Ok(self.copied.clone())
        }

        fn restore_clipboard(&mut self, _snapshot: ClipboardSnapshot) -> Result<(), String> {
            self.restored = true;
            if self.restore_fails {
                Err("private clipboard detail".into())
            } else {
                Ok(())
            }
        }
    }

    #[test]
    fn reads_primary_selection_without_touching_clipboard() {
        let mut backend = FakeSelection {
            primary: Some("selected".into()),
            ..Default::default()
        };
        assert_eq!(capture(&mut backend).unwrap(), "selected");
        assert!(!backend.restored);
    }

    #[test]
    fn synthetic_copy_restores_clipboard_after_success() {
        let mut backend = FakeSelection {
            original: "before".into(),
            copied: "selected".into(),
            safe_to_restore: true,
            ..Default::default()
        };
        assert_eq!(capture(&mut backend).unwrap(), "selected");
        assert!(backend.restored);
    }

    #[test]
    fn synthetic_copy_restores_clipboard_after_failure_without_exposing_content() {
        let mut backend = FakeSelection {
            original: "before".into(),
            safe_to_restore: true,
            copy_fails: true,
            ..Default::default()
        };
        let error = capture(&mut backend).unwrap_err();
        assert!(backend.restored);
        assert!(!error.contains("private"));
    }

    #[test]
    fn refuses_unsafe_clipboard_formats_before_copying() {
        let mut backend = FakeSelection {
            safe_to_restore: false,
            ..Default::default()
        };
        assert!(capture(&mut backend)
            .unwrap_err()
            .contains("cannot be safely restored"));
        assert!(!backend.restored);
    }

    #[test]
    fn reports_clipboard_restore_failure_without_returning_selection() {
        let mut backend = FakeSelection {
            copied: "selected".into(),
            safe_to_restore: true,
            restore_fails: true,
            ..Default::default()
        };
        let error = capture(&mut backend).unwrap_err();
        assert!(error.contains("Clipboard restoration failed"));
        assert!(!error.contains("selected"));
    }
}
