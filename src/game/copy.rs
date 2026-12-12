//! Right-click copies text, so nothing on screen has to be retyped: over a panel (the log, the
//! Neighbourhood ledger, the Guide, Settings, a seed card) its whole text; elsewhere whatever the
//! hover box shows (a leaf, a node, a neighbour, the soil). A right-drag still turns the camera:
//! only a click that barely moves copies. A short note says what was copied.

use super::widgets::Panel;
use super::Toast;
use bevy::clipboard::Clipboard;
use bevy::input::mouse::AccumulatedMouseMotion;
use bevy::prelude::*;
use bevy::ui::RelativeCursorPosition;

pub struct CopyPlugin;

impl Plugin for CopyPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, right_click_copy);
    }
}

/// Ctrl+V into a text box: the clipboard's text, first line only, control characters dropped,
/// up to `max` characters in all. Returns false if the clipboard held no text.
pub fn paste_into(name: &mut String, max: usize, clipboard: &mut Clipboard) -> bool {
    let mut read = clipboard.fetch_text();
    let Some(Ok(text)) = read.poll_result() else { return false };
    for ch in text.lines().next().unwrap_or("").chars().filter(|c| !c.is_control()) {
        if name.chars().count() >= max {
            break;
        }
        name.push(ch);
    }
    true
}

/// Whether a key press is Ctrl plus this letter.
pub fn ctrl_letter(key: &bevy::input::keyboard::Key, ctrl: bool, letter: char) -> bool {
    ctrl && matches!(key, bevy::input::keyboard::Key::Character(s) if s.eq_ignore_ascii_case(&letter.to_string()))
}

/// Text that right-click copies even though it is not a Panel (seed cards, the hover box).
#[derive(Component)]
pub struct Copyable;

/// A right-click that moves the mouse more than this (pixels) is a camera turn, not a copy.
const CLICK_SLOP: f32 = 6.0;

#[derive(Default)]
struct Press {
    down: bool,
    moved: f32,
}

type TextParts<'a> = (Option<&'a Text>, Option<&'a TextSpan>, Option<&'a Children>, Option<&'a Node>, Option<&'a InheritedVisibility>);

/// All the text under a node, laid out as on screen: items of a row side by side, items of a
/// column on lines of their own. Hidden parts are left out.
pub fn gather_text(e: Entity, q: &Query<TextParts>) -> String {
    let Ok((text, span, children, node, vis)) = q.get(e) else { return String::new() };
    if vis.is_some_and(|v| !v.get()) || node.is_some_and(|n| n.display == Display::None) {
        return String::new();
    }
    if let Some(t) = text {
        // A text and its spans make one run of words.
        let mut s = t.0.clone();
        if let Some(ch) = children {
            for c in ch.iter() {
                s.push_str(&gather_spans(c, q));
            }
        }
        return s.trim_end().to_string();
    }
    if let Some(sp) = span {
        return sp.0.clone();
    }
    let Some(ch) = children else { return String::new() };
    let parts: Vec<String> = ch.iter().map(|c| gather_text(c, q)).filter(|s| !s.trim().is_empty()).collect();
    let column = node.is_some_and(|n| matches!(n.flex_direction, FlexDirection::Column | FlexDirection::ColumnReverse));
    parts.join(if column { "\n" } else { "  " })
}

fn gather_spans(e: Entity, q: &Query<TextParts>) -> String {
    let Ok((_, span, children, _, _)) = q.get(e) else { return String::new() };
    let mut s = span.map(|t| t.0.clone()).unwrap_or_default();
    if let Some(ch) = children {
        for c in ch.iter() {
            s.push_str(&gather_spans(c, q));
        }
    }
    s
}

#[allow(clippy::too_many_arguments)]
fn right_click_copy(
    buttons: Res<ButtonInput<MouseButton>>,
    motion: Res<AccumulatedMouseMotion>,
    mut press: Local<Press>,
    panels: Query<(Entity, &RelativeCursorPosition, &ComputedNode, Option<&InheritedVisibility>), Or<(With<Panel>, With<Copyable>)>>,
    tip: Query<(Entity, &InheritedVisibility), With<super::ui::TooltipBox>>,
    texts: Query<TextParts>,
    mut clipboard: ResMut<Clipboard>,
    mut toast: ResMut<Toast>,
) {
    if buttons.just_pressed(MouseButton::Right) {
        *press = Press { down: true, moved: 0.0 };
    }
    if press.down {
        press.moved += motion.delta.length();
    }
    if !buttons.just_released(MouseButton::Right) || !press.down {
        return;
    }
    press.down = false;
    if press.moved > CLICK_SLOP {
        return;
    }
    // The smallest panel under the mouse is the innermost one.
    let over = panels
        .iter()
        .filter(|(_, rel, _, vis)| rel.cursor_over() && vis.is_none_or(|v| v.get()))
        .min_by(|a, b| {
            let (sa, sb) = (a.2.size(), b.2.size());
            (sa.x * sa.y).total_cmp(&(sb.x * sb.y))
        })
        .map(|(e, ..)| e);
    let (text, what) = match over {
        Some(e) => (gather_text(e, &texts), "this panel's text"),
        None => match tip.iter().find(|(_, v)| v.get()) {
            Some((e, _)) => (gather_text(e, &texts), "the hover text"),
            None => return,
        },
    };
    if text.trim().is_empty() {
        return;
    }
    match clipboard.set_text(text) {
        Ok(()) => {
            toast.text = format!("Copied {what}.");
            toast.timer = 2.0;
        }
        Err(e) => {
            warn!("copy to the clipboard failed: {e}");
            toast.text = "Could not reach the clipboard.".into();
            toast.timer = 3.0;
        }
    }
}
