use leptos::prelude::*;

/// Minimal hand-inked manga double-panel emblem matching the project's docs
/// mark. Uses `currentColor` for ink strokes and `--primary` for the hanko seal
/// so it adapts automatically across light, dark, and themed palettes.
#[component]
pub fn BrandMark(#[prop(optional, into)] class: String) -> impl IntoView {
    let class = if class.is_empty() {
        "size-5 shrink-0".to_owned()
    } else {
        class
    };

    view! {
        <svg aria-hidden="true" class=class fill="none" viewBox="0 0 24 24">
            <path
                d="M3.2 4.6C8.8 3.9 15.2 4.4 20.6 3.9C21.1 9.5 20.4 14.9 20.9 19.7C15.1 20.3 9.2 19.6 3.5 20.1C2.9 14.8 3.6 9.6 3.2 4.6Z"
                stroke="currentColor"
                stroke-linecap="round"
                stroke-linejoin="round"
                stroke-width="1.65"
            />
            <path
                d="M11.8 4.4C12.2 9.4 11.5 14.7 12.1 19.7"
                stroke="currentColor"
                stroke-linecap="round"
                stroke-width="1.45"
            />
            <path
                d="M3.4 13.7C6.2 13.3 9.1 13.6 11.8 13.4"
                stroke="currentColor"
                stroke-linecap="round"
                stroke-width="1.45"
            />
            <circle cx="16.4" cy="9.2" r="1.75" fill="var(--primary)" />
        </svg>
    }
}

/// Subtle hand-drawn brush stroke underline beneath primary page headings.
#[component]
pub fn SketchRule(#[prop(optional, into)] class: String) -> impl IntoView {
    let class = if class.is_empty() {
        "mt-1 h-2 w-16 text-primary/85".to_owned()
    } else {
        class
    };

    view! {
        <svg
            aria-hidden="true"
            class=class
            fill="none"
            preserveAspectRatio="none"
            viewBox="0 0 120 10"
        >
            <path
                d="M2 6.8C32 3.2 68 8.2 96 4.5C106 3.2 114 4.8 118 5.8"
                stroke="currentColor"
                stroke-linecap="round"
                stroke-width="2.2"
            />
        </svg>
    }
}
