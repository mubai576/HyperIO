use std::collections::BTreeSet;

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum InputPhase {
    Idle,
    Hover,
    Pressed,
    Dragging,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct DragSessionState {
    pub active: bool,
    pub pressed_buttons: Vec<u32>,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct InputOwnershipState {
    pub pointer_owner: Option<String>,
    pub drag_owner: Option<String>,
    pub phase: InputPhase,
    pub buttons: Vec<u32>,
    pub drag_session: DragSessionState,
}

impl Default for InputOwnershipState {
    fn default() -> Self {
        Self {
            pointer_owner: None,
            drag_owner: None,
            phase: InputPhase::Idle,
            buttons: Vec::new(),
            drag_session: DragSessionState { active: false, pressed_buttons: Vec::new() },
        }
    }
}

#[derive(Clone, Debug)]
pub struct InputArbiter {
    pointer_owner: Option<String>,
    drag_owner: Option<String>,
    pressed_buttons: BTreeSet<u32>,
    phase: InputPhase,
}

impl InputArbiter {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn active_owner(&self) -> Option<&str> {
        self.drag_owner.as_deref().or(self.pointer_owner.as_deref())
    }

    pub fn update_pointer_candidate(&mut self, candidate: Option<String>) {
        if self.pressed_buttons.is_empty() {
            self.pointer_owner = candidate;
            self.phase =
                if self.pointer_owner.is_some() { InputPhase::Hover } else { InputPhase::Idle };
            return;
        }

        if self.drag_owner.is_some() {
            self.phase = InputPhase::Dragging;
        }
    }

    pub fn on_button_down(&mut self, button: u32, candidate: Option<String>) {
        if self.pressed_buttons.is_empty() {
            if self.pointer_owner.is_none() {
                self.pointer_owner = candidate;
            }
            self.drag_owner = self.pointer_owner.clone();
            self.phase =
                if self.drag_owner.is_some() { InputPhase::Pressed } else { InputPhase::Idle };
        } else if self.drag_owner.is_some() {
            self.phase = InputPhase::Dragging;
        }

        self.pressed_buttons.insert(button);
    }

    pub fn on_button_up(&mut self, button: u32, candidate: Option<String>) {
        let _ = self.pressed_buttons.remove(&button);

        if self.pressed_buttons.is_empty() {
            self.drag_owner = None;
            self.pointer_owner = candidate;
            self.phase =
                if self.pointer_owner.is_some() { InputPhase::Hover } else { InputPhase::Idle };
            return;
        }

        if self.drag_owner.is_some() {
            self.phase = InputPhase::Dragging;
        }
    }

    pub fn invalidate_owner(&mut self, owner_id: &str) {
        let pointer_match = self.pointer_owner.as_deref() == Some(owner_id);
        let drag_match = self.drag_owner.as_deref() == Some(owner_id);
        if !pointer_match && !drag_match {
            return;
        }
        self.force_clear();
    }

    pub fn force_clear(&mut self) {
        self.pointer_owner = None;
        self.drag_owner = None;
        self.pressed_buttons.clear();
        self.phase = InputPhase::Idle;
    }

    pub fn ownership_state(&self) -> InputOwnershipState {
        let buttons = self.pressed_buttons.iter().copied().collect::<Vec<_>>();
        InputOwnershipState {
            pointer_owner: self.pointer_owner.clone(),
            drag_owner: self.drag_owner.clone(),
            phase: self.phase,
            drag_session: DragSessionState {
                active: self.drag_owner.is_some() || !self.pressed_buttons.is_empty(),
                pressed_buttons: buttons.clone(),
            },
            buttons,
        }
    }
}

impl Default for InputArbiter {
    fn default() -> Self {
        Self {
            pointer_owner: None,
            drag_owner: None,
            pressed_buttons: BTreeSet::new(),
            phase: InputPhase::Idle,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{InputArbiter, InputPhase};

    #[test]
    fn owner_tracks_candidate_without_buttons() {
        let mut arbiter = InputArbiter::new();

        arbiter.update_pointer_candidate(Some("peer-a".to_string()));
        let state = arbiter.ownership_state();
        assert_eq!(state.pointer_owner.as_deref(), Some("peer-a"));
        assert_eq!(state.drag_owner, None);
        assert_eq!(state.phase, InputPhase::Hover);

        arbiter.update_pointer_candidate(Some("peer-b".to_string()));
        let state = arbiter.ownership_state();
        assert_eq!(state.pointer_owner.as_deref(), Some("peer-b"));
        assert_eq!(state.drag_owner, None);
        assert_eq!(state.phase, InputPhase::Hover);
    }

    #[test]
    fn button_down_locks_owner_and_ignores_candidate_switch() {
        let mut arbiter = InputArbiter::new();
        arbiter.update_pointer_candidate(Some("peer-a".to_string()));

        arbiter.on_button_down(1, Some("peer-a".to_string()));
        let pressed = arbiter.ownership_state();
        assert_eq!(pressed.pointer_owner.as_deref(), Some("peer-a"));
        assert_eq!(pressed.drag_owner.as_deref(), Some("peer-a"));
        assert_eq!(pressed.phase, InputPhase::Pressed);

        arbiter.update_pointer_candidate(Some("peer-b".to_string()));
        let dragging = arbiter.ownership_state();
        assert_eq!(dragging.pointer_owner.as_deref(), Some("peer-a"));
        assert_eq!(dragging.drag_owner.as_deref(), Some("peer-a"));
        assert_eq!(dragging.phase, InputPhase::Dragging);
    }

    #[test]
    fn last_button_up_releases_lock_and_restores_switching() {
        let mut arbiter = InputArbiter::new();
        arbiter.update_pointer_candidate(Some("peer-a".to_string()));
        arbiter.on_button_down(1, Some("peer-a".to_string()));
        arbiter.update_pointer_candidate(Some("peer-b".to_string()));
        arbiter.on_button_up(1, Some("peer-b".to_string()));

        let state = arbiter.ownership_state();
        assert_eq!(state.pointer_owner.as_deref(), Some("peer-b"));
        assert_eq!(state.drag_owner, None);
        assert_eq!(state.phase, InputPhase::Hover);
    }

    #[test]
    fn owner_invalidation_clears_owner_and_buttons_immediately() {
        let mut arbiter = InputArbiter::new();
        arbiter.update_pointer_candidate(Some("peer-a".to_string()));
        arbiter.on_button_down(1, Some("peer-a".to_string()));
        arbiter.on_button_down(2, Some("peer-a".to_string()));

        arbiter.invalidate_owner("peer-a");
        let state = arbiter.ownership_state();

        assert_eq!(state.pointer_owner, None);
        assert_eq!(state.drag_owner, None);
        assert_eq!(state.phase, InputPhase::Idle);
        assert!(state.buttons.is_empty());
        assert!(!state.drag_session.active);
    }
}
