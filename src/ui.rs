use crate::apps::{AppEntry, monogram};
use crate::theme::{Color, FontWeight, IconStyle, Layout, Theme};
use objc2::MainThreadMarker;
use objc2::rc::Retained;
use objc2_app_kit::{
    NSBackingStoreType, NSColor, NSFont, NSFontManager, NSFontTraitMask, NSImageScaling,
    NSImageView, NSLineBreakMode, NSPanel, NSScreen, NSStatusWindowLevel, NSTextAlignment,
    NSTextField, NSView, NSWindowCollectionBehavior, NSWindowStyleMask,
};
use objc2_foundation::{NSPoint, NSRect, NSSize, NSString};

fn rect(x: f64, y: f64, width: f64, height: f64) -> NSRect {
    NSRect {
        origin: NSPoint { x, y },
        size: NSSize { width, height },
    }
}

fn ns_color(color: Color) -> Retained<NSColor> {
    NSColor::colorWithSRGBRed_green_blue_alpha(color.red, color.green, color.blue, color.alpha)
}

#[derive(Clone, Copy)]
struct Fonts<'a> {
    body: &'a NSFont,
    glyph: &'a NSFont,
}

pub struct SwitcherPanel {
    panel: Retained<NSPanel>,
    mtm: MainThreadMarker,
}

impl SwitcherPanel {
    pub fn new(mtm: MainThreadMarker) -> Self {
        let panel = NSPanel::new(mtm);
        panel.setStyleMask(NSWindowStyleMask::Borderless | NSWindowStyleMask::NonactivatingPanel);
        panel.setBackingType(NSBackingStoreType::Buffered);
        panel.setLevel(NSStatusWindowLevel);
        panel.setOpaque(false);
        panel.setBackgroundColor(Some(&NSColor::clearColor()));
        panel.setHasShadow(false);
        panel.setFloatingPanel(true);
        panel.setBecomesKeyOnlyIfNeeded(true);
        panel.setHidesOnDeactivate(false);
        panel.setMovable(false);
        panel.setCollectionBehavior(
            NSWindowCollectionBehavior::CanJoinAllSpaces
                | NSWindowCollectionBehavior::FullScreenAuxiliary
                | NSWindowCollectionBehavior::IgnoresCycle,
        );
        unsafe { panel.setReleasedWhenClosed(false) };
        panel.setContentView(Some(&NSView::new(mtm)));
        Self { panel, mtm }
    }

    pub fn render(
        &self,
        theme: &Theme,
        apps: &[AppEntry],
        visible: &[usize],
        selected: usize,
        query: &str,
        search_active: bool,
    ) {
        let content = self.panel.contentView().expect("panel content view");
        for subview in content.subviews().iter() {
            subview.removeFromSuperview();
        }
        content.setWantsLayer(true);
        if let Some(layer) = content.layer() {
            let background = ns_color(theme.window.background);
            let border = ns_color(theme.window.border_color);
            layer.setBackgroundColor(Some(&background.CGColor()));
            layer.setBorderColor(Some(&border.CGColor()));
            layer.setBorderWidth(theme.window.border_width);
            layer.setCornerRadius(theme.window.corner_radius);
        }

        let font = make_font(theme, self.mtm, theme.font.size, theme.font.weight);
        let glyph_font = make_font(theme, self.mtm, theme.item.glyph_size, FontWeight::Bold);
        let fonts = Fonts {
            body: &font,
            glyph: &glyph_font,
        };
        let screen = NSScreen::mainScreen(self.mtm);
        let available_height = screen
            .as_ref()
            .map(|screen| screen.visibleFrame().size.height - 48.0)
            .unwrap_or(900.0)
            .max(160.0);
        let item = &theme.item;
        let columns = match item.layout {
            Layout::List => 1,
            Layout::Grid => visible.len().clamp(1, item.max_columns),
        };
        let total_rows = visible.len().div_ceil(columns);
        let screen_rows =
            ((available_height - 2.0 * theme.window.padding - theme.window.header_height
                + item.spacing)
                / (item.height + item.spacing))
                .floor()
                .max(1.0) as usize;
        let maximum_rows = match item.layout {
            Layout::List => item.max_rows.min(screen_rows),
            Layout::Grid => screen_rows,
        };
        let selected_row = selected / columns;
        let first_row = selected_row
            .saturating_sub(maximum_rows - 1)
            .min(total_rows.saturating_sub(maximum_rows));
        let displayed_rows = total_rows.min(maximum_rows);
        let empty_height = if visible.is_empty() { 44.0 } else { 0.0 };
        let height = 2.0 * theme.window.padding
            + theme.window.header_height
            + displayed_rows as f64 * item.height
            + displayed_rows.saturating_sub(1) as f64 * item.spacing
            + empty_height;
        let width = theme.window.width;

        let header_text = if search_active {
            format!("/{query}")
        } else {
            format!("{} applications", visible.len())
        };
        let header = self.label(
            &header_text,
            rect(
                theme.window.padding,
                height - theme.window.padding - theme.window.header_height,
                width * 0.40,
                theme.window.header_height,
            ),
            &font,
            if search_active {
                theme.header.accent_color
            } else {
                theme.header.text_color
            },
            NSTextAlignment::Left,
        );
        content.addSubview(&header);

        let hint = self.label(
            "TAB move   RET open   ESC close",
            rect(
                width * 0.38,
                height - theme.window.padding - theme.window.header_height,
                width * 0.62 - theme.window.padding,
                theme.window.header_height,
            ),
            &font,
            theme.header.text_color,
            NSTextAlignment::Right,
        );
        content.addSubview(&hint);

        if visible.is_empty() {
            let empty = self.label(
                "No matching applications — ESC clears the filter",
                rect(
                    theme.window.padding,
                    theme.window.padding,
                    width - 2.0 * theme.window.padding,
                    40.0,
                ),
                &font,
                theme.header.empty_color,
                NSTextAlignment::Center,
            );
            content.addSubview(&empty);
        } else {
            let grid_width =
                columns as f64 * item.width + columns.saturating_sub(1) as f64 * item.spacing;
            let grid_x = (width - grid_width) / 2.0;
            let last_row = first_row + displayed_rows;

            for (index, app_index) in visible.iter().copied().enumerate() {
                let row = index / columns;
                if row < first_row || row >= last_row {
                    continue;
                }
                let column = index % columns;
                let displayed_row = row - first_row;
                let (x, row_width) = match item.layout {
                    Layout::List => (theme.window.padding, width - 2.0 * theme.window.padding),
                    Layout::Grid => (
                        grid_x + column as f64 * (item.width + item.spacing),
                        item.width,
                    ),
                };
                let y = height
                    - theme.window.padding
                    - theme.window.header_height
                    - (displayed_row + 1) as f64 * item.height
                    - displayed_row as f64 * item.spacing;
                let is_selected = index == selected;
                let selected_style = is_selected.then_some(&item.selected);
                let app = &apps[app_index];

                let tile = NSView::new(self.mtm);
                tile.setFrame(rect(x, y, row_width, item.height));
                tile.setWantsLayer(true);
                if let Some(layer) = tile.layer() {
                    let background = ns_color(
                        selected_style.map_or(item.background, |selected| selected.background),
                    );
                    let border = ns_color(
                        selected_style.map_or(item.border_color, |selected| selected.border_color),
                    );
                    layer.setBackgroundColor(Some(&background.CGColor()));
                    layer.setBorderColor(Some(&border.CGColor()));
                    layer.setBorderWidth(
                        selected_style.map_or(item.border_width, |selected| selected.border_width),
                    );
                    layer.setCornerRadius(item.corner_radius);
                }
                if app.hidden {
                    tile.setAlphaValue(item.hidden_opacity);
                }

                match item.layout {
                    Layout::List => {
                        self.render_list_row(&tile, app, theme, index, is_selected, fonts)
                    }
                    Layout::Grid => self.render_grid_tile(&tile, app, theme, is_selected, fonts),
                }
                content.addSubview(&tile);
            }
        }

        let origin = screen
            .as_ref()
            .map(|screen| {
                let frame = screen.visibleFrame();
                NSPoint {
                    x: frame.origin.x + (frame.size.width - width) / 2.0,
                    y: frame.origin.y + (frame.size.height - height) / 2.0,
                }
            })
            .unwrap_or(NSPoint { x: 100.0, y: 100.0 });
        self.panel.setFrame_display(
            NSRect {
                origin,
                size: NSSize { width, height },
            },
            true,
        );
    }

    fn render_list_row(
        &self,
        row: &NSView,
        app: &AppEntry,
        theme: &Theme,
        index: usize,
        selected: bool,
        fonts: Fonts<'_>,
    ) {
        let width = row.frame().size.width;
        let item = &theme.item;
        let label_y = (item.height - item.label_height) / 2.0;
        if selected {
            let marker = self.label(
                ">",
                rect(7.0, label_y, 12.0, item.label_height),
                fonts.glyph,
                item.selected.glyph_color,
                NSTextAlignment::Left,
            );
            row.addSubview(&marker);
        }

        let identity_frame = match item.icon_style {
            IconStyle::Monogram => rect(
                22.0,
                (item.height - item.label_height) / 2.0,
                38.0,
                item.label_height,
            ),
            IconStyle::None => rect(0.0, 0.0, 0.0, 0.0),
            IconStyle::Native | IconStyle::Grayscale => rect(
                28.0,
                (item.height - item.icon_size) / 2.0,
                item.icon_size,
                item.icon_size,
            ),
        };
        self.add_identity(row, app, theme, identity_frame, selected, fonts.glyph);

        let name_x = if item.icon_style == IconStyle::None {
            25.0
        } else {
            66.0
        };
        let label = self.label(
            &app.name,
            rect(
                name_x,
                label_y,
                (width - name_x - 42.0).max(20.0),
                item.label_height,
            ),
            fonts.body,
            if selected {
                item.selected.label_color
            } else {
                item.label_color
            },
            NSTextAlignment::Left,
        );
        label.setLineBreakMode(NSLineBreakMode::ByTruncatingTail);
        row.addSubview(&label);

        if index < 9 {
            let number = self.label(
                &(index + 1).to_string(),
                rect(width - 34.0, label_y, 24.0, item.label_height),
                fonts.body,
                if selected {
                    item.selected.label_color
                } else {
                    theme.header.text_color
                },
                NSTextAlignment::Right,
            );
            row.addSubview(&number);
        }
    }

    fn render_grid_tile(
        &self,
        tile: &NSView,
        app: &AppEntry,
        theme: &Theme,
        selected: bool,
        fonts: Fonts<'_>,
    ) {
        let item = &theme.item;
        let icon_size = item
            .icon_size
            .min((item.height - item.label_height - 8.0).max(8.0));
        let icon_y = item.height - (item.height - item.label_height - icon_size) / 2.0 - icon_size;
        self.add_identity(
            tile,
            app,
            theme,
            rect((item.width - icon_size) / 2.0, icon_y, icon_size, icon_size),
            selected,
            fonts.glyph,
        );

        let label_y = if item.icon_style == IconStyle::None {
            (item.height - item.label_height) / 2.0
        } else {
            3.0
        };
        let label = self.label(
            &app.name,
            rect(4.0, label_y, item.width - 8.0, item.label_height),
            fonts.body,
            if selected {
                item.selected.label_color
            } else {
                item.label_color
            },
            NSTextAlignment::Center,
        );
        label.setLineBreakMode(NSLineBreakMode::ByTruncatingTail);
        tile.addSubview(&label);
    }

    fn add_identity(
        &self,
        parent: &NSView,
        app: &AppEntry,
        theme: &Theme,
        frame: NSRect,
        selected: bool,
        glyph_font: &NSFont,
    ) {
        let item = &theme.item;
        match item.icon_style {
            IconStyle::Native | IconStyle::Grayscale => {
                let image = if item.icon_style == IconStyle::Grayscale {
                    &app.grayscale_icon
                } else {
                    &app.icon
                };
                let icon = NSImageView::imageViewWithImage(image, self.mtm);
                icon.setFrame(frame);
                icon.setImageScaling(NSImageScaling::ScaleProportionallyUpOrDown);
                if item.icon_style == IconStyle::Grayscale && !selected {
                    icon.setAlphaValue(item.icon_opacity);
                }
                parent.addSubview(&icon);
            }
            IconStyle::Monogram => {
                let glyph = self.label(
                    &monogram(&app.name),
                    frame,
                    glyph_font,
                    if selected {
                        item.selected.glyph_color
                    } else {
                        item.glyph_color
                    },
                    NSTextAlignment::Center,
                );
                parent.addSubview(&glyph);
            }
            IconStyle::None => {}
        }
    }

    pub fn show(&self) {
        self.panel.orderFrontRegardless();
    }

    pub fn hide(&self) {
        self.panel.orderOut(None);
    }

    fn label(
        &self,
        text: &str,
        frame: NSRect,
        font: &NSFont,
        color: Color,
        alignment: NSTextAlignment,
    ) -> Retained<NSTextField> {
        let label = NSTextField::labelWithString(&NSString::from_str(text), self.mtm);
        label.setFrame(frame);
        label.setFont(Some(font));
        label.setTextColor(Some(&ns_color(color)));
        label.setAlignment(alignment);
        label
    }
}

fn make_font(
    theme: &Theme,
    mtm: MainThreadMarker,
    size: f64,
    weight: FontWeight,
) -> Retained<NSFont> {
    if theme.font.family.eq_ignore_ascii_case("system") {
        return if weight == FontWeight::Regular {
            NSFont::systemFontOfSize(size)
        } else {
            NSFont::systemFontOfSize_weight(size, weight.appkit_weight() as f64)
        };
    }

    let manager = NSFontManager::sharedFontManager(mtm);
    manager
        .fontWithFamily_traits_weight_size(
            &NSString::from_str(&theme.font.family),
            NSFontTraitMask(0),
            weight.appkit_weight(),
            size,
        )
        .unwrap_or_else(|| NSFont::systemFontOfSize(size))
}
