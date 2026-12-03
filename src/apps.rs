use objc2::AnyThread;
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2_app_kit::{NSApplicationActivationPolicy, NSImage, NSRunningApplication, NSWorkspace};
use objc2_application_services::{AXError, AXUIElement};
use objc2_core_foundation::{CFArray, CFBoolean, CFRetained, CFString, CFType, Type};
use objc2_core_image::{CIContext, CIFilter, CIImage};
use objc2_foundation::{NSNumber, NSObjectNSKeyValueCoding, NSString};
use std::collections::HashMap;

pub struct AppEntry {
    pub pid: i32,
    pub name: String,
    pub icon: Retained<NSImage>,
    pub grayscale_icon: Retained<NSImage>,
    pub hidden: bool,
}

pub fn running_apps(
    most_recent: &[i32],
    grayscale_cache: &mut HashMap<i32, Retained<NSImage>>,
) -> Vec<AppEntry> {
    let workspace = NSWorkspace::sharedWorkspace();
    let current_pid = std::process::id() as i32;
    let mut apps = Vec::new();

    for app in workspace.runningApplications().iter() {
        let pid = app.processIdentifier();
        if pid == current_pid
            || app.isTerminated()
            || app.activationPolicy() != NSApplicationActivationPolicy::Regular
        {
            continue;
        }

        let bundle_id = app.bundleIdentifier().map(|value| value.to_string());
        let name = app
            .localizedName()
            .map(|value| value.to_string())
            .filter(|value| !value.trim().is_empty())
            .or(bundle_id)
            .unwrap_or_else(|| format!("Application {pid}"));
        let icon = app.icon().unwrap_or_else(NSImage::new);
        let grayscale_icon = grayscale_cache
            .get(&pid)
            .cloned()
            .unwrap_or_else(|| grayscale_icon(&icon));
        grayscale_cache.insert(pid, grayscale_icon.clone());
        apps.push(AppEntry {
            pid,
            name,
            icon,
            grayscale_icon,
            hidden: app.isHidden(),
        });
    }

    grayscale_cache.retain(|pid, _| apps.iter().any(|app| app.pid == *pid));
    apps.sort_by(|left, right| {
        let left_rank = most_recent
            .iter()
            .position(|pid| *pid == left.pid)
            .unwrap_or(usize::MAX);
        let right_rank = most_recent
            .iter()
            .position(|pid| *pid == right.pid)
            .unwrap_or(usize::MAX);
        left_rank
            .cmp(&right_rank)
            .then_with(|| left.name.to_lowercase().cmp(&right.name.to_lowercase()))
    });
    apps
}

pub fn running_app(pid: i32) -> Option<Retained<NSRunningApplication>> {
    NSRunningApplication::runningApplicationWithProcessIdentifier(pid)
}

/// Restores every minimized window belonging to the selected application.
pub fn restore_minimized_windows(pid: i32) -> usize {
    let application = unsafe { AXUIElement::new_application(pid) };
    let windows = match unsafe {
        copy_ax_attribute::<CFArray<AXUIElement>>(&application, &CFString::from_str("AXWindows"))
    } {
        Ok(windows) => windows,
        Err(error) => {
            eprintln!("leantab: could not inspect windows for process {pid}: {error:?}");
            return 0;
        }
    };
    let minimized = CFString::from_str("AXMinimized");
    let mut restored = 0;

    for (index, window) in windows.iter().enumerate() {
        let is_minimized = match unsafe { copy_ax_attribute::<CFBoolean>(&window, &minimized) } {
            Ok(value) => value.as_bool(),
            Err(error) => {
                eprintln!(
                    "leantab: could not inspect minimized state for process {pid}, window {index}: {error:?}"
                );
                continue;
            }
        };
        if is_minimized {
            let false_value = CFBoolean::new(false);
            let error = unsafe { window.set_attribute_value(&minimized, as_cf_type(false_value)) };
            if error == AXError::Success {
                restored += 1;
            } else {
                eprintln!("leantab: could not restore process {pid}, window {index}: {error:?}");
            }
        }
    }
    restored
}

/// Copies a retained Accessibility attribute and casts it to its expected CoreFoundation type.
unsafe fn copy_ax_attribute<T: Type>(
    element: &AXUIElement,
    attribute: &CFString,
) -> Result<CFRetained<T>, AXError> {
    let mut value: *const CFType = std::ptr::null();
    let output = std::ptr::NonNull::new(&mut value).ok_or(AXError::Failure)?;
    let error = unsafe { element.copy_attribute_value(attribute, output) };
    if error != AXError::Success {
        return Err(error);
    }
    let value = std::ptr::NonNull::new(value.cast_mut()).ok_or(AXError::Failure)?;
    Ok(unsafe { CFRetained::from_raw(value.cast::<T>()) })
}

fn as_cf_type<T: Type>(value: &T) -> &CFType {
    unsafe { &*(std::ptr::from_ref(value).cast::<CFType>()) }
}

fn grayscale_icon(icon: &NSImage) -> Retained<NSImage> {
    // CoreImage preserves the icon's alpha channel while removing saturation.
    let converted = (|| {
        let cg_image =
            unsafe { icon.CGImageForProposedRect_context_hints(std::ptr::null_mut(), None, None) }?;
        let input = unsafe { CIImage::imageWithCGImage(&cg_image) };
        let filter = unsafe { CIFilter::filterWithName(&NSString::from_str("CIColorControls")) }?;
        unsafe {
            filter.setValue_forKey(Some(as_any(&*input)), &NSString::from_str("inputImage"));
            let saturation = NSNumber::numberWithDouble(0.0);
            filter.setValue_forKey(
                Some(as_any(&*saturation)),
                &NSString::from_str("inputSaturation"),
            );
        }
        let output = unsafe { filter.outputImage() }?;
        let context = unsafe { CIContext::context() };
        let output = unsafe { context.createCGImage_fromRect(&output, output.extent()) }?;
        Some(NSImage::initWithCGImage_size(
            NSImage::alloc(),
            &output,
            icon.size(),
        ))
    })();
    converted.unwrap_or_else(|| icon.into())
}

fn as_any<T: objc2::Message>(object: &T) -> &AnyObject {
    // Any Objective-C object can be passed through Key-Value Coding as AnyObject.
    unsafe { &*(std::ptr::from_ref(object).cast::<AnyObject>()) }
}

/// A compact typographic identity: first initials for multi-word names, two letters otherwise.
pub fn monogram(name: &str) -> String {
    let words: Vec<Vec<char>> = name
        .split(|character: char| !character.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(|word| word.chars().collect())
        .collect();
    let monogram: Vec<char> = if words.len() > 1 {
        words
            .iter()
            .take(3)
            .filter_map(|word| word.first().copied())
            .collect()
    } else {
        words
            .first()
            .map(|word| word.iter().take(2).copied().collect())
            .unwrap_or_default()
    };
    let monogram: String = monogram.into_iter().collect();
    if monogram.is_empty() {
        "??".to_string()
    } else {
        monogram.to_uppercase()
    }
}

/// Case-insensitive subsequence matching with a preference for early and contiguous matches.
pub fn fuzzy_score(query: &str, candidate: &str) -> Option<usize> {
    if query.is_empty() {
        return Some(0);
    }

    let query: Vec<char> = query.chars().flat_map(char::to_lowercase).collect();
    let candidate: Vec<char> = candidate.chars().flat_map(char::to_lowercase).collect();
    let mut query_index = 0;
    let mut previous_match = None;
    let mut first_match = 0;
    let mut gaps = 0;

    for (candidate_index, character) in candidate.iter().enumerate() {
        if query_index < query.len() && *character == query[query_index] {
            if query_index == 0 {
                first_match = candidate_index;
            }
            if let Some(previous) = previous_match {
                gaps += candidate_index - previous - 1;
            }
            previous_match = Some(candidate_index);
            query_index += 1;
        }
    }

    (query_index == query.len()).then_some(first_match * 4 + gaps)
}

#[cfg(test)]
mod tests {
    use super::{fuzzy_score, monogram};

    #[test]
    fn monograms_are_compact_and_readable() {
        assert_eq!(monogram("Terminal"), "TE");
        assert_eq!(monogram("Safari"), "SA");
        assert_eq!(monogram("Visual Studio Code"), "VSC");
        assert_eq!(monogram("Google Chrome"), "GC");
        assert_eq!(monogram("---"), "??");
    }

    #[test]
    fn fuzzy_matching_is_case_insensitive() {
        assert!(fuzzy_score("saf", "Safari").is_some());
        assert!(fuzzy_score("code", "Visual Studio Code").is_some());
        assert!(fuzzy_score("xyz", "Safari").is_none());
    }

    #[test]
    fn fuzzy_matching_prefers_early_contiguous_matches() {
        let contiguous = fuzzy_score("term", "Terminal").unwrap();
        let scattered = fuzzy_score("term", "Text Editor For Rust Meetings").unwrap();
        assert!(contiguous < scattered);
    }
}
