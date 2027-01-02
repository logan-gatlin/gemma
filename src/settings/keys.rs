use super::{Kind, Section, Setting, Words, book};
use gpui::Keystroke;
use serde_json::Value;

const MAC: bool = cfg!(target_os = "macos");
const DIGITS: &str = "1-9";
const NAMED: [(&str, &str); 16] = [
    ("delete", "Del"),
    ("backspace", "Backspace"),
    ("insert", "Insert"),
    ("space", "Space"),
    ("tab", "Tab"),
    ("enter", "Enter"),
    ("menu", "Menu"),
    ("up", "Up"),
    ("down", "Down"),
    ("left", "Left"),
    ("right", "Right"),
    ("home", "Home"),
    ("end", "End"),
    ("pageup", "Page Up"),
    ("pagedown", "Page Down"),
    (DIGITS, DIGITS),
];

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Chord {
    ctrl: bool,
    alt: bool,
    shift: bool,
    key: String,
}

fn bare(key: &str) -> bool {
    key.chars().count() == 1 && key.to_lowercase() == key.to_uppercase()
}

fn function(key: &str) -> bool {
    let number = key.strip_prefix('f').and_then(|number| number.parse().ok());
    number.is_some_and(|number: u8| (1..=24).contains(&number))
}

fn digit(key: &str) -> Option<usize> {
    let digit = key.parse().ok().filter(|_| key.len() == 1);
    digit.filter(|digit| (1..=9).contains(digit))
}

impl Chord {
    pub fn of(stroke: &Keystroke) -> Option<Self> {
        let held = stroke.modifiers;
        let (ctrl, other) = if MAC && stroke.key != "tab" {
            (held.platform, held.control)
        } else {
            (held.control, held.platform)
        };
        let key = match stroke.key.as_str() {
            "return" => "enter".into(),
            key => key.to_lowercase(),
        };
        (!other).then(|| Self {
            ctrl,
            alt: held.alt,
            shift: held.shift && !bare(&key),
            key,
        })
    }

    fn read(text: &str) -> Option<Self> {
        let mut chord = Self::default();
        let mut rest = text.trim();
        while let Some((word, after)) = rest.split_once('+')
            && !word.is_empty()
            && !after.is_empty()
        {
            let held = match word.trim().to_lowercase().as_str() {
                "ctrl" => &mut chord.ctrl,
                "alt" => &mut chord.alt,
                "shift" => &mut chord.shift,
                _ => return None,
            };
            if std::mem::replace(held, true) {
                return None;
            }
            rest = after.trim();
        }
        let key = rest.to_lowercase();
        let named = NAMED.iter().find(|(_, name)| name.to_lowercase() == key);
        chord.key = named.map_or(key, |(key, _)| (*key).into());
        (chord.known() && !(chord.shift && bare(&chord.key))).then_some(chord)
    }

    fn known(&self) -> bool {
        let letter = self.key.chars().count() == 1 && !self.key.contains(char::is_whitespace);
        letter || function(&self.key) || NAMED.iter().any(|(key, _)| *key == self.key)
    }

    fn name(&self) -> String {
        let named = NAMED.iter().find(|(key, _)| *key == self.key);
        named.map_or_else(|| self.key.to_uppercase(), |(_, name)| (*name).into())
    }

    fn text(&self) -> String {
        let held = [
            (self.ctrl, "Ctrl+"),
            (self.alt, "Alt+"),
            (self.shift, "Shift+"),
        ];
        let held = held.into_iter().filter(|(held, _)| *held);
        held.map(|(_, name)| name).collect::<String>() + &self.name()
    }

    pub fn shown(&self) -> String {
        if !MAC {
            return self.text().replace(DIGITS, "1 to 9");
        }
        let command = if self.key == "tab" { "⌃" } else { "⌘" };
        let held = [(self.alt, "⌥"), (self.shift, "⇧"), (self.ctrl, command)];
        let held = held.into_iter().filter(|(held, _)| *held);
        let held = held.map(|(_, name)| name).collect::<String>();
        held + &self.name().replace(DIGITS, "1 to 9")
    }

    pub fn typed(text: &str) -> Option<Self> {
        Self::read(text).filter(|chord| chord.ctrl || chord.alt || chord.shift)
    }

    pub fn like(&self, other: &Self) -> bool {
        let held = |chord: &Self| [chord.ctrl, chord.alt, chord.shift];
        let any = |one: &Self, two: &Self| one.key == DIGITS && digit(&two.key).is_some();
        held(self) == held(other) && (self.key == other.key || any(self, other) || any(other, self))
    }

    fn refused(&self, place: Place, digits: bool) -> Option<&'static str> {
        let key = self.key.as_str();
        if digits != (key == DIGITS) {
            return Some("Press it together with a number from 1 to 9.");
        }
        if key == "escape" {
            return Some("Esc always goes back.");
        }
        if !self.known() {
            return Some("Gemma doesn't know this key.");
        }
        if matches!(place, Place::Canvas) {
            return None;
        }
        let old = self.shift && matches!(key, "insert" | "delete");
        if !self.ctrl && !self.alt && !old && !function(key) && key != "menu" {
            return Some("It works while you type too. Hold Ctrl or Alt, or take a key like F5.");
        }
        let caret = matches!(
            key,
            "up" | "down" | "left" | "right" | "home" | "end" | "pageup" | "pagedown"
        );
        let caret = caret || matches!(key, "backspace" | "delete") && !self.shift;
        (caret && !self.alt).then_some("In a text this moves the cursor or deletes a word.")
    }
}

impl Place {
    const fn seen(self) -> u8 {
        match self {
            Self::Tabs | Self::Edit => 0b11111,
            Self::Canvas => 0b00001,
            Self::Things => 0b00011,
            Self::Library => 0b00010,
            Self::Code => 0b00100,
            Self::Folder => 0b01000,
        }
    }
}

pub trait Command: Copy {
    fn key(self) -> &'static str;
}

macro_rules! commands {
    ($($place:ident $hear:ident $title:literal {
        $($command:ident $key:literal $name:literal $(as $also:literal)? $usual:expr;)+
    })+) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum Place {
            $($place),+
        }

        impl Place {
            pub fn title(self) -> &'static str {
                match self {
                    $(Self::$place => $title),+
                }
            }
        }

        $(
            #[derive(Clone, Copy, Debug, PartialEq, Eq)]
            pub enum $place {
                $($command),+
            }

            impl $place {
                pub const ALL: &[Self] = &[$(Self::$command),+];
            }

            impl Command for $place {
                fn key(self) -> &'static str {
                    match self {
                        $(Self::$command => $key),+
                    }
                }
            }

            pub fn $hear(stroke: &Keystroke) -> Option<$place> {
                let chord = Chord::of(stroke)?;
                let mut all = $place::ALL.iter().copied();
                all.find(|command| book().keys.hears(command.key(), &chord))
            }
        )+

        pub static ALL: &[Setting] = &[$($(Setting {
            key: $key,
            section: Section::Shortcuts,
            name: $name,
            note: "",
            also: concat!("keyboard keys ", $($also)?),
            kind: Kind::Keys(Place::$place),
            factory: || $usual.iter().copied().collect(),
            reads: |value| {
                let usual: &[&str] = &$usual;
                let digits = usual.iter().any(|usual| usual.ends_with(DIGITS));
                let read = read(value, Place::$place, digits)?;
                Some(read.iter().map(Chord::text).collect())
            },
        }),+),+];
    };
}

fn read(value: &Value, place: Place, digits: bool) -> Option<Vec<Chord>> {
    let mut chords: Vec<Chord> = vec![];
    for text in value.as_array()? {
        let chord = Chord::read(text.as_str()?)?;
        if chord.refused(place, digits).is_some() || chords.contains(&chord) {
            return None;
        }
        chords.push(chord);
    }
    Some(chords)
}

const REDO: &[&str] = if MAC {
    &["Ctrl+Shift+Z"]
} else {
    &["Ctrl+Shift+Z", "Ctrl+Y"]
};
const REPLACE: &str = if MAC { "Ctrl+Alt+F" } else { "Ctrl+H" };
const RISE: &[&str] = if MAC { &[] } else { &["Alt+Up"] };
const SINK: &[&str] = if MAC { &[] } else { &["Alt+Down"] };

commands! {
    Tabs tabs "Files and tabs" {
        New "keys.new_project" "New project" ["Ctrl+N"];
        Open "keys.open_file" "Open a file" ["Ctrl+O"];
        Save "keys.save" "Save" ["Ctrl+S"];
        SaveAs "keys.save_as" "Save as" ["Ctrl+Shift+S"];
        Close "keys.close" "Close" ["Ctrl+W"];
        Start "keys.start_page" "Start page" ["Ctrl+T"];
        Next "keys.next_tab" "Next tab" ["Ctrl+Tab"];
        Previous "keys.previous_tab" "Previous tab" ["Ctrl+Shift+Tab"];
        At "keys.go_to_tab" "Go to tab by number" as "tab with this number" ["Ctrl+1-9"];
        Settings "keys.settings" "Settings" ["Ctrl+,"];
    }
    Edit edit "Canvas, text fields, and code editor" {
        Undo "keys.undo" "Undo" ["Ctrl+Z"];
        Redo "keys.redo" "Redo" REDO;
        Cut "keys.cut" "Cut" ["Ctrl+X", "Shift+Del"];
        Copy "keys.copy" "Copy" ["Ctrl+C", "Ctrl+Insert", "Ctrl+Shift+C"];
        Paste "keys.paste" "Paste" ["Ctrl+V", "Shift+Insert", "Ctrl+Shift+V"];
        SelectAll "keys.select_all" "Select all" ["Ctrl+A"];
        Find "keys.find" "Find" ["Ctrl+F"];
    }
    Canvas canvas "Canvas" {
        Library "keys.new_node" "New node" ["Tab"];
        Replace "keys.replace_node" "Replace node" ["Shift+Tab"];
        Duplicate "keys.duplicate" "Duplicate" ["Ctrl+D"];
        Delete "keys.delete" "Delete" ["Del", "Backspace"];
        Open "keys.open" "Open group or edit text" as "open a group or a text" ["Enter"];
        Group "keys.group" "Group" ["Ctrl+G"];
        Ungroup "keys.ungroup" "Ungroup" ["Ctrl+Shift+G"];
        Play "keys.play" "Play / pause" as "play and pause" ["Space"];
        Step "keys.step_forward" "Step forward" as "one step further frame" ["Right"];
        Selection "keys.zoom_to_selection" "Zoom to selection" as "show the selection" ["F"];
        Fit "keys.zoom_to_fit" "Zoom to fit" as "show everything" ["Home"];
    }
    Things things "Canvas, library, and start page" {
        Rename "keys.rename" "Rename" ["F2"];
        Menu "keys.menu" "Open menu at pointer" as "menu under the pointer" ["F10"];
        Own "keys.selection_menu" "Open menu for selection" as "menu of the selection" ["Menu", "Shift+F10"];
    }
    Library library "Library" {
        Code "keys.edit_code" "Edit code" as "edit the code of a node" ["Ctrl+E"];
        About "keys.about_node" "About node" as "about a node" ["Ctrl+Enter"];
    }
    Code code "Code editor" {
        Save "keys.save_and_close" "Save and close" as "done" ["Ctrl+Enter"];
        Imports "keys.imports" "Imports" ["Ctrl+B"];
        Replace "keys.find_and_replace" "Find and replace" [REPLACE];
        Next "keys.next_match" "Next match" ["F3", "Ctrl+G"];
        Previous "keys.previous_match" "Previous match" ["Shift+F3", "Ctrl+Shift+G"];
        Line "keys.select_line" "Select line" as "select the line" ["Ctrl+L"];
        Comment "keys.toggle_comment" "Toggle comment" ["Ctrl+/"];
        Indent "keys.indent" "Indent" ["Ctrl+]"];
        Outdent "keys.outdent" "Outdent" ["Ctrl+["];
        Rise "keys.move_lines_up" "Move lines up" RISE;
        Sink "keys.move_lines_down" "Move lines down" SINK;
        Double "keys.duplicate_lines" "Duplicate lines" ["Ctrl+Shift+D"];
        Remove "keys.delete_lines" "Delete lines" ["Ctrl+Shift+K"];
        Wrap "keys.wrap_lines" "Wrap lines" as "wrap long lines" ["Alt+Z"];
        Increase "keys.increase_font_size" "Increase font size" as "larger letters" ["Ctrl+=", "Ctrl++"];
        Decrease "keys.decrease_font_size" "Decrease font size" as "smaller letters" ["Ctrl+-"];
        Reset "keys.reset_font_size" "Reset font size" as "usual normal letters" ["Ctrl+0"];
    }
    Folder folder "File browser" {
        Up "keys.parent_folder" "Go to parent folder" as "folder above up" ["Alt+Up"];
        Newest "keys.newest_first" "Newest first" ["Ctrl+J"];
        Hidden "keys.show_hidden_files" "Show hidden files" ["Ctrl+H"];
        Make "keys.new_folder" "New folder" ["Ctrl+Shift+N"];
    }
}

pub struct Keys(Vec<(&'static Setting, Vec<Chord>)>);

impl Keys {
    pub fn of(known: &Words) -> Self {
        let all = ALL.iter().map(|setting| {
            let own = known.get(setting.key).and_then(|own| setting.reads(own));
            let own = own.unwrap_or_else(|| setting.factory());
            let own = own.as_array().into_iter().flatten();
            let own = own.filter_map(|text| Chord::read(text.as_str()?));
            (setting, own.collect())
        });
        Self(all.collect())
    }

    fn held(&self, key: &str) -> &[Chord] {
        let own = self.0.iter().find(|(setting, _)| setting.key == key);
        own.map_or(&[], |(_, chords)| chords)
    }

    fn hears(&self, key: &str, chord: &Chord) -> bool {
        self.held(key).iter().any(|own| own.like(chord))
    }

    pub fn told(&self, key: &str) -> Value {
        self.held(key).iter().map(Chord::text).collect()
    }
}

pub fn heard(key: &str, stroke: &Keystroke) -> bool {
    Chord::of(stroke).is_some_and(|chord| book().keys.hears(key, &chord))
}

pub fn beside(text: &str, command: impl Command) -> String {
    match shown(command.key()) {
        Some(chord) => format!("{text} ({chord})"),
        None => text.into(),
    }
}

pub fn shown(key: &str) -> Option<String> {
    book().keys.held(key).first().map(Chord::shown)
}

impl Setting {
    pub fn chords(&self) -> Vec<Chord> {
        book().keys.held(self.key).to_vec()
    }

    pub fn place(&self) -> Option<Place> {
        match self.kind {
            Kind::Keys(place) => Some(place),
            _ => None,
        }
    }

    fn digits(&self) -> bool {
        let usual = self.factory();
        let mut usual = usual.as_array().into_iter().flatten();
        usual.any(|text| text.as_str().is_some_and(|text| text.ends_with(DIGITS)))
    }

    pub fn takes(&self, stroke: &Keystroke) -> Result<Chord, &'static str> {
        let place = self.place().ok_or("")?;
        let mut chord = Chord::of(stroke).ok_or("Hold Ctrl or Alt instead.")?;
        if self.digits() && digit(&chord.key).is_some() {
            chord.key = DIGITS.into();
        }
        match chord.refused(place, self.digits()) {
            Some(why) => Err(why),
            None => Ok(chord),
        }
    }

    pub fn others(&self, chord: &Chord) -> Vec<&'static Self> {
        let Some(place) = self.place() else {
            return vec![];
        };
        let book = book();
        let others = book.keys.0.iter().filter(|(other, chords)| {
            let meets = other
                .place()
                .is_some_and(|it| it.seen() & place.seen() != 0);
            other.key != self.key && meets && chords.iter().any(|own| own.like(chord))
        });
        others.map(|(other, _)| *other).collect()
    }
}

pub fn says(value: &Value) -> String {
    let texts = value.as_array().into_iter().flatten();
    let chords = texts.filter_map(|text| Chord::read(text.as_str()?));
    let shown: Vec<_> = chords.map(|chord| chord.shown()).collect();
    match shown.is_empty() {
        true => "No shortcut".into(),
        false => shown.join(", "),
    }
}

pub fn listed(chords: &[Chord]) -> Value {
    chords.iter().map(Chord::text).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_usual_key_is_allowed_and_means_one_thing() {
        for setting in ALL {
            let usual = setting.factory();
            assert_eq!(setting.reads(&usual), Some(usual), "{}", setting.key);
            for chord in setting.chords() {
                let others = setting.others(&chord);
                let others: Vec<_> = others.iter().map(|other| other.key).collect();
                assert!(others.is_empty(), "{} {chord:?} {others:?}", setting.key);
            }
        }
    }

    #[test]
    fn a_pressed_key_reads_as_it_is_written() {
        for (stroke, text) in [
            ("secondary-shift-g", "Ctrl+Shift+G"),
            ("shift-tab", "Shift+Tab"),
            ("secondary-+", "Ctrl++"),
            ("secondary--", "Ctrl+-"),
            ("alt-pagedown", "Alt+Page Down"),
            ("return", "Enter"),
        ] {
            let system = match MAC {
                true => gpui::OperatingSystem::Mac,
                false => gpui::OperatingSystem::Linux,
            };
            let stroke = Keystroke::parse_with_os(stroke, system);
            let chord = Chord::of(&stroke.unwrap()).unwrap();
            assert_eq!(chord.text(), text);
            assert_eq!(Chord::read(text), Some(chord));
        }
        for text in [
            "Ctrl+Ctrl+A",
            "Hyper+A",
            "Ctrl+",
            "Bananas",
            "Ctrl+Shift+/",
            "",
        ] {
            assert_eq!(Chord::read(text), None, "{text}");
        }
    }
}
