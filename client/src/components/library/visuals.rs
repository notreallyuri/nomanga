use phosphor_leptos::{
    ALIEN, BOOK_OPEN, BOOKMARK_SIMPLE, CROWN, EYE, FIRE, FLASK, GHOST, HEART, IconData, LIGHTNING,
    MASK_HAPPY, PAW_PRINT, SKULL, SPARKLE, STAR, SWORD,
};

pub const CATEGORY_COLORS: [&str; 8] = [
    "#ef4444", "#f97316", "#eab308", "#22c55e", "#14b8a6", "#3b82f6", "#8b5cf6", "#ec4899",
];

pub const CATEGORY_ICONS: [(&str, IconData); 16] = [
    ("book", BOOK_OPEN),
    ("bookmark", BOOKMARK_SIMPLE),
    ("heart", HEART),
    ("star", STAR),
    ("fire", FIRE),
    ("sparkle", SPARKLE),
    ("lightning", LIGHTNING),
    ("crown", CROWN),
    ("eye", EYE),
    ("ghost", GHOST),
    ("skull", SKULL),
    ("sword", SWORD),
    ("alien", ALIEN),
    ("mask", MASK_HAPPY),
    ("paw", PAW_PRINT),
    ("flask", FLASK),
];

pub fn category_icon(key: Option<&str>) -> Option<IconData> {
    let key = key?;

    CATEGORY_ICONS
        .iter()
        .find(|(name, _)| *name == key)
        .map(|(_, icon)| *icon)
}
