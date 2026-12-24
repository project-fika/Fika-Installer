use crate::ui::page::Page;

pub struct MenuChoiceResult {
    pub id: String,
    pub text: String,
}

pub struct MenuChoice {
    pub id: String,
    pub text: String,
    action: Box<dyn FnMut()>,
}

impl MenuChoice {
    pub fn with_action<F>(text: impl Into<String>, action: F) -> Self
    where
        F: FnMut() + 'static,
    {
        Self {
            id: String::new(),
            text: text.into(),
            action: Box::new(action),
        }
    }

    pub fn with_page<P>(text: impl Into<String>, mut page: P) -> Self
    where
        P: Page + 'static,
    {
        Self {
            id: String::new(),
            text: text.into(),
            action: Box::new(move || page.show()),
        }
    }

    pub fn with_id(text: impl Into<String>, id: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            text: text.into(),
            action: Box::new(|| {}),
        }
    }

    pub fn plain(text: impl Into<String>) -> Self {
        Self {
            id: String::new(),
            text: text.into(),
            action: Box::new(|| {}),
        }
    }

    pub fn execute(&mut self) {
        (self.action)();
    }
}
