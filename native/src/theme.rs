//! Colours of the five themes (0xRRGGBBAA). Text is at least 4.5:1 on its background.
use crate::{gfx::Color, model};

#[derive(PartialEq, Clone, Copy)]
pub enum Kind { Flat, Mc, Glass }
pub struct Theme {
    pub kind: Kind, pub dark: bool,
    pub bg: Color, pub side: Color, pub panel: Color, pub panel2: Color, pub line: Color, pub ink: Color, pub muted: Color,
    pub accent: Color, pub accent_soft: Color, pub accent_ink: Color,
    pub col: Color, pub col_soft: Color, pub done: Color, pub done_soft: Color, pub done_ink: Color, pub danger: Color, pub danger_ink: Color,
    pub seg: Color, pub seg_on: Color, pub edge: Color, pub faint: Color, pub toast: Color, pub toast_ink: Color, pub veil: Color,
    pub hi: Color, pub lo: Color, // Minecraft bevels
    pub tile: &'static str, pub shade: Color,
}
impl Theme {
    pub fn mc(&self) -> bool { self.kind == Kind::Mc }
    pub fn glass(&self) -> bool { self.kind == Kind::Glass }
}
const LIGHT: Theme = Theme {
    kind: Kind::Flat, dark: false, bg: 0xf7f9fcff, side: 0xffffffff, panel: 0xffffffff, panel2: 0xf1f5faff, line: 0xe3e9f1ff, ink: 0x0f1b2dff, muted: 0x55647aff,
    accent: 0x2563ebff, accent_soft: 0xe8f0feff, accent_ink: 0x1d4fd0ff, col: 0x2563ebff, col_soft: 0xf2f7ffff, done: 0x15803dff, done_soft: 0xe9f7efff, done_ink: 0x166534ff, danger: 0xc0392bff, danger_ink: 0xc0392bff,
    seg: 0xe9eef5ff, seg_on: 0xffffffff, edge: 0xc3ceddff, faint: 0x8c9ab0ff, toast: 0x0f1b2dff, toast_ink: 0xffffffff, veil: 0x0f1b2d59, hi: 0, lo: 0, tile: "", shade: 0,
};
const DARK: Theme = Theme {
    kind: Kind::Flat, dark: true, bg: 0x0f141cff, side: 0x131924ff, panel: 0x18202cff, panel2: 0x212b3aff, line: 0x293446ff, ink: 0xe8edf5ff, muted: 0x9aa8bcff,
    accent: 0x3b7bf6ff, accent_soft: 0x1b2d4fff, accent_ink: 0x8db5ffff, col: 0x3b7bf6ff, col_soft: 0x1a2538ff, done: 0x1f8a4cff, done_soft: 0x15301fff, done_ink: 0x6fd598ff, danger: 0xc0392bff, danger_ink: 0xe5695cff,
    seg: 0x0b1017ff, seg_on: 0x2a3648ff, edge: 0x3d4b61ff, faint: 0x7d8ba1ff, toast: 0xe8edf5ff, toast_ink: 0x0f141cff, veil: 0x00000099, hi: 0, lo: 0, tile: "", shade: 0,
};
const MC_LIGHT: Theme = Theme {
    kind: Kind::Mc, dark: false, bg: 0xd9cb97ff, side: 0xc6c6c6ff, panel: 0xc6c6c6ff, panel2: 0xb4b4b4ff, line: 0x9c9c9cff, ink: 0x2b2b2bff, muted: 0x474747ff,
    accent: 0x5b8731ff, accent_soft: 0xb9cfa3ff, accent_ink: 0x2c4a12ff, col: 0x3c8dbcff, col_soft: 0xb7c6d1ff, done: 0x4c8a2bff, done_soft: 0xb4cba0ff, done_ink: 0x274610ff, danger: 0xb02e26ff, danger_ink: 0x9a1f18ff,
    seg: 0x8b8b8bff, seg_on: 0xdededeff, edge: 0x6f6f6fff, faint: 0x5a5a5aff, toast: 0x212121ff, toast_ink: 0xffffffff, veil: 0x00000088, hi: 0xffffffff, lo: 0x555555ff, tile: "ui/mc/bg-light", shade: 0xded09e9e,
};
const MC_DARK: Theme = Theme {
    kind: Kind::Mc, dark: true, bg: 0x1c1511ff, side: 0x2f2f33ff, panel: 0x2f2f33ff, panel2: 0x3b3b40ff, line: 0x48484fff, ink: 0xf2f2f2ff, muted: 0xb5b5b5ff,
    accent: 0x5b8731ff, accent_soft: 0x34491fff, accent_ink: 0xb7e08aff, col: 0x3c8dbcff, col_soft: 0x2c3b47ff, done: 0x4c8a2bff, done_soft: 0x2c4020ff, done_ink: 0xa9dc7fff, danger: 0xb02e26ff, danger_ink: 0xff8c80ff,
    seg: 0x1b1b1eff, seg_on: 0x55555dff, edge: 0x6d6d76ff, faint: 0xa0a0a8ff, toast: 0x100010ff, toast_ink: 0xffffffff, veil: 0x000000aa, hi: 0x5e5e66ff, lo: 0x151517ff, tile: "ui/mc/bg-dark", shade: 0x100b08b8,
};
const GLASS: Theme = Theme {
    kind: Kind::Glass, dark: true, bg: 0x0d1120ff, side: 0xffffff0f, panel: 0xffffff12, panel2: 0xffffff17, line: 0xffffff1a, ink: 0xf3f6ffff, muted: 0xb9c2dcff,
    accent: 0x3d8bffff, accent_soft: 0x5a9bff38, accent_ink: 0xa9ccffff, col: 0x4a94ffff, col_soft: 0x6ea5ff1f, done: 0x26a862ff, done_soft: 0x3cd78229, done_ink: 0x92efbbff, danger: 0xc9402fff, danger_ink: 0xff8478ff,
    seg: 0x00000040, seg_on: 0xffffff2b, edge: 0xffffff47, faint: 0xaab4d0ff, toast: 0x2a3252f2, toast_ink: 0xffffffff, veil: 0x04060e8c, hi: 0, lo: 0, tile: "", shade: 0,
};
pub fn theme(t: model::Theme) -> &'static Theme {
    match t { model::Theme::Light => &LIGHT, model::Theme::Dark => &DARK, model::Theme::McLight => &MC_LIGHT, model::Theme::McDark => &MC_DARK, model::Theme::Glass => &GLASS }
}

/// Line icons on a 24 × 24 grid; the Minecraft themes use item sprites from icons\ui instead, except for plain controls.
pub fn icon_path(name: &str) -> &'static str {
    match name {
        "pick" => "M14 3H6a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V9zM14 3v6h6M12 12v6M9 15h6",
        "materials" => "M10 6h11M10 12h11M10 18h11M3 6l1.5 1.5L7 5M3 12l1.5 1.5L7 11M3 18l1.5 1.5L7 17",
        "plan" => "M12 21v-9M12 12c0-4 3-7 8-7 0 5-3 7-8 7M12 15c0-3-2.5-5.5-8-5.5 0 4 3 5.5 8 5.5",
        "maps" => "M3 6l6-3 6 3 6-3v15l-6 3-6-3-6 3zM9 3v15M15 6v15",
        "settings" => "M4 6h9M17 6h3M4 12h3M11 12h9M4 18h9M17 18h3M15 4v4M9 10v4M15 16v4",
        "mini" => "M21 10V6a2 2 0 0 0-2-2H5a2 2 0 0 0-2 2v11a2 2 0 0 0 2 2h5M14 14h7v6h-7z",
        "main" => "M4 5h16v14H4zM4 9h16",
        "pin" => "M12 16v5M8 3h8M9 3v6l-3 4v3h12v-3l-3-4V3",
        "note" | "rename" => "M12 20h9M16.5 3.5a2.1 2.1 0 0 1 3 3L7 19l-4 1 1-4z",
        "raw" => "M12 3l9 5-9 5-9-5zM3 13l9 5 9-5",
        "history" => "M12 7v5l3 2M21 12a9 9 0 1 1-18 0 9 9 0 0 1 18 0z",
        "duplicate" => "M9 9h11v11H9zM5 15H4V4h11v1",
        "reset" => "M3 4v5h5M3.5 9A9 9 0 1 1 3 13",
        "delete" => "M4 7h16M9 7V4h6v3M6 7l1 13h10l1-13M10 11v5M14 11v5",
        "search" => "M18 11a7 7 0 1 1-14 0 7 7 0 0 1 14 0zM21 21l-5-5",
        "export" => "M12 15V4M8 8l4-4 4 4M4 15v5h16v-5",
        "import" => "M12 4v11M8 11l4 4 4-4M4 15v5h16v-5",
        "folder" => "M3 6h6l2 3h10v10H3z",
        "owned" => "M21 12a9 9 0 1 1-18 0 9 9 0 0 1 18 0zM8 12l3 3 5-6",
        "check" => "M5 12l5 5L20 7",
        "close" => "M6 6l12 12M18 6L6 18",
        "nofarm" => "M21 12a9 9 0 1 1-18 0 9 9 0 0 1 18 0zM6 6l12 12",
        "nonfarm" => "M3 20l6-12 4 7 2-3 6 8z",
        "unknown" => "M21 12a9 9 0 1 1-18 0 9 9 0 0 1 18 0zM9.5 9.5a2.5 2.5 0 1 1 3.5 2.3c-.7.3-1 .8-1 1.7M12 17h.01",
        "build" => "M12 21V10M4 21V14M20 21V5M2 21h20",
        "warning" => "M12 4l10 17H2zM12 10v5M12 18h.01",
        "location" => "M12 21c5-5 7-8 7-11a7 7 0 1 0-14 0c0 3 2 6 7 11zM14.5 10a2.5 2.5 0 1 1-5 0 2.5 2.5 0 0 1 5 0z",
        "language" => "M21 12a9 9 0 1 1-18 0 9 9 0 0 1 18 0zM3 12h18M12 3c3 3 3 15 0 18M12 3c-3 3-3 15 0 18",
        "animation" => "M13 3L5 14h6l-1 7 8-11h-6z",
        "sort" => "M8 4v16M4 16l4 4 4-4M16 20V4M12 8l4-4 4 4",
        "theme" => "M12 3a9 9 0 1 0 0 18c2 0 2-1.5 1.5-2.5-.7-1.5.3-3 2-3H18a3 3 0 0 0 3-3C21 7 17 3 12 3zM7.5 12h.01M9.5 8h.01M14.5 8h.01",
        "chevron" => "M9 6l6 6-6 6",
        "menu" => "M5 12h.01M12 12h.01M19 12h.01",
        _ => "",
    }
}
pub fn icon_is_shape(name: &str) -> bool { matches!(name, "chevron" | "menu" | "sort") }
