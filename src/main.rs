mod apps;
mod controller;
mod input;
mod theme;
mod ui;

use block2::RcBlock;
use objc2::MainThreadMarker;
use objc2_app_kit::{NSApplication, NSApplicationActivationPolicy};
use objc2_foundation::NSTimer;
use std::path::PathBuf;
use std::ptr::NonNull;

const USAGE: &str = "LeanTab — a keyboard-first macOS app switcher

Usage:
  leantab [--theme PATH]
  leantab --init [--theme PATH]
  leantab --check-theme [--theme PATH]
  leantab --preview [--theme PATH]
  leantab --permissions

Options:
  --theme PATH      Read TOML or JSON from PATH (or set LEANTAB_THEME)
  --init            Create the default theme; never overwrites an existing file
  --check-theme     Validate a theme without starting the switcher
  --preview         Show the panel without permissions or a global event tap
  --permissions     Request/check Accessibility permission
  -h, --help        Show this help
  -v, --version     Show the version

Default theme: ~/.config/leantab/theme.toml";

enum Action {
    Run(PathBuf),
    Initialize(PathBuf),
    Check(PathBuf),
    Preview(PathBuf),
    Permissions,
}

fn main() {
    if let Err(error) = run() {
        eprintln!("leantab: {error}");
        std::process::exit(1);
    }
}

fn run() -> Result<(), String> {
    match parse_arguments()? {
        Action::Initialize(path) => {
            theme::initialize_theme(&path)?;
            println!("Created {}", path.display());
            return Ok(());
        }
        Action::Check(path) => {
            theme::Theme::load(&path)?;
            println!("{} is valid", path.display());
            return Ok(());
        }
        Action::Preview(path) => start(path, true)?,
        Action::Permissions => {
            if input::request_accessibility_permission() {
                println!("LeanTab has Accessibility permission.");
            } else {
                println!(
                    "Grant LeanTab Accessibility and Input Monitoring permission in System Settings → Privacy & Security, then restart LeanTab."
                );
            }
            return Ok(());
        }
        Action::Run(path) => start(path, false)?,
    }
    Ok(())
}

fn start(theme_path: PathBuf, preview: bool) -> Result<(), String> {
    let mtm = MainThreadMarker::new().ok_or("LeanTab must start on the main thread")?;
    let app = NSApplication::sharedApplication(mtm);
    // Unbundled `cargo run` processes can reject this even though bundled apps accept it.
    // Accessory behavior is also enforced by LSUIElement in the packaged app.
    let _ = app.setActivationPolicy(NSApplicationActivationPolicy::Accessory);
    app.finishLaunching();

    controller::initialize(controller::Controller::new(mtm, theme_path));
    if preview {
        controller::preview();
    } else {
        let accessibility = input::request_accessibility_permission();
        if !accessibility {
            eprintln!(
                "leantab: Accessibility permission is not granted. The system permission dialog should appear; Input Monitoring may also be requested."
            );
        }
        input::install()?;
    }

    let timer_block = RcBlock::new(|_: NonNull<NSTimer>| controller::tick());
    let _timer =
        unsafe { NSTimer::scheduledTimerWithTimeInterval_repeats_block(0.35, true, &timer_block) };

    if preview {
        eprintln!("leantab: preview mode — Cmd+Tab is not intercepted");
    } else {
        eprintln!("leantab: ready — press Cmd+Tab");
    }
    app.run();
    Ok(())
}

fn parse_arguments() -> Result<Action, String> {
    let mut arguments = std::env::args_os().skip(1);
    let mut theme_path = theme::default_theme_path();
    let mut action = None;

    while let Some(argument) = arguments.next() {
        let argument = argument
            .into_string()
            .map_err(|_| "arguments must be valid UTF-8".to_string())?;
        match argument.as_str() {
            "-h" | "--help" => {
                println!("{USAGE}");
                std::process::exit(0);
            }
            "-v" | "--version" => {
                println!("leantab {}", env!("CARGO_PKG_VERSION"));
                std::process::exit(0);
            }
            "--init" => set_action(&mut action, "init")?,
            "--check-theme" => set_action(&mut action, "check")?,
            "--preview" => set_action(&mut action, "preview")?,
            "--permissions" => set_action(&mut action, "permissions")?,
            "--theme" => {
                let path = arguments.next().ok_or("--theme requires a path")?;
                theme_path = PathBuf::from(path);
            }
            _ if argument.starts_with("--theme=") => {
                let path = argument.trim_start_matches("--theme=");
                if path.is_empty() {
                    return Err("--theme requires a path".to_string());
                }
                theme_path = PathBuf::from(path);
            }
            _ => return Err(format!("unknown argument {argument:?}\n\n{USAGE}")),
        }
    }

    Ok(match action.as_deref() {
        Some("init") => Action::Initialize(theme_path),
        Some("check") => Action::Check(theme_path),
        Some("preview") => Action::Preview(theme_path),
        Some("permissions") => Action::Permissions,
        None => Action::Run(theme_path),
        _ => unreachable!(),
    })
}

fn set_action(action: &mut Option<String>, new_action: &str) -> Result<(), String> {
    if action.is_some() {
        return Err(
            "--init, --check-theme, --preview, and --permissions are mutually exclusive"
                .to_string(),
        );
    }
    *action = Some(new_action.to_string());
    Ok(())
}
