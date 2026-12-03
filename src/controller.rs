use crate::apps::{self, AppEntry};
use crate::theme::{Layout, ThemeStore};
use crate::ui::SwitcherPanel;
use objc2::MainThreadMarker;
use objc2_app_kit::{NSApplicationActivationOptions, NSWorkspace};
use std::cell::RefCell;
use std::collections::HashMap;
use std::path::PathBuf;

#[derive(Clone, Copy, Debug, Default)]
pub struct Modifiers {
    pub command: bool,
    pub shift: bool,
    pub control: bool,
    pub option: bool,
}

pub struct Controller {
    panel: SwitcherPanel,
    themes: ThemeStore,
    apps: Vec<AppEntry>,
    most_recent: Vec<i32>,
    grayscale_cache: HashMap<i32, objc2::rc::Retained<objc2_app_kit::NSImage>>,
    selected: usize,
    query: String,
    searching: bool,
    visible: bool,
}

impl Controller {
    pub fn new(mtm: MainThreadMarker, theme_path: PathBuf) -> Self {
        Self {
            panel: SwitcherPanel::new(mtm),
            themes: ThemeStore::load(theme_path),
            apps: Vec::new(),
            most_recent: Vec::new(),
            grayscale_cache: HashMap::new(),
            selected: 0,
            query: String::new(),
            searching: false,
            visible: false,
        }
    }

    /// Returns true when the event should be consumed by the switcher.
    pub fn key_down(&mut self, key_code: u16, modifiers: Modifiers, text: String) -> bool {
        const TAB: u16 = 48;
        const RETURN: u16 = 36;
        const KEYPAD_ENTER: u16 = 76;
        const ESCAPE: u16 = 53;
        const DELETE: u16 = 51;
        const LEFT: u16 = 123;
        const RIGHT: u16 = 124;
        const DOWN: u16 = 125;
        const UP: u16 = 126;
        const H: u16 = 4;
        const Q: u16 = 12;
        const J: u16 = 38;
        const K: u16 = 40;
        const L: u16 = 37;

        if !self.visible {
            if key_code == TAB && modifiers.command && !modifiers.control && !modifiers.option {
                self.open(modifiers.shift);
                return true;
            }
            return false;
        }

        match key_code {
            TAB => {
                self.cycle(if modifiers.shift { -1 } else { 1 });
            }
            RETURN | KEYPAD_ENTER => self.commit(),
            ESCAPE => {
                if self.searching {
                    self.query.clear();
                    self.searching = false;
                    self.selected = 0;
                    self.render();
                } else {
                    self.cancel();
                }
            }
            DELETE if self.searching => {
                self.query.pop();
                self.selected = 0;
                self.render();
            }
            LEFT => self.cycle(-1),
            RIGHT => self.cycle(1),
            DOWN => self.move_rows(1),
            UP => self.move_rows(-1),
            H if modifiers.command => self.hide_selected(),
            Q if modifiers.command => self.quit_selected(),
            H if !self.searching => self.cycle(-1),
            L if !self.searching => self.cycle(1),
            J if !self.searching => self.move_rows(1),
            K if !self.searching => self.move_rows(-1),
            _ => {
                if let Some(index) = number_key(key_code)
                    && (!self.searching || modifiers.command)
                {
                    self.select(index);
                } else if !modifiers.control && !modifiers.option {
                    let text: String = text
                        .chars()
                        .filter(|character| !character.is_control())
                        .collect();
                    if text.is_empty() {
                        return false;
                    }
                    if !self.searching && text == "/" {
                        self.searching = true;
                    } else {
                        self.searching = true;
                        self.query.push_str(&text);
                    }
                    self.selected = 0;
                    self.render();
                } else {
                    return false;
                }
            }
        }
        true
    }

    pub fn preview(&mut self) {
        self.open(false);
    }

    pub fn modifiers_changed(&mut self, command_down: bool) {
        if self.visible && !command_down && !self.searching {
            self.commit();
        }
    }

    pub fn pointer_down(&mut self) {
        if self.visible {
            self.cancel();
        }
    }

    pub fn tick(&mut self) {
        if self.themes.reload_if_changed() && self.visible {
            self.render();
        }
        if !self.visible {
            self.note_frontmost();
        }
    }

    fn open(&mut self, reverse: bool) {
        self.themes.reload_if_changed();
        self.note_frontmost();
        self.apps = apps::running_apps(&self.most_recent, &mut self.grayscale_cache);
        self.query.clear();
        self.searching = false;
        let count = self.filtered_apps().len();
        self.selected = if reverse {
            count.saturating_sub(1)
        } else {
            usize::from(count > 1)
        };
        self.visible = true;
        self.render();
        self.panel.show();
    }

    fn filtered_apps(&self) -> Vec<usize> {
        if self.query.is_empty() {
            return (0..self.apps.len()).collect();
        }
        let mut matches: Vec<(usize, usize)> = self
            .apps
            .iter()
            .enumerate()
            .filter_map(|(index, app)| {
                apps::fuzzy_score(&self.query, &app.name).map(|score| (index, score))
            })
            .collect();
        matches.sort_by_key(|(index, score)| (*score, *index));
        matches.into_iter().map(|(index, _)| index).collect()
    }

    fn render(&self) {
        if !self.visible {
            return;
        }
        let visible = self.filtered_apps();
        self.panel.render(
            self.themes.theme(),
            &self.apps,
            &visible,
            self.selected.min(visible.len().saturating_sub(1)),
            &self.query,
            self.searching,
        );
    }

    fn cycle(&mut self, delta: isize) {
        let count = self.filtered_apps().len();
        if count == 0 {
            return;
        }
        self.selected = (self.selected as isize + delta).rem_euclid(count as isize) as usize;
        self.render();
    }

    fn move_rows(&mut self, rows: isize) {
        let count = self.filtered_apps().len();
        if count == 0 {
            return;
        }
        let columns = match self.themes.theme().item.layout {
            Layout::List => 1,
            Layout::Grid => count.min(self.themes.theme().item.max_columns) as isize,
        };
        let delta = rows * columns;
        self.selected = (self.selected as isize + delta).rem_euclid(count as isize) as usize;
        self.render();
    }

    fn select(&mut self, index: usize) {
        if index < self.filtered_apps().len() {
            self.selected = index;
            self.render();
        }
    }

    fn selected_pid(&self) -> Option<i32> {
        let visible = self.filtered_apps();
        visible
            .get(self.selected)
            .and_then(|index| self.apps.get(*index))
            .map(|app| app.pid)
    }

    fn commit(&mut self) {
        let Some(pid) = self.selected_pid() else {
            self.cancel();
            return;
        };
        self.hide();
        if let Some(app) = apps::running_app(pid) {
            if app.isHidden() {
                app.unhide();
            }
            // Deminiaturize before activating so AppKit brings the restored windows forward.
            apps::restore_minimized_windows(pid);
            app.activateWithOptions(NSApplicationActivationOptions::ActivateAllWindows);
            self.remember(pid);
        }
    }

    fn quit_selected(&mut self) {
        if let Some(pid) = self.selected_pid() {
            self.hide();
            if let Some(app) = apps::running_app(pid) {
                app.terminate();
            }
        }
    }

    fn hide_selected(&mut self) {
        if let Some(pid) = self.selected_pid() {
            self.hide();
            if let Some(app) = apps::running_app(pid) {
                app.hide();
            }
        }
    }

    fn cancel(&mut self) {
        self.hide();
    }

    fn hide(&mut self) {
        self.visible = false;
        self.query.clear();
        self.searching = false;
        self.selected = 0;
        self.panel.hide();
    }

    fn note_frontmost(&mut self) {
        let workspace = NSWorkspace::sharedWorkspace();
        if let Some(app) = workspace.frontmostApplication() {
            let pid = app.processIdentifier();
            if pid != std::process::id() as i32 {
                self.remember(pid);
            }
        }
    }

    fn remember(&mut self, pid: i32) {
        self.most_recent.retain(|entry| *entry != pid);
        self.most_recent.insert(0, pid);
        self.most_recent.truncate(100);
    }
}

fn number_key(key_code: u16) -> Option<usize> {
    match key_code {
        18 => Some(0), // 1
        19 => Some(1),
        20 => Some(2),
        21 => Some(3),
        23 => Some(4),
        22 => Some(5),
        26 => Some(6),
        28 => Some(7),
        25 => Some(8),
        _ => None,
    }
}

thread_local! {
    static CONTROLLER: RefCell<Option<Controller>> = const { RefCell::new(None) };
}

pub fn initialize(controller: Controller) {
    CONTROLLER.with(|slot| *slot.borrow_mut() = Some(controller));
}

pub fn key_down(key_code: u16, modifiers: Modifiers, text: String) -> bool {
    with(|controller| controller.key_down(key_code, modifiers, text)).unwrap_or(false)
}

pub fn preview() {
    let _ = with(Controller::preview);
}

pub fn modifiers_changed(command_down: bool) {
    let _ = with(|controller| controller.modifiers_changed(command_down));
}

pub fn pointer_down() {
    let _ = with(Controller::pointer_down);
}

pub fn event_tap_disabled() {
    let _ = with(Controller::cancel);
}

pub fn tick() {
    let _ = with(Controller::tick);
}

fn with<R>(function: impl FnOnce(&mut Controller) -> R) -> Option<R> {
    CONTROLLER.with(|slot| slot.borrow_mut().as_mut().map(function))
}
