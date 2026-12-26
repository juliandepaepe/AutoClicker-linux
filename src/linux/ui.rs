//! The contents of the window: what is drawn where, and what clicks and keys do. Knows nothing about X11.
use super::canvas::{Canvas, Color, Rect};
use crate::app::App;
use crate::settings::{BUTTONS, HOLD, HOTKEYS, NUMBERS};

pub const WIDTH: f32 = 330.0;
pub const HEIGHT: f32 = 318.0;
const TEXT: f32 = 12.5;
const FIELD_X: f32 = 210.0;
const FIELD_W: f32 = 106.0;
const ARROWS_W: f32 = 20.0;
const ITEM_H: f32 = 22.0;
const BUTTON: usize = 4; // the widgets: 0-3 numbers, then these
const HOTKEY: usize = 5;
const START: usize = 6;
const WIDGETS: usize = 7;

struct Theme {
    window: Color,
    field: Color,
    text: Color,
    faint: Color,
    line: Color,
    accent: Color,
    hover: Color,
    selection: Color,
}
const LIGHT: Theme = Theme { window: 0xf3f4f6, field: 0xffffff, text: 0x1f2328, faint: 0x9aa0a8, line: 0xb9bfc7, accent: 0x2b6cb0, hover: 0x3a7fc8, selection: 0xbcd8f5 };
const DARK: Theme = Theme { window: 0x25282d, field: 0x1a1c20, text: 0xe8eaed, faint: 0x7b828b, line: 0x4c525b, accent: 0x2b6cb0, hover: 0x3a7fc8, selection: 0x2d5580 };
const STOP: Color = 0xc0392b;
const STOP_HOVER: Color = 0xd24b3d;

pub enum Key {
    Char(char),
    Backspace,
    Delete,
    Left,
    Right,
    Home,
    End,
    Up,
    Down,
    Tab { back: bool },
    Enter,
    Space,
    Escape,
}

pub struct Ui {
    theme: Theme,
    focus: usize,
    /// Text being typed in the focused number.
    edit: Option<String>,
    caret: usize,
    select_all: bool,
    /// The open list, and the highlighted item in it.
    open: Option<(usize, usize)>,
    mouse: (f32, f32),
}

fn row(i: usize) -> Rect {
    Rect::new(FIELD_X, 14.0 + 32.0 * i as f32, FIELD_W, 25.0)
}
const START_RECT: Rect = Rect::new(14.0, 210.0, WIDTH - 28.0, 34.0);

fn items(widget: usize) -> &'static [&'static str] {
    if widget == BUTTON { &BUTTONS } else { &HOTKEYS }
}

fn list_rect(widget: usize) -> Rect {
    let (r, h) = (row(widget), items(widget).len() as f32 * ITEM_H + 4.0);
    let y = if r.y + r.h + h <= HEIGHT - 4.0 { r.y + r.h } else { (HEIGHT - h) / 2.0 };
    Rect::new(r.x, y, r.w, h)
}

fn item_at(widget: usize, p: (f32, f32)) -> Option<usize> {
    let l = list_rect(widget).inset(2.0);
    l.contains(p).then(|| (((p.1 - l.y) / ITEM_H) as usize).min(items(widget).len() - 1))
}

impl Ui {
    pub fn new(dark: bool) -> Self {
        Ui { theme: if dark { DARK } else { LIGHT }, focus: START, edit: None, caret: 0, select_all: false, open: None, mouse: (-1.0, -1.0) }
    }

    /// While clicking, only the hold time can change, as in the older versions.
    fn enabled(&self, app: &App, widget: usize) -> bool {
        !app.running() || widget == HOLD || widget == START
    }

    fn selected(app: &App, widget: usize) -> usize {
        if widget == BUTTON { app.settings.button } else { app.settings.hotkey }
    }

    fn choose(app: &mut App, widget: usize, item: usize) {
        if widget == BUTTON { app.set_button(item) } else { app.set_hotkey(item) }
    }

    /// Takes over what was typed. Text that isn't a number brings back the old value.
    pub fn commit(&mut self, app: &mut App) {
        if let Some(t) = self.edit.take() {
            if let Some(v) = NUMBERS[self.focus].parse(&t) {
                app.set_number(self.focus, v);
            }
        }
        self.select_all = false;
    }

    /// Called when a run starts by hotkey, for example: closes the list and locks what may not change.
    pub fn sync(&mut self, app: &mut App) {
        if !self.enabled(app, self.focus) {
            self.commit(app);
            self.focus = START;
        }
        if app.running() {
            self.open = None;
        }
    }

    fn set_focus(&mut self, app: &mut App, widget: usize) {
        self.commit(app);
        self.focus = widget;
        if widget < NUMBERS.len() {
            let t = NUMBERS[widget].show(app.settings.numbers[widget]);
            self.caret = t.len();
            self.edit = Some(t);
            self.select_all = true;
        }
    }

    fn step(&mut self, app: &mut App, widget: usize, n: i64) {
        self.commit(app);
        let s = &NUMBERS[widget];
        app.set_number(widget, (app.settings.numbers[widget] + n * s.step).clamp(s.min, s.max));
        self.set_focus(app, widget);
    }

    fn toggle(&mut self, app: &mut App) {
        self.commit(app);
        app.toggle();
    }

    pub fn hotkey_pressed(&mut self, app: &mut App) {
        self.toggle(app);
    }

    pub fn mouse_move(&mut self, p: (f32, f32)) {
        self.mouse = p;
        if let Some((w, item)) = &mut self.open {
            *item = item_at(*w, p).unwrap_or(*item);
        }
    }

    pub fn click(&mut self, app: &mut App, p: (f32, f32), canvas: &Canvas) {
        self.mouse = p;
        if let Some((w, _)) = self.open.take() {
            if let Some(i) = item_at(w, p) {
                Self::choose(app, w, i);
            }
            return;
        }
        if START_RECT.contains(p) {
            self.set_focus(app, START);
            return self.toggle(app);
        }
        let Some(w) = (0..START).find(|w| row(*w).contains(p) && self.enabled(app, *w)) else {
            return self.set_focus(app, START); // clicking next to a field finishes typing
        };
        let r = row(w);
        if w >= BUTTON {
            self.set_focus(app, w);
            self.open = Some((w, Self::selected(app, w)));
        } else if p.0 >= r.x + r.w - ARROWS_W {
            self.step(app, w, if p.1 < r.y + r.h / 2.0 { 1 } else { -1 });
        } else if self.focus != w || self.edit.is_none() {
            self.set_focus(app, w);
        } else if let Some(t) = &self.edit {
            self.select_all = false;
            let x = p.0 - r.x - 7.0;
            self.caret = (0..=t.len()).min_by_key(|i| ((canvas.text_width(&t[..*i], TEXT) - x).abs() * 100.0) as i32).unwrap_or(0);
        }
    }

    pub fn wheel(&mut self, app: &mut App, p: (f32, f32), up: bool) {
        if self.open.is_some() {
            return;
        }
        if let Some(w) = (0..START).find(|w| row(*w).contains(p) && self.enabled(app, *w)) {
            if w < BUTTON {
                self.step(app, w, if up { 1 } else { -1 });
            } else {
                self.move_choice(app, w, !up);
            }
        }
    }

    fn move_choice(&self, app: &mut App, w: usize, down: bool) {
        let i = Self::selected(app, w);
        let n = if down { (i + 1).min(items(w).len() - 1) } else { i.saturating_sub(1) };
        if n != i {
            Self::choose(app, w, n);
        }
    }

    pub fn key(&mut self, app: &mut App, key: Key) {
        if let Some((w, item)) = self.open {
            match key {
                Key::Up => self.open = Some((w, item.saturating_sub(1))),
                Key::Down => self.open = Some((w, (item + 1).min(items(w).len() - 1))),
                Key::Enter | Key::Space => {
                    self.open = None;
                    Self::choose(app, w, item);
                }
                Key::Escape | Key::Tab { .. } => self.open = None,
                _ => {}
            }
            return;
        }
        if let Key::Tab { back } = key {
            let mut w = self.focus;
            loop {
                w = (w + if back { WIDGETS - 1 } else { 1 }) % WIDGETS;
                if self.enabled(app, w) {
                    return self.set_focus(app, w);
                }
            }
        }
        match self.focus {
            START => {
                if matches!(key, Key::Enter | Key::Space) {
                    self.toggle(app);
                }
            }
            w @ (BUTTON | HOTKEY) => match key {
                Key::Up | Key::Left => self.move_choice(app, w, false),
                Key::Down | Key::Right => self.move_choice(app, w, true),
                Key::Enter | Key::Space => self.open = Some((w, Self::selected(app, w))),
                _ => {}
            },
            w => self.edit_key(app, w, key),
        }
    }

    fn edit_key(&mut self, app: &mut App, w: usize, key: Key) {
        match key {
            Key::Up => return self.step(app, w, 1),
            Key::Down => return self.step(app, w, -1),
            Key::Enter => {
                self.commit(app);
                return self.set_focus(app, w);
            }
            Key::Escape => {
                self.edit = None;
                return self.set_focus(app, w);
            }
            _ => {}
        }
        let Some(t) = &mut self.edit else { return };
        let all = std::mem::take(&mut self.select_all);
        // Only ASCII gets in, so a position in bytes is a position in characters.
        match key {
            Key::Char(c) if c.is_ascii_digit() || (matches!(c, '.' | ',') && NUMBERS[w].decimals > 0) => {
                if all {
                    t.clear();
                    self.caret = 0;
                }
                if t.len() < 9 {
                    t.insert(self.caret, if c == ',' { '.' } else { c });
                    self.caret += 1;
                }
            }
            Key::Backspace | Key::Delete if all => {
                t.clear();
                self.caret = 0;
            }
            Key::Backspace if self.caret > 0 => {
                self.caret -= 1;
                t.remove(self.caret);
            }
            Key::Delete if self.caret < t.len() => {
                t.remove(self.caret);
            }
            Key::Left => self.caret = if all { 0 } else { self.caret.saturating_sub(1) },
            Key::Right => self.caret = if all { t.len() } else { (self.caret + 1).min(t.len()) },
            Key::Home => self.caret = 0,
            Key::End => self.caret = t.len(),
            Key::Char(_) => self.select_all = all,
            _ => {}
        }
    }

    pub fn draw(&self, app: &App, c: &mut Canvas) {
        let t = &self.theme;
        c.clear(t.window);
        for w in 0..START {
            let r = row(w);
            let on = self.enabled(app, w);
            let (text, cy) = (if on { t.text } else { t.faint }, r.y + r.h / 2.0);
            let label = match w {
                BUTTON => "Mouse button:",
                HOTKEY => "Start/Stop hotkey:",
                _ => NUMBERS[w].label,
            };
            c.text(14.0, cy, label, TEXT, text);
            let focused = self.focus == w;
            c.border(r, 4.0, if focused { t.accent } else { t.line }, if on { t.field } else { t.window }, if focused { 1.5 } else { 1.0 });
            let arrows = r.x + r.w - ARROWS_W / 2.0 - 1.0;
            if w >= BUTTON {
                c.text(r.x + 7.0, cy, items(w)[Self::selected(app, w)], TEXT, text);
                c.arrow(arrows, cy, false, text);
                continue;
            }
            c.arrow(arrows, cy - 5.0, true, text);
            c.arrow(arrows, cy + 5.0, false, text);
            let edit = self.edit.as_ref().filter(|_| focused);
            let value = edit.cloned().unwrap_or_else(|| NUMBERS[w].show(app.settings.numbers[w]));
            if edit.is_some() && self.select_all {
                let width = c.text_width(&value, TEXT);
                c.round_rect(Rect::new(r.x + 6.0, r.y + 4.0, width + 2.0, r.h - 8.0), 1.0, t.selection);
            } else if edit.is_some() {
                let x = r.x + 7.0 + c.text_width(&value[..self.caret], TEXT);
                c.round_rect(Rect::new(x, r.y + 5.0, 1.2, r.h - 10.0), 0.0, t.text);
            }
            c.text(r.x + 7.0, cy, &value, TEXT, text);
        }

        let hover = self.open.is_none() && START_RECT.contains(self.mouse);
        let fill = match (app.running(), hover) {
            (true, false) => STOP,
            (true, true) => STOP_HOVER,
            (false, false) => t.accent,
            (false, true) => t.hover,
        };
        if self.focus == START {
            c.round_rect(START_RECT.inset(-2.0), 7.0, t.selection);
        }
        c.round_rect(START_RECT, 5.0, fill);
        c.text_centered(START_RECT, &app.button_text(), 13.5, 0xffffff);

        let lines = wrap(c, &app.status, WIDTH - 20.0);
        for (i, line) in lines.iter().enumerate() {
            let y = 263.0 + (i as f32 - (lines.len() - 1) as f32 / 2.0) * 16.0;
            c.text_centered(Rect::new(0.0, y - 8.0, WIDTH, 16.0), line, TEXT, t.text);
        }
        c.text_centered(Rect::new(0.0, 288.0, WIDTH, 18.0), &app.active_text(), TEXT, t.text);

        if let Some((w, item)) = self.open {
            let l = list_rect(w);
            c.border(l, 4.0, t.accent, t.field, 1.0);
            for (i, name) in items(w).iter().enumerate() {
                let r = Rect::new(l.x + 2.0, l.y + 2.0 + i as f32 * ITEM_H, l.w - 4.0, ITEM_H);
                if i == item {
                    c.round_rect(r, 3.0, t.selection);
                }
                c.text(r.x + 6.0, r.y + r.h / 2.0, name, TEXT, t.text);
            }
        }
    }
}

/// At most two lines.
fn wrap(c: &Canvas, text: &str, width: f32) -> Vec<String> {
    if c.text_width(text, TEXT) <= width {
        return vec![text.into()];
    }
    let split = text.match_indices(' ').map(|(i, _)| i).take_while(|i| c.text_width(&text[..*i], TEXT) <= width).last();
    match split {
        Some(i) => vec![text[..i].into(), text[i + 1..].into()],
        None => vec![text.into()],
    }
}
