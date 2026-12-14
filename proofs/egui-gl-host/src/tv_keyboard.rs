//! On-screen text entry for an Android TV remote.

const KEYS: [[&str; 10]; 5] = [
    ["1", "2", "3", "4", "5", "6", "7", "8", "9", "0"],
    ["q", "w", "e", "r", "t", "y", "u", "i", "o", "p"],
    ["a", "s", "d", "f", "g", "h", "j", "k", "l", "@"],
    ["z", "x", "c", "v", "b", "n", "m", ".", "_", "-"],
    [
        "Shift", "Space", ":", "/", "?", "&", "=", "!", "Delete", "Done",
    ],
];

const SHIFTED_KEYS: [[&str; 10]; 5] = [
    ["~", "`", "#", "$", "%", "^", "*", "(", ")", "+"],
    ["Q", "W", "E", "R", "T", "Y", "U", "I", "O", "P"],
    ["A", "S", "D", "F", "G", "H", "J", "K", "L", "\""],
    ["Z", "X", "C", "V", "B", "N", "M", "'", ",", ";"],
    [
        "Shift", "Space", "<", ">", "[", "]", "{", "}", "Delete", "Done",
    ],
];

const EXTRA_KEYS: [&str; 10] = ["\\", "|", "€", "£", "¥", "©", "é", "ñ", "ä", "ß"];

/// NativeActivity does not provide an InputConnection for IME text commits.
/// Keep the egui editor focused and feed it text from the TV remote.
#[derive(Default)]
pub struct TvKeyboard {
    open: bool,
    shifted: bool,
    row: usize,
    column: usize,
}

impl TvKeyboard {
    fn row(&self, index: usize) -> &[&'static str; 10] {
        if index == KEYS.len() {
            &EXTRA_KEYS
        } else if self.shifted {
            &SHIFTED_KEYS[index]
        } else {
            &KEYS[index]
        }
    }

    pub fn input(&mut self, input: &mut egui::RawInput, editing: bool) {
        self.open &= editing;
        let mut output = Vec::with_capacity(input.events.len());
        for event in std::mem::take(&mut input.events) {
            let egui::Event::Key {
                key,
                pressed: true,
                repeat,
                ..
            } = event
            else {
                output.push(event);
                continue;
            };
            if !self.open {
                if editing && key == egui::Key::Enter && !repeat {
                    self.open = true;
                } else if editing && matches!(key, egui::Key::ArrowUp | egui::Key::ArrowDown) {
                    let mut tab = key_event(egui::Key::Tab);
                    if let egui::Event::Key { modifiers, .. } = &mut tab {
                        modifiers.shift = key == egui::Key::ArrowUp;
                    }
                    output.push(tab);
                } else {
                    output.push(event);
                }
                continue;
            }
            match key {
                egui::Key::ArrowUp => self.row = self.row.saturating_sub(1),
                egui::Key::ArrowDown => self.row = (self.row + 1).min(KEYS.len()),
                egui::Key::ArrowLeft => self.column = self.column.saturating_sub(1),
                egui::Key::ArrowRight => self.column = (self.column + 1).min(KEYS[0].len() - 1),
                egui::Key::Escape => self.open = false,
                egui::Key::Enter if !repeat => match self.row(self.row)[self.column] {
                    "Shift" => self.shifted = !self.shifted,
                    "Space" => output.push(egui::Event::Text(" ".to_owned())),
                    "Delete" => output.push(key_event(egui::Key::Backspace)),
                    "Done" => self.open = false,
                    text => output.push(egui::Event::Text(text.to_owned())),
                },
                egui::Key::Enter => {}
                _ => output.push(event),
            }
        }
        input.events = output;
    }

    #[cfg(target_os = "android")]
    pub fn show(&self, ctx: &egui::Context) {
        if !self.open {
            return;
        }
        let colors = jellyfin_egui_client::active_palette();
        let rect = ctx.content_rect();
        let compact = rect.height() < 520.0;
        let width = (rect.width() / 10.0 - 8.0).clamp(24.0, 56.0);
        let key_height = if compact { 21.0 } else { 26.0 };
        let font_size = if compact { 11.5 } else { 13.0 };
        let preview = ctx.data(|d| {
            d.get_temp::<(String, String, Option<usize>)>(egui::Id::unique(
                "tv_active_text_preview",
            ))
        });
        egui::Area::new(egui::Id::unique("android-tv-keyboard"))
            .order(egui::Order::Foreground)
            .interactable(false)
            .anchor(egui::Align2::CENTER_BOTTOM, egui::vec2(0.0, -6.0))
            .show(ctx, |ui| {
                egui::Frame::popup(ui.style())
                    .fill(colors.panel)
                    .inner_margin(egui::Margin::symmetric(8, 6))
                    .show(ui, |ui| {
                        ui.spacing_mut().item_spacing = egui::vec2(4.0, 4.0);
                        ui.horizontal(|ui| {
                            let (label, shown) = match &preview {
                                Some((label, _, Some(count))) => (
                                    label.as_str(),
                                    if *count == 0 {
                                        "(empty)".to_owned()
                                    } else {
                                        format!("{} ({count})", "•".repeat((*count).min(32)))
                                    },
                                ),
                                Some((label, value, None)) => (
                                    label.as_str(),
                                    if value.is_empty() {
                                        "(empty)".to_owned()
                                    } else {
                                        value.clone()
                                    },
                                ),
                                // Fields without explicit preview opt-in may be passwords or PINs.
                                None => ("Input", "(hidden)".to_owned()),
                            };
                            ui.label(
                                egui::RichText::new(format!("{label}:"))
                                    .size(11.5)
                                    .strong()
                                    .color(colors.muted),
                            );
                            ui.label(
                                egui::RichText::new(shown)
                                    .size(12.5)
                                    .strong()
                                    .color(colors.text),
                            );
                        });
                        let selected_fg = contrast_text(colors.accent);
                        for i in 0..=KEYS.len() {
                            ui.horizontal(|ui| {
                                for (j, label) in self.row(i).iter().enumerate() {
                                    let (key_rect, _) = ui.allocate_exact_size(
                                        egui::vec2(width, key_height),
                                        egui::Sense::hover(),
                                    );
                                    let selected = (self.row, self.column) == (i, j);
                                    ui.painter().rect_filled(
                                        key_rect,
                                        4,
                                        if selected {
                                            colors.accent
                                        } else {
                                            colors.raised
                                        },
                                    );
                                    ui.painter().text(
                                        key_rect.center(),
                                        egui::Align2::CENTER_CENTER,
                                        label,
                                        egui::FontId::proportional(font_size),
                                        if selected { selected_fg } else { colors.text },
                                    );
                                }
                            });
                        }
                    });
            });
    }
}

#[cfg(target_os = "android")]
fn contrast_text(bg: egui::Color32) -> egui::Color32 {
    let luma =
        (u16::from(bg.r()) * 299 + u16::from(bg.g()) * 587 + u16::from(bg.b()) * 114) / 1000;
    if luma > 140 {
        egui::Color32::BLACK
    } else {
        egui::Color32::WHITE
    }
}

fn key_event(key: egui::Key) -> egui::Event {
    egui::Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: egui::Modifiers::NONE,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Event, Key, RawInput};

    #[test]
    fn select_opens_only_for_a_focused_editor() {
        let ctx = egui::Context::default();
        let mut keyboard = TvKeyboard::default();
        let mut password = String::new();
        for editor in [true, false] {
            let mut output = ctx.run_ui(RawInput::default(), |ui| {
                let field = ui.add(egui::TextEdit::singleline(&mut password).password(true));
                let button = ui.button("Sign in");
                if editor {
                    field.request_focus();
                } else {
                    button.request_focus();
                }
            });
            output.textures_delta.clear();
            assert!(ctx.egui_wants_keyboard_input());
            let mut input = RawInput {
                events: vec![key_event(Key::Enter)],
                ..Default::default()
            };
            keyboard.input(&mut input, ctx.text_edit_focused());
            assert_eq!(keyboard.open, editor);
            assert_eq!(input.events.is_empty(), editor);
        }
    }

    #[test]
    fn remote_types_into_the_focused_editor() {
        let mut keyboard = TvKeyboard::default();
        let mut input = RawInput {
            events: [Key::Enter, Key::ArrowDown, Key::Enter, Key::Escape]
                .into_iter()
                .map(key_event)
                .collect(),
            ..Default::default()
        };
        keyboard.input(&mut input, true);
        assert_eq!(input.events, [Event::Text("q".to_owned())]);
        assert!(!keyboard.open);
    }

    #[test]
    fn closed_keyboard_preserves_back_and_moves_focus_from_editor() {
        let mut keyboard = TvKeyboard::default();
        let mut input = RawInput {
            events: vec![key_event(Key::ArrowUp), key_event(Key::Escape)],
            ..Default::default()
        };
        keyboard.input(&mut input, true);
        assert!(matches!(
            &input.events[0],
            Event::Key { key: Key::Tab, modifiers, .. } if modifiers.shift
        ));
        assert_eq!(input.events[1], key_event(Key::Escape));
    }
}
