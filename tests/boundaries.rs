//! The plan's design rule, enforced: the core must not know about the UI.
//!
//! `src/core` may depend on plain Rust and its own modules. `src/ui` may depend
//! on `src/core`. The reverse direction is what turns a design change into a
//! rewrite, so it fails the build here instead of in six months.

use std::path::{Path, PathBuf};

fn sources(dir: &Path) -> Vec<PathBuf> {
    let mut files = Vec::new();
    let Ok(entries) = std::fs::read_dir(dir) else {
        return files;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            files.extend(sources(&path));
        } else if path.extension().is_some_and(|ext| ext == "rs") {
            files.push(path);
        }
    }
    files
}

#[test]
fn core_never_imports_the_ui_or_a_widget_toolkit() {
    let banned = [
        "crate::ui",
        "iced::widget",
        "iced::Theme",
        "iced::theme",
        "iced::Element",
        "iced::Task",
        "iced::Subscription",
    ];

    let files = sources(Path::new("src/core"));
    assert!(!files.is_empty(), "no core sources found: wrong cwd?");

    let mut violations = Vec::new();
    for file in files {
        let Ok(text) = std::fs::read_to_string(&file) else {
            continue;
        };
        for (line_number, line) in text.lines().enumerate() {
            // Test modules are allowed to reach for anything: they are not
            // shipped and never render.
            for pattern in banned {
                if line.contains(pattern) {
                    violations.push(format!(
                        "{}:{}: `{}` ({line})",
                        file.display(),
                        line_number + 1,
                        pattern
                    ));
                }
            }
        }
    }

    assert!(
        violations.is_empty(),
        "the UI leaked into the core:\n{}",
        violations.join("\n")
    );
}

#[test]
fn ui_stays_out_of_hardware_and_processes() {
    let banned = ["std::process::Command", "nusb::", "evdev::", "/dev/hidraw"];

    let files = sources(Path::new("src/ui"));
    assert!(!files.is_empty(), "no ui sources found: wrong cwd?");

    let mut violations = Vec::new();
    for file in files {
        let Ok(text) = std::fs::read_to_string(&file) else {
            continue;
        };
        for (line_number, line) in text.lines().enumerate() {
            for pattern in banned {
                if line.contains(pattern) {
                    violations.push(format!(
                        "{}:{}: `{}` ({line})",
                        file.display(),
                        line_number + 1,
                        pattern
                    ));
                }
            }
        }
    }

    assert!(
        violations.is_empty(),
        "the UI grew a side effect; move it behind a Message:\n{}",
        violations.join("\n")
    );
}
