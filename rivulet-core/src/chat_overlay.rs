//! Chat overlay renderer: the bounded chat list as a compositor frame.
//!
//! A [`crate::SourceKind::Chat`] scene layer has no capture
//! and no browser surface; its pixels are the chat dock's newest messages. This
//! module turns those messages into one RGBA frame, which the caller attaches
//! to the layer exactly like a capture or browser frame — so the encoder, the
//! headless renderer and the Live picture all composite the same pixels.
//!
//! The renderer is deliberately self-contained: a built-in 5x7 bitmap font,
//! uppercase, no font file, no platform text API. That keeps the overlay
//! deterministic and identical on every machine, which is what lets the parity
//! tests compare it byte for byte. The cost is honest and documented: no
//! emotes, no lowercase, and any character outside the font renders as `?`.
//!
//! The panel is opaque by default: a dark panel with light text. A lower
//! [`crate::chat_overlay::ChatOverlaySettings::panel_opacity`] writes the panel's
//! alpha instead, and
//! the compositor blends it over the scene with the same straight-alpha path it
//! uses for a layer's opacity — so the encoded frame and the Live picture agree
//! on the translucency.

use crate::twitch_chat::ChatMessage;
use crate::SnapshotFrame;

/// Width of one glyph cell, in font pixels (5 columns plus one gap).
const CELL_WIDTH: u32 = 6;
/// Height of one text line, in font pixels (7 rows plus two for leading).
const CELL_HEIGHT: u32 = 9;

/// How many messages one overlay shows by default.
pub const DEFAULT_MAX_LINES: usize = 8;

/// Smallest font scale the settings offer (one frame pixel per font pixel).
pub const MIN_FONT_SCALE: u32 = 1;
/// Largest font scale the settings offer; bigger stops fitting the panel.
pub const MAX_FONT_SCALE: u32 = 6;
/// Fewest messages the settings offer.
pub const MIN_LINES: usize = 1;
/// Most messages the settings offer; more than this no panel can show legibly.
pub const MAX_LINES: usize = 20;

/// The user-facing overlay settings, persisted with the app state.
///
/// Kept apart from [`ChatOverlayStyle`], which also carries colours: the stored
/// shape is only what the settings UI edits — three numbers with documented
/// ranges — so a config cannot smuggle in a colour that drifts from the panel's
/// own contract.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct ChatOverlaySettings {
    /// Font scale: one font pixel becomes `font_scale` frame pixels.
    pub font_scale: u32,
    /// Newest messages kept on the panel.
    pub max_lines: usize,
    /// Panel opacity in percent; `0` shows only the text, `100` the full panel.
    pub panel_opacity: u8,
}

impl Default for ChatOverlaySettings {
    fn default() -> Self {
        Self {
            font_scale: 3,
            max_lines: DEFAULT_MAX_LINES,
            panel_opacity: 100,
        }
    }
}

impl ChatOverlaySettings {
    /// These settings with every field inside its documented range.
    ///
    /// A hand-edited or older config can carry anything; the renderer must not
    /// receive a scale of zero (the layout divides by it) or an opacity above
    /// 100 (which would make the alpha arithmetic wrap).
    pub fn clamped(self) -> Self {
        Self {
            font_scale: self.font_scale.clamp(MIN_FONT_SCALE, MAX_FONT_SCALE),
            max_lines: self.max_lines.clamp(MIN_LINES, MAX_LINES),
            panel_opacity: self.panel_opacity.min(100),
        }
    }

    /// The renderer style these settings describe.
    pub fn style(self) -> ChatOverlayStyle {
        let settings = self.clamped();
        let mut style = ChatOverlayStyle {
            scale: settings.font_scale,
            max_lines: settings.max_lines,
            ..ChatOverlayStyle::default()
        };
        style.background[3] = (u16::from(settings.panel_opacity) * 255 / 100) as u8;
        style
    }
}

/// Look and size of a chat overlay frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChatOverlayStyle {
    /// Font scale: one font pixel becomes `scale` x `scale` frame pixels.
    pub scale: u32,
    /// Newest messages kept; older ones are dropped before wrapping.
    pub max_lines: usize,
    /// Panel colour, including alpha. The renderer writes it unpremultiplied
    /// and opaque by default.
    pub background: [u8; 4],
    /// Message text colour.
    pub text: [u8; 4],
    /// Sender-name colour.
    pub name: [u8; 4],
}

impl Default for ChatOverlayStyle {
    fn default() -> Self {
        Self {
            scale: 3,
            max_lines: DEFAULT_MAX_LINES,
            background: [10, 12, 16, 255],
            text: [235, 238, 242, 255],
            name: [120, 200, 255, 255],
        }
    }
}

/// Render the newest `style.max_lines` messages into an RGBA frame.
///
/// Returns `None` for a zero-sized frame, which no layer can paint. An empty
/// list still renders the panel: the layer is visible on air, so an empty
/// chat must look like an empty panel rather than like a missing layer.
pub fn render(
    messages: &[ChatMessage],
    width: u32,
    height: u32,
    style: ChatOverlayStyle,
) -> Option<SnapshotFrame> {
    if width == 0 || height == 0 {
        return None;
    }
    let mut pixels = Vec::with_capacity((width * height * 4) as usize);
    for _ in 0..width * height {
        pixels.extend_from_slice(&style.background);
    }

    let scale = style.scale.max(1);
    let padding = CELL_HEIGHT * scale / 2;
    let usable_width = width.saturating_sub(2 * padding);
    let usable_height = height.saturating_sub(2 * padding);
    let columns = (usable_width / (CELL_WIDTH * scale)) as usize;
    let line_pitch = CELL_HEIGHT * scale;
    let rows = (usable_height / line_pitch) as usize;
    if columns == 0 || rows == 0 {
        return SnapshotFrame::new(width, height, pixels);
    }

    let lines = layout(messages, style.max_lines, columns);
    let first = lines.len().saturating_sub(rows);

    {
        let mut canvas = Canvas {
            pixels: &mut pixels,
            width,
            height,
        };
        for (row, line) in lines[first..].iter().enumerate() {
            let y = padding + row as u32 * line_pitch;
            let mut x = padding;
            if let Some(name) = &line.name {
                x = canvas.text(x, y, scale, name, style.name);
                x = canvas.text(x, y, scale, ": ", style.text);
            }
            canvas.text(x, y, scale, &line.text, style.text);
        }
    }

    SnapshotFrame::new(width, height, pixels)
}

/// One rendered line: the sender on the message's first line, then wrapped
/// continuations without a name.
struct Line {
    name: Option<String>,
    text: String,
}

/// Wrap the newest messages into lines of at most `columns` characters.
fn layout(messages: &[ChatMessage], max_lines: usize, columns: usize) -> Vec<Line> {
    let mut lines = Vec::new();
    for message in messages {
        let text: String = message
            .text
            .chars()
            .map(|c| {
                if c.is_ascii() {
                    c.to_ascii_uppercase()
                } else {
                    '?'
                }
            })
            .collect();
        let name: String = message
            .user
            .chars()
            .map(|c| {
                if c.is_ascii() {
                    c.to_ascii_uppercase()
                } else {
                    '?'
                }
            })
            .collect();
        let name_columns = name.chars().count() + 2;
        let mut first = true;
        for (index, piece) in wrap(&text, columns.saturating_sub(name_columns).max(1))
            .into_iter()
            .enumerate()
        {
            let _ = index;
            lines.push(Line {
                name: first.then(|| name.clone()),
                text: piece,
            });
            first = false;
        }
    }
    if lines.len() > max_lines {
        lines.drain(..lines.len() - max_lines);
    }
    lines
}

/// Split `text` into lines of at most `columns` characters, breaking on spaces
/// where possible and mid-word only when a single word is longer than a line.
fn wrap(text: &str, columns: usize) -> Vec<String> {
    if text.is_empty() {
        return vec![String::new()];
    }
    let mut lines = Vec::new();
    let mut current = String::new();
    for word in text.split(' ') {
        let word_columns = word.chars().count();
        let current_columns = current.chars().count();
        let separator = usize::from(!current.is_empty());
        if current_columns + separator + word_columns <= columns {
            if separator == 1 {
                current.push(' ');
            }
            current.push_str(word);
            continue;
        }
        if !current.is_empty() {
            lines.push(std::mem::take(&mut current));
        }
        if word_columns <= columns {
            current.push_str(word);
            continue;
        }
        // A single word longer than a line: hard-break it so it cannot push the
        // rest of the message off the panel.
        let mut chunk = String::new();
        for character in word.chars() {
            if chunk.chars().count() == columns {
                lines.push(std::mem::take(&mut chunk));
            }
            chunk.push(character);
        }
        current = chunk;
    }
    if !current.is_empty() || lines.is_empty() {
        lines.push(current);
    }
    lines
}

/// The frame being painted, so the drawing helpers stay small.
struct Canvas<'a> {
    pixels: &'a mut [u8],
    width: u32,
    height: u32,
}

impl Canvas<'_> {
    fn put(&mut self, x: u32, y: u32, colour: [u8; 4]) {
        if x >= self.width || y >= self.height {
            return;
        }
        let offset = ((y * self.width + x) * 4) as usize;
        self.pixels[offset..offset + 4].copy_from_slice(&colour);
    }

    /// Draw `text` at `(x, y)` and return the x coordinate after the last glyph.
    fn text(&mut self, x: u32, y: u32, scale: u32, text: &str, colour: [u8; 4]) -> u32 {
        let mut cursor = x;
        for character in text.chars() {
            self.glyph(cursor, y, scale, character, colour);
            cursor += CELL_WIDTH * scale;
        }
        cursor
    }

    fn glyph(&mut self, x: u32, y: u32, scale: u32, character: char, colour: [u8; 4]) {
        if character == ' ' {
            return;
        }
        for (row, line) in glyph(character).iter().enumerate() {
            for (column, pixel) in line.chars().enumerate() {
                if pixel != '#' {
                    continue;
                }
                for dy in 0..scale {
                    for dx in 0..scale {
                        self.put(
                            x + column as u32 * scale + dx,
                            y + row as u32 * scale + dy,
                            colour,
                        );
                    }
                }
            }
        }
    }
}

/// The 5x7 glyph for `character`, or the `?` glyph when the font has none.
///
/// Lowercase is folded to uppercase by the caller; anything non-ASCII becomes
/// `?` before it reaches this table.
fn glyph(character: char) -> [&'static str; 7] {
    match character {
        'A' => [
            ".###.", "#...#", "#...#", "#####", "#...#", "#...#", "#...#",
        ],
        'B' => [
            "####.", "#...#", "#...#", "####.", "#...#", "#...#", "####.",
        ],
        'C' => [
            ".####", "#....", "#....", "#....", "#....", "#....", ".####",
        ],
        'D' => [
            "####.", "#...#", "#...#", "#...#", "#...#", "#...#", "####.",
        ],
        'E' => [
            "#####", "#....", "#....", "####.", "#....", "#....", "#####",
        ],
        'F' => [
            "#####", "#....", "#....", "####.", "#....", "#....", "#....",
        ],
        'G' => [
            ".###.", "#...#", "#....", "#.###", "#...#", "#...#", ".###.",
        ],
        'H' => [
            "#...#", "#...#", "#...#", "#####", "#...#", "#...#", "#...#",
        ],
        'I' => [
            "#####", "..#..", "..#..", "..#..", "..#..", "..#..", "#####",
        ],
        'J' => [
            "..###", "...#.", "...#.", "...#.", "...#.", "#..#.", ".##..",
        ],
        'K' => [
            "#...#", "#..#.", "#.#..", "##...", "#.#..", "#..#.", "#...#",
        ],
        'L' => [
            "#....", "#....", "#....", "#....", "#....", "#....", "#####",
        ],
        'M' => [
            "#...#", "##.##", "#.#.#", "#...#", "#...#", "#...#", "#...#",
        ],
        'N' => [
            "#...#", "##..#", "#.#.#", "#..##", "#...#", "#...#", "#...#",
        ],
        'O' => [
            ".###.", "#...#", "#...#", "#...#", "#...#", "#...#", ".###.",
        ],
        'P' => [
            "####.", "#...#", "#...#", "####.", "#....", "#....", "#....",
        ],
        'Q' => [
            ".###.", "#...#", "#...#", "#...#", "#.#.#", "#..#.", ".##.#",
        ],
        'R' => [
            "####.", "#...#", "#...#", "####.", "#.#..", "#..#.", "#...#",
        ],
        'S' => [
            ".####", "#....", "#....", ".###.", "....#", "....#", "####.",
        ],
        'T' => [
            "#####", "..#..", "..#..", "..#..", "..#..", "..#..", "..#..",
        ],
        'U' => [
            "#...#", "#...#", "#...#", "#...#", "#...#", "#...#", ".###.",
        ],
        'V' => [
            "#...#", "#...#", "#...#", "#...#", ".#.#.", ".#.#.", "..#..",
        ],
        'W' => [
            "#...#", "#...#", "#...#", "#.#.#", "#.#.#", "##.##", "#...#",
        ],
        'X' => [
            "#...#", "#...#", ".#.#.", "..#..", ".#.#.", "#...#", "#...#",
        ],
        'Y' => [
            "#...#", "#...#", ".#.#.", "..#..", "..#..", "..#..", "..#..",
        ],
        'Z' => [
            "#####", "....#", "...#.", "..#..", ".#...", "#....", "#####",
        ],
        '0' => [
            ".###.", "#...#", "#..##", "#.#.#", "##..#", "#...#", ".###.",
        ],
        '1' => [
            "..#..", ".##..", "..#..", "..#..", "..#..", "..#..", ".###.",
        ],
        '2' => [
            ".###.", "#...#", "....#", "...#.", "..#..", ".#...", "#####",
        ],
        '3' => [
            "####.", "....#", "....#", ".###.", "....#", "....#", "####.",
        ],
        '4' => [
            "...#.", "..##.", ".#.#.", "#..#.", "#####", "...#.", "...#.",
        ],
        '5' => [
            "#####", "#....", "####.", "....#", "....#", "#...#", ".###.",
        ],
        '6' => [
            ".###.", "#....", "#....", "####.", "#...#", "#...#", ".###.",
        ],
        '7' => [
            "#####", "....#", "...#.", "..#..", ".#...", ".#...", ".#...",
        ],
        '8' => [
            ".###.", "#...#", "#...#", ".###.", "#...#", "#...#", ".###.",
        ],
        '9' => [
            ".###.", "#...#", "#...#", ".####", "....#", "....#", ".###.",
        ],
        '.' => [
            ".....", ".....", ".....", ".....", ".....", ".##..", ".##..",
        ],
        ',' => [
            ".....", ".....", ".....", ".....", ".##..", ".##..", ".#...",
        ],
        ':' => [
            ".....", ".##..", ".##..", ".....", ".##..", ".##..", ".....",
        ],
        '!' => [
            "..#..", "..#..", "..#..", "..#..", "..#..", ".....", "..#..",
        ],
        '\'' => [
            "..#..", "..#..", ".....", ".....", ".....", ".....", ".....",
        ],
        '-' => [
            ".....", ".....", ".....", "#####", ".....", ".....", ".....",
        ],
        '_' => [
            ".....", ".....", ".....", ".....", ".....", ".....", "#####",
        ],
        '/' => [
            "....#", "....#", "...#.", "..#..", ".#...", "#....", "#....",
        ],
        '(' => [
            "...#.", "..#..", ".#...", ".#...", ".#...", "..#..", "...#.",
        ],
        ')' => [
            ".#...", "..#..", "...#.", "...#.", "...#.", "..#..", ".#...",
        ],
        '#' => [
            ".#.#.", ".#.#.", "#####", ".#.#.", "#####", ".#.#.", ".#.#.",
        ],
        '@' => [
            ".###.", "#...#", "#.###", "#.#.#", "#.###", "#....", ".###.",
        ],
        '+' => [
            ".....", "..#..", "..#..", "#####", "..#..", "..#..", ".....",
        ],
        '*' => [
            ".....", "#.#.#", ".###.", "#####", ".###.", "#.#.#", ".....",
        ],
        '%' => [
            "##..#", "##.#.", "..#..", ".#...", "#..##", "#..##", ".....",
        ],
        '&' => [
            ".##..", "#..#.", "#.#..", ".#...", "#.#.#", "#..#.", ".##.#",
        ],
        '<' => [
            "...#.", "..#..", ".#...", "#....", ".#...", "..#..", "...#.",
        ],
        '>' => [
            ".#...", "..#..", "...#.", "....#", "...#.", "..#..", ".#...",
        ],
        '[' => [
            ".###.", ".#...", ".#...", ".#...", ".#...", ".#...", ".###.",
        ],
        ']' => [
            ".###.", "...#.", "...#.", "...#.", "...#.", "...#.", ".###.",
        ],
        '=' => [
            ".....", ".....", "#####", ".....", "#####", ".....", ".....",
        ],
        '"' => [
            ".#.#.", ".#.#.", ".....", ".....", ".....", ".....", ".....",
        ],
        _ => [
            ".###.", "#...#", "....#", "...#.", "..#..", ".....", "..#..",
        ],
    }
}

/// Width in frame pixels the font needs for `columns` characters at `scale`.
///
/// Exposed so a caller can size a layer to the text it will show instead of
/// guessing the padding.
pub fn text_width(columns: usize, scale: u32) -> u32 {
    columns as u32 * CELL_WIDTH * scale.max(1)
}

/// Height in frame pixels the font needs for `lines` lines at `scale`.
pub fn text_height(lines: usize, scale: u32) -> u32 {
    lines as u32 * CELL_HEIGHT * scale.max(1)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chat::ChatPlatform;

    fn message(user: &str, text: &str) -> ChatMessage {
        ChatMessage {
            user: user.to_string(),
            text: text.to_string(),
            action: false,
            color: None,
            badges: Vec::new(),
            broadcaster: false,
            id: None,
            timestamp: 0,
            platform: Some(ChatPlatform::Twitch),
            source_room_id: None,
        }
    }

    fn lit_pixels(frame: &SnapshotFrame, colour: [u8; 4]) -> usize {
        frame
            .rgba
            .as_chunks::<4>()
            .0
            .iter()
            .filter(|pixel| pixel == &&colour)
            .count()
    }

    #[test]
    fn a_message_renders_glyph_pixels_into_the_panel() {
        let style = ChatOverlayStyle::default();
        let frame =
            render(&[message("viewer", "hello")], 480, 120, style).expect("the frame has a size");
        assert_eq!((frame.width, frame.height), (480, 120));
        assert!(
            lit_pixels(&frame, style.text) > 20,
            "the message text must be drawn"
        );
        assert!(
            lit_pixels(&frame, style.name) > 20,
            "the sender name must be drawn in its own colour"
        );
        assert!(
            lit_pixels(&frame, style.background) > 480 * 120 / 2,
            "the panel must stay mostly background"
        );
    }

    #[test]
    fn an_empty_list_renders_an_empty_panel() {
        let style = ChatOverlayStyle::default();
        let frame = render(&[], 320, 80, style).expect("the frame has a size");
        assert_eq!(lit_pixels(&frame, style.text), 0);
        assert_eq!(lit_pixels(&frame, style.name), 0);
        assert_eq!(lit_pixels(&frame, style.background), 320 * 80);
    }

    #[test]
    fn only_the_newest_messages_fit() {
        // The dock keeps a bounded list; the overlay shows the tail of it, and
        // the oldest message must not reappear in a frame that has no room.
        let style = ChatOverlayStyle {
            scale: 1,
            max_lines: 2,
            ..ChatOverlayStyle::default()
        };
        let messages = [
            message("old", "first"),
            message("mid", "second"),
            message("new", "third"),
        ];
        let frame = render(&messages, 200, 60, style).expect("the frame has a size");
        // "OLD" would only be drawn if the oldest message survived the bound;
        // compare against a frame built from the newest two.
        let expected = render(&messages[1..], 200, 60, style).expect("the frame has a size");
        assert_eq!(frame.rgba, expected.rgba);
    }

    #[test]
    fn a_zero_sized_frame_is_refused() {
        assert!(render(&[message("a", "b")], 0, 40, ChatOverlayStyle::default()).is_none());
        assert!(render(&[message("a", "b")], 40, 0, ChatOverlayStyle::default()).is_none());
    }

    #[test]
    fn non_ascii_text_falls_back_to_the_question_glyph() {
        let style = ChatOverlayStyle {
            scale: 1,
            max_lines: 1,
            ..ChatOverlayStyle::default()
        };
        let ascii = render(&[message("a", "?")], 120, 40, style).expect("frame");
        let non_ascii = render(&[message("a", "😀")], 120, 40, style).expect("frame");
        assert_eq!(ascii.rgba, non_ascii.rgba);
    }

    #[test]
    fn settings_map_onto_the_style_and_clamp() {
        let style = ChatOverlaySettings {
            font_scale: 4,
            max_lines: 3,
            panel_opacity: 50,
        }
        .style();
        assert_eq!((style.scale, style.max_lines), (4, 3));
        assert_eq!(style.background[3], 127);
        assert_eq!(
            style.text,
            ChatOverlayStyle::default().text,
            "the settings must not touch the colours"
        );

        let clamped = ChatOverlaySettings {
            font_scale: 0,
            max_lines: 0,
            panel_opacity: 200,
        }
        .clamped();
        assert_eq!(
            (clamped.font_scale, clamped.max_lines, clamped.panel_opacity),
            (MIN_FONT_SCALE, MIN_LINES, 100)
        );
    }

    #[test]
    fn a_transparent_panel_keeps_the_text_visible() {
        // 0 % hides the panel, not the chat: the text stays fully opaque so the
        // layer is still readable over the scene.
        let style = ChatOverlaySettings {
            panel_opacity: 0,
            ..ChatOverlaySettings::default()
        }
        .style();
        let frame = render(&[message("viewer", "hello")], 240, 80, style).expect("frame");
        assert!(
            frame
                .rgba
                .as_chunks::<4>()
                .0
                .iter()
                .all(|pixel| pixel[3] == 0 || pixel[3] == 255),
            "the panel is transparent and the text opaque, nothing in between"
        );
        assert!(lit_pixels(&frame, style.text) > 0, "the text must remain");
    }

    #[test]
    fn the_text_helpers_match_the_renderer_pitch() {
        assert_eq!(text_width(4, 2), 4 * 6 * 2);
        assert_eq!(text_height(3, 2), 3 * 9 * 2);
    }
}
