const LONGEST_NAME: usize = 40;
const HEADER: &str = "profile ";

#[derive(Debug, Default, Clone, PartialEq)]
pub struct List(Vec<(String, String)>);

impl List {
    pub fn parse(text: &str) -> Self {
        let mut list = List::default();
        for line in text.lines() {
            if let Some(name) = line.strip_prefix(HEADER) {
                list.0.push((name.into(), String::new()));
            } else if let Some((_, settings)) = list.0.last_mut() {
                settings.push_str(line);
                settings.push('\n');
            }
        }
        list
    }

    pub fn format(&self) -> String {
        self.0.iter().map(|(name, settings)| format!("{HEADER}{name}\n{settings}")).collect()
    }

    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.0.iter().map(|p| p.0.as_str())
    }

    pub fn name(&self, i: usize) -> Option<&str> {
        self.0.get(i).map(|p| p.0.as_str())
    }

    pub fn settings(&self, i: usize) -> Option<&str> {
        self.0.get(i).map(|p| p.1.as_str())
    }

    pub fn find(&self, same: impl Fn(&str) -> bool) -> Option<usize> {
        self.0.iter().position(|p| same(&p.1))
    }

    pub fn add(&mut self, name: &str, settings: String) -> Result<usize, String> {
        let name = name.trim();
        if name.is_empty() || name.contains(char::is_control) {
            return Err("Type a name for the profile.".into());
        }
        if name.chars().count() > LONGEST_NAME {
            return Err(format!("Use a name of at most {LONGEST_NAME} characters."));
        }
        if self.names().any(|n| n.to_lowercase() == name.to_lowercase()) {
            return Err(format!("There is already a profile called {name}."));
        }
        self.0.push((name.into(), settings));
        Ok(self.0.len() - 1)
    }

    pub fn replace(&mut self, i: usize, settings: String) {
        if let Some(profile) = self.0.get_mut(i) {
            profile.1 = settings;
        }
    }

    pub fn remove(&mut self, i: usize) {
        if i < self.0.len() {
            self.0.remove(i);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn profiles_survive_saving_and_loading() {
        let mut list = List::default();
        assert_eq!(list.add(" Work ", "rate 1000\nstage 1\n".into()), Ok(0));
        assert_eq!(list.add("Léger 2", String::new()), Ok(1));
        assert_eq!(list.name(0), Some("Work"));
        assert_eq!(List::parse(&list.format()), list);
        assert_eq!(List::parse(""), List::default());
    }

    #[test]
    fn names_must_be_usable_and_unique() {
        let mut list = List::default();
        list.add("Work", String::new()).unwrap();
        assert!(list.add("work", String::new()).is_err());
        assert!(list.add("  ", String::new()).is_err());
        assert!(list.add("a\nprofile b", String::new()).is_err());
        assert!(list.add(&"x".repeat(41), String::new()).is_err());
        assert_eq!(list.names().count(), 1);
    }

    #[test]
    fn replacing_and_removing_touch_only_that_profile() {
        let mut list = List::default();
        for name in ["a", "b", "c"] {
            list.add(name, format!("rate {name}\n")).unwrap();
        }
        list.replace(1, "rate new\n".into());
        list.remove(0);
        assert_eq!(list.names().collect::<Vec<_>>(), ["b", "c"]);
        assert_eq!(list.settings(0), Some("rate new\n"));
        assert_eq!(list.find(|s| s == "rate c\n"), Some(1));
    }
}
