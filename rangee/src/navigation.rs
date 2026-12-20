//! Back and forward, as in a web browser.

pub struct History<T> {
    entries: Vec<T>,
    current: usize,
}

impl<T: Clone + PartialEq> History<T> {
    pub fn new(start: T) -> Self {
        History {
            entries: vec![start],
            current: 0,
        }
    }

    pub fn current(&self) -> &T {
        &self.entries[self.current]
    }

    /// Goes somewhere new. The places ahead, reached by going back, are
    /// abandoned.
    pub fn visit(&mut self, place: T) {
        if *self.current() == place {
            return;
        }
        self.entries.truncate(self.current + 1);
        self.entries.push(place);
        self.current += 1;
    }

    pub fn can_go_back(&self) -> bool {
        self.current > 0
    }

    pub fn can_go_forward(&self) -> bool {
        self.current + 1 < self.entries.len()
    }

    pub fn back(&mut self) {
        if self.can_go_back() {
            self.current -= 1;
        }
    }

    pub fn forward(&mut self) {
        if self.can_go_forward() {
            self.current += 1;
        }
    }

    /// Every place walked through, most recent first, each listed once.
    pub fn visited(&self) -> Vec<T> {
        let mut places: Vec<T> = Vec::new();
        for place in self.entries.iter().rev() {
            if !places.contains(place) {
                places.push(place.clone());
            }
        }
        places
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn back_and_forward_walk_the_same_path() {
        let mut history = History::new("home");
        history.visit("album");
        history.visit("import");
        assert!(!history.can_go_forward());

        history.back();
        assert_eq!(*history.current(), "album");
        history.back();
        assert_eq!(*history.current(), "home");
        assert!(!history.can_go_back());
        history.back();
        assert_eq!(*history.current(), "home");

        history.forward();
        history.forward();
        assert_eq!(*history.current(), "import");
        history.forward();
        assert_eq!(*history.current(), "import");
    }

    #[test]
    fn going_somewhere_new_abandons_the_way_forward() {
        let mut history = History::new("home");
        history.visit("album");
        history.visit("import");
        history.back();
        history.back();

        history.visit("verify");

        assert!(!history.can_go_forward());
        history.back();
        assert_eq!(*history.current(), "home");
    }

    #[test]
    fn visiting_the_current_place_again_adds_nothing() {
        let mut history = History::new("home");
        history.visit("home");
        assert!(!history.can_go_back());
    }

    #[test]
    fn visited_lists_each_place_once_most_recent_first() {
        let mut history = History::new("home");
        history.visit("album");
        history.visit("home");
        history.visit("import");
        assert_eq!(history.visited(), ["import", "home", "album"]);
    }
}
