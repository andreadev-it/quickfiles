use gpui::Hsla;

pub const BACKGROUND: Hsla = Hsla {
    h: 0.0, s: 0.0, l: 0.15, a: 1.0
};

pub const BACKGROUND_ACTIVE: Hsla = Hsla {
    h: 0.0, s: 0.0, l: 0.13, a: 1.0
};

pub const BACKGROUND_ALT: Hsla = Hsla {
    h: 0.0, s: 0.0, l: 0.1, a: 1.0
};

pub const BACKGROUND_MARK: Hsla = Hsla {
    h: 0.0, s: 0.5, l: 0.35, a: 1.0
};

pub const TEXT: Hsla = Hsla {
    h: 0.0, s: 0.0, l: 0.8, a: 1.0
};

/// Background of a selected item under the cursor: a bit darker than `TEXT`,
/// the background of the selected items
pub const BACKGROUND_SELECTED_CURRENT: Hsla = Hsla {
    h: 0.0, s: 0.0, l: 0.65, a: 1.0
};

pub const TEXT_MUTED: Hsla = Hsla {
    h: 0.0, s: 0.0, l: 0.5, a: 1.0
};

pub const TEXT_HIGHLIGHTED: Hsla = Hsla {
    h: 0.0, s: 0.0, l: 1.0, a: 1.0
};

pub const TEXT_COLOR_DIR: Hsla = Hsla {
    h: 0.3, s: 1.0, l: 0.5, a: 1.0
};

pub const BORDER_COLOR: Hsla = Hsla {
    h: 0.0, s: 0.0, l: 0.3, a: 1.0
};
