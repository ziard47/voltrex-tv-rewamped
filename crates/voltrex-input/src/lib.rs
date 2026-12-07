use gilrs::{Axis, Button, Event, EventType, Gilrs};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::time::{Duration, Instant};

/// Normalized application-level actions across keyboard, mouse, gamepad, and TV remotes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum InputAction {
    NavigateUp,
    NavigateDown,
    NavigateLeft,
    NavigateRight,
    Select,
    Back,
    ToggleFavourite,
    ContextMenu,
    PrevChannel,
    NextChannel,
    TogglePlayPause,
    ToggleMute,
    VolumeUp,
    VolumeDown,
    ToggleFullscreen,
    TogglePlayerControls,
    SearchChannels,
    SearchCountries,
    Refresh,
    Exit,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum GamepadButtonKey {
    South,
    East,
    West,
    North,
    LeftTrigger,
    RightTrigger,
    Start,
    Select,
    DPadUp,
    DPadDown,
    DPadLeft,
    DPadRight,
}

impl GamepadButtonKey {
    pub fn from_gilrs(btn: Button) -> Option<Self> {
        match btn {
            Button::South => Some(Self::South),
            Button::East => Some(Self::East),
            Button::West => Some(Self::West),
            Button::North => Some(Self::North),
            Button::LeftTrigger => Some(Self::LeftTrigger),
            Button::RightTrigger => Some(Self::RightTrigger),
            Button::Start => Some(Self::Start),
            Button::Select => Some(Self::Select),
            Button::DPadUp => Some(Self::DPadUp),
            Button::DPadDown => Some(Self::DPadDown),
            Button::DPadLeft => Some(Self::DPadLeft),
            Button::DPadRight => Some(Self::DPadRight),
            _ => None,
        }
    }
}

/// Configurable controller button mappings.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GamepadMapping {
    pub buttons: HashMap<GamepadButtonKey, InputAction>,
    pub deadzone: f32,
    pub repeat_initial_ms: u64,
    pub repeat_interval_ms: u64,
}

impl Default for GamepadMapping {
    fn default() -> Self {
        let mut buttons = HashMap::new();
        buttons.insert(GamepadButtonKey::DPadUp, InputAction::NavigateUp);
        buttons.insert(GamepadButtonKey::DPadDown, InputAction::NavigateDown);
        buttons.insert(GamepadButtonKey::DPadLeft, InputAction::NavigateLeft);
        buttons.insert(GamepadButtonKey::DPadRight, InputAction::NavigateRight);
        buttons.insert(GamepadButtonKey::South, InputAction::Select);
        buttons.insert(GamepadButtonKey::East, InputAction::Back);
        buttons.insert(GamepadButtonKey::West, InputAction::ToggleFavourite);
        buttons.insert(GamepadButtonKey::North, InputAction::ContextMenu);
        buttons.insert(GamepadButtonKey::LeftTrigger, InputAction::PrevChannel);
        buttons.insert(GamepadButtonKey::RightTrigger, InputAction::NextChannel);
        buttons.insert(GamepadButtonKey::Start, InputAction::TogglePlayerControls);
        buttons.insert(GamepadButtonKey::Select, InputAction::ToggleFullscreen);

        Self {
            buttons,
            deadzone: 0.28,
            repeat_initial_ms: 380,
            repeat_interval_ms: 110,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum StickDir {
    None,
    Up,
    Down,
    Left,
    Right,
}

/// Manages gamepad discovery, analog dead zones, debouncing, and controlled key repeat.
pub struct GamepadManager {
    gilrs: Option<Gilrs>,
    mapping: GamepadMapping,
    connected_names: Vec<String>,
    axis_x: f32,
    axis_y: f32,
    held_dir: StickDir,
    held_since: Option<Instant>,
    last_repeat: Option<Instant>,
    last_button_at: HashMap<GamepadButtonKey, Instant>,
}

impl GamepadManager {
    pub fn new(mapping: GamepadMapping) -> Self {
        let (gilrs, connected_names) = match Gilrs::new() {
            Ok(g) => {
                let names: Vec<String> = g
                    .gamepads()
                    .filter(|(_, gp)| gp.is_connected())
                    .map(|(_, gp)| gp.name().to_string())
                    .collect();
                tracing::info!("Initialized gilrs with {} connected gamepad(s)", names.len());
                (Some(g), names)
            }
            Err(e) => {
                tracing::warn!("Gamepad subsystem unavailable: {e}");
                (None, Vec::new())
            }
        };

        Self {
            gilrs,
            mapping,
            connected_names,
            axis_x: 0.0,
            axis_y: 0.0,
            held_dir: StickDir::None,
            held_since: None,
            last_repeat: None,
            last_button_at: HashMap::new(),
        }
    }

    pub fn set_deadzone(&mut self, deadzone: f32) {
        self.mapping.deadzone = deadzone.clamp(0.05, 0.85);
    }

    pub fn connected_gamepads(&self) -> &[String] {
        &self.connected_names
    }

    /// Polls pending gamepad events and returns normalized [`InputAction`]s.
    pub fn poll(&mut self) -> Vec<InputAction> {
        let mut actions = Vec::new();
        let Some(gilrs) = self.gilrs.as_mut() else {
            return actions;
        };

        let now = Instant::now();
        let debounce = Duration::from_millis(65);
        let mut topology_changed = false;

        while let Some(Event { event, .. }) = gilrs.next_event() {
            match event {
                EventType::Connected | EventType::Disconnected => {
                    topology_changed = true;
                }
                EventType::ButtonPressed(btn, _) => {
                    if let Some(key) = GamepadButtonKey::from_gilrs(btn) {
                        let debounced = self
                            .last_button_at
                            .get(&key)
                            .is_some_and(|t| now.duration_since(*t) < debounce);
                        if !debounced {
                            self.last_button_at.insert(key, now);
                            if let Some(&action) = self.mapping.buttons.get(&key) {
                                actions.push(action);
                            }
                        }
                    }
                }
                EventType::AxisChanged(Axis::LeftStickX, val, _) => {
                    self.axis_x = val;
                }
                EventType::AxisChanged(Axis::LeftStickY, val, _) => {
                    self.axis_y = val;
                }
                _ => {}
            }
        }

        if topology_changed {
            self.connected_names = gilrs
                .gamepads()
                .filter(|(_, gp)| gp.is_connected())
                .map(|(_, gp)| gp.name().to_string())
                .collect();
            tracing::info!(
                "Gamepad topology updated: {} connected",
                self.connected_names.len()
            );
        }

        // Convert left stick with deadzone into directional actions with controlled repeat.
        let dz = self.mapping.deadzone;
        let new_dir = if self.axis_x.abs() < dz && self.axis_y.abs() < dz {
            StickDir::None
        } else if self.axis_y.abs() >= self.axis_x.abs() {
            if self.axis_y > 0.0 {
                StickDir::Up
            } else {
                StickDir::Down
            }
        } else if self.axis_x < 0.0 {
            StickDir::Left
        } else {
            StickDir::Right
        };

        if new_dir != self.held_dir {
            self.held_dir = new_dir;
            self.held_since = (new_dir != StickDir::None).then_some(now);
            self.last_repeat = None;
            if let Some(act) = stick_dir_to_action(new_dir) {
                actions.push(act);
            }
        } else if new_dir != StickDir::None {
            if let Some(since) = self.held_since {
                let initial = Duration::from_millis(self.mapping.repeat_initial_ms);
                let interval = Duration::from_millis(self.mapping.repeat_interval_ms);
                if now.duration_since(since) >= initial {
                    let ready = self
                        .last_repeat
                        .is_none_or(|t| now.duration_since(t) >= interval);
                    if ready {
                        self.last_repeat = Some(now);
                        if let Some(act) = stick_dir_to_action(new_dir) {
                            actions.push(act);
                        }
                    }
                }
            }
        }

        actions
    }
}

fn stick_dir_to_action(dir: StickDir) -> Option<InputAction> {
    match dir {
        StickDir::None => None,
        StickDir::Up => Some(InputAction::NavigateUp),
        StickDir::Down => Some(InputAction::NavigateDown),
        StickDir::Left => Some(InputAction::NavigateLeft),
        StickDir::Right => Some(InputAction::NavigateRight),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_mapping_covers_spec_actions() {
        let map = GamepadMapping::default();
        assert_eq!(map.buttons.get(&GamepadButtonKey::South), Some(&InputAction::Select));
        assert_eq!(map.buttons.get(&GamepadButtonKey::East), Some(&InputAction::Back));
        assert_eq!(
            map.buttons.get(&GamepadButtonKey::West),
            Some(&InputAction::ToggleFavourite)
        );
        assert_eq!(
            map.buttons.get(&GamepadButtonKey::North),
            Some(&InputAction::ContextMenu)
        );
        assert_eq!(
            map.buttons.get(&GamepadButtonKey::LeftTrigger),
            Some(&InputAction::PrevChannel)
        );
        assert_eq!(
            map.buttons.get(&GamepadButtonKey::RightTrigger),
            Some(&InputAction::NextChannel)
        );
        assert_eq!(
            map.buttons.get(&GamepadButtonKey::Start),
            Some(&InputAction::TogglePlayerControls)
        );
        assert_eq!(
            map.buttons.get(&GamepadButtonKey::Select),
            Some(&InputAction::ToggleFullscreen)
        );
    }
}
