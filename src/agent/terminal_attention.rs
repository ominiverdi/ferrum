use super::{set_terminal_title, update_turn_terminal_title};
use rustyline::{
    Cmd, ConditionalEventHandler, Event as ReadlineEvent, EventContext, KeyCode as ReadlineKeyCode,
    Modifiers as ReadlineModifiers, RepeatCount,
};
use std::sync::{Mutex, MutexGuard};

#[derive(Debug)]
struct TerminalAttentionState {
    title: String,
    starred: bool,
}

impl TerminalAttentionState {
    const fn new() -> Self {
        Self {
            title: String::new(),
            starred: false,
        }
    }

    fn reset_title(&mut self, title: &str) {
        self.title = title.to_string();
        self.starred = false;
    }

    fn begin_turn(&mut self, title: &str) {
        self.reset_title(title);
    }

    fn finish_turn(&mut self, title: &str) {
        self.title = title.to_string();
        self.starred = true;
    }

    fn clear_star(&mut self) -> Option<String> {
        if !self.starred {
            return None;
        }
        self.starred = false;
        Some(self.title.clone())
    }
}

static TERMINAL_ATTENTION: Mutex<TerminalAttentionState> =
    Mutex::new(TerminalAttentionState::new());

fn lock_terminal_attention() -> MutexGuard<'static, TerminalAttentionState> {
    TERMINAL_ATTENTION
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

pub(super) struct TerminalAttentionSessionGuard;

impl TerminalAttentionSessionGuard {
    pub(super) fn new() -> Self {
        lock_terminal_attention().starred = false;
        Self
    }
}

impl Drop for TerminalAttentionSessionGuard {
    fn drop(&mut self) {
        let title = {
            let mut attention = lock_terminal_attention();
            attention.starred = false;
            attention.title.clone()
        };
        let _ = set_terminal_title(&title, false);
    }
}

pub(super) fn reset_terminal_attention_title(title: &str) {
    lock_terminal_attention().reset_title(title);
}

fn clear_terminal_attention_star() {
    let title = lock_terminal_attention().clear_star();
    if let Some(title) = title {
        update_turn_terminal_title(true, &title, false);
    }
}

pub(super) fn begin_turn_terminal_title(interactive: bool, title: &str, turn_active: &mut bool) {
    if !interactive {
        return;
    }
    if *turn_active {
        // A model-bound ! command joins its already-open turn.
        lock_terminal_attention().reset_title(title);
        return;
    }
    lock_terminal_attention().begin_turn(title);
    *turn_active = true;
    update_turn_terminal_title(true, title, false);
}

pub(super) fn finish_turn_terminal_title(interactive: bool, title: &str, turn_active: &mut bool) {
    if !interactive {
        return;
    }
    lock_terminal_attention().finish_turn(title);
    *turn_active = false;
    update_turn_terminal_title(true, title, true);
}

#[derive(Clone, Copy, Debug, Default)]
pub(super) struct TerminalAttentionInputHandler;

impl ConditionalEventHandler for TerminalAttentionInputHandler {
    fn handle(
        &self,
        event: &ReadlineEvent,
        _repeat: RepeatCount,
        positive: bool,
        _context: &EventContext<'_>,
    ) -> Option<Cmd> {
        if positive && readline_event_inserts_text(event) {
            clear_terminal_attention_star();
        }
        // Preserve rustyline's normal behavior for every key.
        None
    }
}

fn readline_event_inserts_text(event: &ReadlineEvent) -> bool {
    let ReadlineEvent::KeySeq(keys) = event else {
        return false;
    };
    let [key] = keys.as_slice() else {
        return false;
    };
    if key
        .1
        .intersects(ReadlineModifiers::CTRL | ReadlineModifiers::ALT)
    {
        return false;
    }
    match key.0 {
        ReadlineKeyCode::Char(character) => !character.is_control(),
        ReadlineKeyCode::BracketedPasteStart => true,
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rustyline::KeyEvent as ReadlineKeyEvent;

    #[test]
    fn completed_turn_stars_title_until_text_is_inserted() {
        let mut attention = TerminalAttentionState::new();
        attention.begin_turn("Demo");
        attention.finish_turn("Demo");

        assert!(attention.starred);
        assert_eq!(attention.clear_star().as_deref(), Some("Demo"));
        assert!(!attention.starred);
        assert_eq!(attention.clear_star(), None);
    }

    #[test]
    fn beginning_another_turn_clears_the_previous_star() {
        let mut attention = TerminalAttentionState::new();
        attention.begin_turn("Demo");
        attention.finish_turn("Demo");
        assert!(attention.starred);

        attention.begin_turn("Demo");

        assert!(!attention.starred);
    }

    #[test]
    fn readline_input_handler_accepts_only_inserted_text() {
        assert!(readline_event_inserts_text(&ReadlineEvent::from(
            ReadlineKeyEvent::from('x')
        )));
        assert!(readline_event_inserts_text(&ReadlineEvent::from(
            ReadlineKeyEvent::from(' ')
        )));
        assert!(readline_event_inserts_text(&ReadlineEvent::from(
            ReadlineKeyEvent::new('A', ReadlineModifiers::SHIFT)
        )));
        assert!(readline_event_inserts_text(&ReadlineEvent::from(
            ReadlineKeyEvent(
                ReadlineKeyCode::BracketedPasteStart,
                ReadlineModifiers::NONE
            )
        )));

        for event in [
            ReadlineEvent::from(ReadlineKeyEvent::alt('x')),
            ReadlineEvent::from(ReadlineKeyEvent::ctrl('x')),
            ReadlineEvent::from(ReadlineKeyEvent(
                ReadlineKeyCode::Backspace,
                ReadlineModifiers::NONE,
            )),
            ReadlineEvent::from(ReadlineKeyEvent(
                ReadlineKeyCode::Delete,
                ReadlineModifiers::NONE,
            )),
            ReadlineEvent::from(ReadlineKeyEvent(
                ReadlineKeyCode::Left,
                ReadlineModifiers::NONE,
            )),
            ReadlineEvent::from(ReadlineKeyEvent(
                ReadlineKeyCode::Enter,
                ReadlineModifiers::NONE,
            )),
            ReadlineEvent::from(ReadlineKeyEvent(
                ReadlineKeyCode::Tab,
                ReadlineModifiers::NONE,
            )),
            ReadlineEvent::from(ReadlineKeyEvent(
                ReadlineKeyCode::Char('\n'),
                ReadlineModifiers::NONE,
            )),
            ReadlineEvent::Any,
        ] {
            assert!(!readline_event_inserts_text(&event), "{event:?}");
        }
    }
}
