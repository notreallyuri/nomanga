use leptos::prelude::*;
use nomanga_dto::downloads::DownloadedManga;
use phosphor_leptos::{CARET_DOWN, IMAGE, Icon, TRASH};

use crate::components::nc::button::{Button, ButtonSize, ButtonVariant};
use crate::components::nc::skeleton::Skeleton;
use crate::components::settings::components::{SettingGroup, SettingSelect};
use crate::services::cache::format_bytes;
use crate::services::downloads::Downloads;
use crate::services::image::source_image_url;
use crate::services::settings::SettingsStore;

const CONCURRENCY_OPTIONS: [(&str, &str); 4] = [
    ("1", "1 chapter"),
    ("2", "2 chapters"),
    ("3", "3 chapters"),
    ("4", "4 chapters"),
];

fn concurrency_key(count: u32) -> &'static str {
    CONCURRENCY_OPTIONS
        .iter()
        .find(|(key, _)| key.parse() == Ok(count))
        .map(|(key, _)| *key)
        .unwrap_or("2")
}

#[component]
pub fn DownloadsSection() -> impl IntoView {
    let downloads = Downloads::expect();
    downloads.ensure_loaded();
    let store = SettingsStore::expect();

    view! {
        <SettingGroup title="Queue">
            <SettingSelect
                label="Simultaneous chapters"
                description="How many chapters download at once. A single source never runs more than two, and a lower number is gentler on the site."
                value=store
                    .bind_text(
                        |s| concurrency_key(s.system.concurrent_downloads),
                        |s, v| s.system.concurrent_downloads = v.parse().unwrap_or(2),
                    )
                options=CONCURRENCY_OPTIONS.to_vec()
            />
        </SettingGroup>

        {move || match (downloads.items.get(), downloads.error.get()) {
            (_, Some(err)) => view! { <p class="text-destructive text-sm">{err}</p> }.into_any(),
            (None, _) => {
                view! {
                    <div class="space-y-3">
                        <Skeleton class="h-14" />
                        <Skeleton class="h-14" />
                        <Skeleton class="h-14" />
                    </div>
                }
                    .into_any()
            }
            (Some(items), _) if items.is_empty() => {
                view! {
                    <p class="py-10 text-center text-muted-foreground text-sm">
                        "No downloads yet. Download a chapter from a series to read it offline."
                    </p>
                }
                    .into_any()
            }
            (Some(items), _) => {
                let total_bytes: f64 = items.iter().map(|m| m.total_bytes).sum();
                let total_chapters: usize = items.iter().map(|m| m.chapters.len()).sum();
                let series = items.len();
                view! {
                    <div>
                        <p class="mb-2 text-muted-foreground text-sm">
                            {format!(
                                "{total_chapters} chapter{} across {series} series · {}",
                                if total_chapters == 1 { "" } else { "s" },
                                format_bytes(total_bytes),
                            )}
                        </p>
                        <div class="divide-y divide-border">
                            {items
                                .into_iter()
                                .map(|manga| {
                                    view! { <MangaDownloads manga=manga downloads=downloads /> }
                                })
                                .collect_view()}
                        </div>
                    </div>
                }
                    .into_any()
            }
        }}
    }
}

#[component]
fn MangaDownloads(manga: DownloadedManga, downloads: Downloads) -> impl IntoView {
    let expanded = RwSignal::new(false);
    let manga = StoredValue::new(manga);

    let remove_all = move |_| {
        manga.with_value(|m| {
            downloads.delete(
                m.source_id.clone(),
                m.manga_id.clone(),
                m.chapters.iter().map(|c| c.chapter_id.clone()).collect(),
            )
        })
    };

    let chapter_count = manga.with_value(|m| m.chapters.len());
    let summary = manga.with_value(|m| {
        format!(
            "{chapter_count} chapter{} · {}",
            if chapter_count == 1 { "" } else { "s" },
            format_bytes(m.total_bytes),
        )
    });
    let title = manga.with_value(|m| m.title.clone());
    let cover = manga.with_value(|m| source_image_url(&m.source_id, &m.cover_url, true));

    view! {
        <div class="py-3">
            <div class="flex items-center gap-3">
                <button
                    type="button"
                    class="flex min-w-0 flex-1 items-center gap-3 text-left"
                    on:click=move |_| expanded.update(|open| *open = !*open)
                >
                    <span class=move || {
                        if expanded.get() {
                            "shrink-0 text-muted-foreground transition-transform"
                        } else {
                            "shrink-0 text-muted-foreground transition-transform -rotate-90"
                        }
                    }>
                        <Icon icon=CARET_DOWN size="14px" />
                    </span>

                    <Cover url=cover title=title.clone() />

                    <div class="min-w-0">
                        <p class="truncate font-medium text-sm">{title}</p>
                        <p class="text-muted-foreground text-xs">{summary}</p>
                    </div>
                </button>

                <Button size=ButtonSize::Icon variant=ButtonVariant::Ghost on_click=Callback::new(remove_all)>
                    <span class="text-destructive">
                        <Icon icon=TRASH />
                    </span>
                </Button>
            </div>

            <Show when=move || expanded.get()>
                <div class="mt-2 ml-6 space-y-0.5 border-border border-l pl-4">
                    {manga
                        .with_value(|m| {
                            m.chapters
                                .iter()
                                .map(|chapter| {
                                    let chapter_id = chapter.chapter_id.clone();
                                    let source_id = m.source_id.clone();
                                    let manga_id = m.manga_id.clone();
                                    view! {
                                        <div class="flex items-center gap-2 py-1 text-sm">
                                            <span class="min-w-0 flex-1 truncate">
                                                {chapter.title.clone()}
                                            </span>
                                            <span class="shrink-0 text-muted-foreground text-xs tabular-nums">
                                                {format!(
                                                    "{}p · {}",
                                                    chapter.page_count,
                                                    format_bytes(chapter.total_bytes),
                                                )}
                                            </span>
                                            <Button
                                                class="size-7"
                                                size=ButtonSize::Icon
                                                variant=ButtonVariant::Ghost
                                                on_click=Callback::new(move |_| {
                                                    downloads
                                                        .delete(
                                                            source_id.clone(),
                                                            manga_id.clone(),
                                                            vec![chapter_id.clone()],
                                                        )
                                                })
                                            >
                                                <span class="text-muted-foreground">
                                                    <Icon icon=TRASH size="14px" />
                                                </span>
                                            </Button>
                                        </div>
                                    }
                                })
                                .collect_view()
                        })}
                </div>
            </Show>
        </div>
    }
}

#[component]
fn Cover(url: String, title: String) -> impl IntoView {
    let failed = RwSignal::new(false);
    let missing = url.is_empty();

    view! {
        <Show
            when=move || missing || failed.get()
            fallback={
                let url = url.clone();
                let title = title.clone();
                move || {
                    view! {
                        <img
                            src=url.clone()
                            alt=title.clone()
                            class="h-12 w-9 shrink-0 rounded object-cover"
                            on:error=move |_| failed.set(true)
                        />
                    }
                }
            }
        >
            <div class="flex h-12 w-9 shrink-0 items-center justify-center rounded bg-muted">
                <span class="text-muted-foreground">
                    <Icon icon=IMAGE size="16px" />
                </span>
            </div>
        </Show>
    }
}
