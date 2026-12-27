use super::*;
use crate::editor::document::tidy;

#[derive(Clone, Copy)]
pub(super) enum Blank {
    Name,
    About,
    Category,
}

#[derive(Default)]
pub(super) struct Draft {
    told: Option<Channel>,
    old: String,
    typed: [Option<String>; 3],
}

impl Draft {
    pub fn new(told: Option<Channel>) -> Self {
        Self {
            old: told
                .as_ref()
                .map_or(String::new(), |told| told.name.clone()),
            told,
            ..Self::default()
        }
    }

    pub fn told(&self) -> Option<&Channel> {
        self.told.as_ref()
    }

    pub fn name(&self) -> Option<&str> {
        self.told.as_ref().map(|_| self.old.as_str())
    }

    pub fn now(&self, id: &str) -> Option<&Channel> {
        self.told.as_ref().filter(|_| self.old == id)
    }

    fn known(&self, blank: Blank) -> &str {
        self.told.as_ref().map_or("", |told| match blank {
            Blank::Name => &told.name,
            Blank::About => &told.description,
            Blank::Category => &told.category,
        })
    }

    pub fn write(&mut self, blank: Blank, text: &str) {
        let new = self.told.is_some() && text != self.known(blank);
        self.typed[blank as usize] = new.then(|| text.to_owned());
    }

    pub fn typed(&self, blank: Blank) -> Option<&str> {
        self.typed[blank as usize].as_deref()
    }

    pub fn unkept(&self) -> bool {
        self.typed.iter().any(Option::is_some)
    }

    pub fn settled(&self, blank: Blank) -> Option<&str> {
        self.typed(blank).is_none().then(|| self.known(blank))
    }

    pub fn keep(&mut self, name: Result<String, String>) -> Option<Radio> {
        let [_, about, category] = std::mem::take(&mut self.typed);
        self.change(|told| {
            if let Ok(name) = name {
                told.name = name;
            }
            if let Some(about) = about {
                told.description = about.trim().to_owned();
            }
            if let Some(category) = category {
                told.category = tidy(&category);
            }
        })
    }

    pub fn change(&mut self, change: impl FnOnce(&mut Channel)) -> Option<Radio> {
        let told = self.told.as_mut()?;
        let before = told.clone();
        change(told);
        (*told != before).then(|| Radio::Tell(before.name, Box::new(told.clone())))
    }

    pub fn follow(&mut self, now: Channel, waits: bool) {
        if !waits || self.told.as_ref().is_some_and(|told| told.name == now.name) {
            self.old.clone_from(&now.name);
        }
        if !waits {
            self.told = Some(now);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_typed_is_kept_before_a_button_and_never_overwritten() {
        let mut draft = Draft::new(Some(Channel::called("Glow")));
        draft.write(Blank::Name, "Lamp");
        draft.write(Blank::About, "The evening lights ");
        let seen = Channel {
            icon: "color".into(),
            ..Channel::called("Glow")
        };
        draft.follow(seen, false);
        assert_eq!(draft.typed(Blank::Name), Some("Lamp"));
        assert_eq!(draft.settled(Blank::About), None);
        let Some(Radio::Tell(old, told)) = draft.keep(Ok("Lamp".into())) else {
            panic!("nothing was kept");
        };
        let lamp = Channel {
            description: "The evening lights".into(),
            icon: "color".into(),
            ..Channel::called("Lamp")
        };
        assert_eq!((old.as_str(), &*told), ("Glow", &lamp));
        assert_eq!(draft.now("Glow"), Some(&lamp));
        let category = draft.change(|told| told.category = "Stage".into());
        let Some(Radio::Tell(old, told)) = category else {
            panic!("the category is lost");
        };
        assert_eq!((old.as_str(), told.category.as_str()), ("Lamp", "Stage"));
        assert_eq!(told.description, lamp.description);
        assert!(!draft.unkept());
    }
}
