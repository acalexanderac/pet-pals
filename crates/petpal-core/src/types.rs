use serde::{Deserialize, Serialize};

/// Logical canvas dimensions (1x source pixels) including headroom for floating particles.
/// The 48x48 pet cell sits at x=[8..56], y=[16..64], leaving 16px above the head and 8px on each side.
pub const CANVAS_W: u32 = 64;
pub const CANVAS_H: u32 = 64;
pub const CELL_OFFSET_X: i32 = 8;
pub const CELL_OFFSET_Y: i32 = 16;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PxPoint {
    pub x: i32,
    pub y: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PxSize {
    pub w: u32,
    pub h: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Rect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl Rect {
    pub fn width(&self) -> i32 {
        (self.right - self.left).max(0)
    }

    pub fn height(&self) -> i32 {
        (self.bottom - self.top).max(0)
    }

    pub fn contains(&self, p: PxPoint) -> bool {
        p.x >= self.left && p.x < self.right && p.y >= self.top && p.y < self.bottom
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ActionKind {
    Idle,
    Sit,
    Sleep,
    Play,
    Zoomin,
}

impl ActionKind {
    pub const ALL: [ActionKind; 5] = [
        ActionKind::Idle,
        ActionKind::Sit,
        ActionKind::Sleep,
        ActionKind::Play,
        ActionKind::Zoomin,
    ];

    pub fn as_str(&self) -> &'static str {
        match self {
            ActionKind::Idle => "idle",
            ActionKind::Sit => "sit",
            ActionKind::Sleep => "sleep",
            ActionKind::Play => "play",
            ActionKind::Zoomin => "zoomin",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum LoopMode {
    #[default]
    Loop,
    Pingpong,
    Once,
    HoldLast,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum PersonalityPreset {
    #[default]
    Velcro,
    Chill,
    Gremlin,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PerchMode {
    #[default]
    ActiveWindow,
    TaskbarOnly,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ScaleMode {
    #[default]
    Auto,
    Fixed(u32),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WinState {
    Normal,
    Maximized,
    Fullscreen,
    Minimized,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WinInfo {
    pub id: u64,
    pub frame: Rect,
    pub state: WinState,
    pub is_dragging: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Monitor {
    pub rect: Rect,
    pub work: Rect,
    pub dpi: u32,
    pub primary: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Caps {
    pub perch_on_windows: bool,
    pub alpha_hit_test: bool,
    pub capture_exclusion: bool,
    pub fullscreen_detect: bool,
}

/// Read-only OS desktop snapshot queried by the pure engine.
pub trait Desktop {
    fn caps(&self) -> Caps;
    fn monitors(&self) -> &[Monitor];
    fn target(&self) -> Option<WinInfo>;
    fn quiet_mode(&self) -> bool;
    fn afk_ms(&self) -> u64;
    fn cursor(&self) -> Option<PxPoint>;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PointerEv {
    Down { screen: PxPoint, local: PxPoint },
    Move { screen: PxPoint, local: PxPoint },
    Up { screen: PxPoint, local: PxPoint },
    DoubleClick { screen: PxPoint, local: PxPoint },
    Hover { screen: PxPoint, local: PxPoint },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuCmd {
    ForceAction(ActionKind),
    SetPerchMode(PerchMode),
    SetPersonality(PersonalityPreset),
    SetScale(ScaleMode),
    ToggleCaptureExcluded,
    ToggleHalo,
    TogglePaused,
    Shoo,
    ThrowToy(crate::toy::ToyKind),
    ClearToy,
    ResetDefaultPet,
}

#[derive(Debug, Clone)]
pub enum Event {
    Tick { now_ms: u64 },
    TargetChanged { now_ms: u64 },
    TargetMoved { now_ms: u64 },
    TargetGone { now_ms: u64 },
    TargetDragStart { now_ms: u64 },
    TargetDragEnd { now_ms: u64 },
    DisplaysChanged { now_ms: u64 },
    Pointer { now_ms: u64, ev: PointerEv },
    ToyPointer { now_ms: u64, ev: PointerEv },
    Menu { now_ms: u64, cmd: MenuCmd },
    SystemSuspended { suspended: bool, now_ms: u64 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Out {
    pub dirty_pixels: bool,
    pub dirty_place: bool,
    pub visible: bool,
    pub origin: PxPoint,
    pub size: PxSize,
    pub scale: u32,
    pub opacity: u8,
    pub click_through_all: bool,
    pub capture_excluded: bool,
    /// Optional interactive desktop toy window output.
    pub toy: crate::toy::ToyOut,
    /// Milliseconds until the next timer wakeup, or `None` when completely asleep (0 wakeups).
    pub next_wake_ms: Option<u32>,
}
