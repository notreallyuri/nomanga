use leptos::prelude::*;
use leptos_router::hooks::{use_location, use_navigate};
use nocomponents::utils::types::StyledRender;
use phosphor_leptos::{BOOKS, CLOCK, COMPASS, HOUSE, Icon, IconData, SLIDERS_HORIZONTAL};

use crate::components::nc::sidebar::*;
use crate::components::settings::context::UISettingsContext;
use crate::components::source_icon::SourceIcon;
use crate::routes::paths::browse_source_path;
use crate::services::settings::SettingsStore;
use crate::services::sources::Sources;

pub struct NavItem {
    pub name: &'static str,
    pub path: &'static str,
    pub icon: IconData,
}

pub struct NavSection {
    pub title: &'static str,
    pub items: &'static [NavItem],
}

pub const NAV_SECTIONS: &[NavSection] = &[
    NavSection {
        title: "Library",
        items: &[
            NavItem {
                name: "Home",
                path: "/",
                icon: HOUSE,
            },
            NavItem {
                name: "Library",
                path: "/library",
                icon: BOOKS,
            },
            NavItem {
                name: "History",
                path: "/history",
                icon: CLOCK,
            },
        ],
    },
    NavSection {
        title: "Discover",
        items: &[NavItem {
            name: "Browse",
            path: "/browse",
            icon: COMPASS,
        }],
    },
];

#[component]
pub fn NavMain() -> impl IntoView {
    view! {
        {NAV_SECTIONS
            .iter()
            .map(|section| {
                view! {
                    <SidebarGroup>
                        <SidebarGroupLabel class="font-mono text-sidebar-foreground/60 text-xs italic">
                            {section.title}
                        </SidebarGroupLabel>
                        <SidebarMenu>
                            {section
                                .items
                                .iter()
                                .map(|item| {
                                    let pinned = item.path == "/browse";
                                    view! {
                                        <NavLink item=item />
                                        <Show when=move || pinned>
                                            <NavPinnedSources />
                                        </Show>
                                    }
                                })
                                .collect_view()}
                        </SidebarMenu>
                    </SidebarGroup>
                }
            })
            .collect_view()}
    }
}

#[component]
fn NavLink(item: &'static NavItem) -> impl IntoView {
    let location = use_location();
    let navigate = use_navigate();

    let store = SettingsStore::expect();

    // Exact, not a prefix: `/browse/<source>` starts with `/browse`, so a prefix
    // match lit Browse up on every source page as well as the source's own row.
    // Browse still owns the source pages that have no row of their own, or a
    // viewer on an unpinned source would have nothing highlighted at all.
    let active = Signal::derive(move || {
        let path = location.pathname.get();

        if path == item.path {
            return true;
        }

        if item.path != "/browse" {
            return false;
        }

        path.starts_with("/browse/")
            && !store
                .pinned_sources()
                .get()
                .iter()
                .any(|pinned| browse_source_path(pinned) == path)
    });

    view! {
        <SidebarMenuItem>
            <SidebarMenuButton
                active=active
                tooltip=Signal::derive(move || item.name.to_string())
                class="data-[active=true]:bg-primary data-[active=true]:text-primary-foreground data-[active=true]:shadow-[2px_2px_0_var(--panel-shadow)]"
                render=Callback::new(move |styled: StyledRender| {
                    let navigate = navigate.clone();
                    view! {
                        <a
                            node_ref=styled.node_ref
                            class=move || styled.class.get()
                            href=item.path
                            on:click=move |ev: leptos::ev::MouseEvent| {
                                if ev.ctrl_key() || ev.meta_key() {
                                    return;
                                }
                                ev.prevent_default();
                                navigate(item.path, Default::default());
                            }
                        >
                            <Icon icon=item.icon />
                            <span>{item.name}</span>
                        </a>
                    }
                        .into_any()
                })
            />
        </SidebarMenuItem>
    }
}

#[component]
pub fn NavSettings() -> impl IntoView {
    let ctx = UISettingsContext::expect();

    view! {
        <SidebarGroup>
            <SidebarMenu>
                <SidebarMenuItem>
                    <SidebarMenuButton
                        active=Signal::derive(move || ctx.open.get())
                        tooltip=Signal::derive(|| "Settings".to_string())
                        class="cursor-pointer data-[active=true]:bg-primary data-[active=true]:text-primary-foreground"
                        render=Callback::new(move |styled: StyledRender| {
                            view! {
                                <button
                                    type="button"
                                    node_ref=styled.node_ref
                                    class=move || styled.class.get()
                                    on:click=move |_| ctx.open.set(true)
                                >
                                    <Icon icon=SLIDERS_HORIZONTAL />
                                    <span>"Settings"</span>
                                </button>
                            }
                                .into_any()
                        })
                    />
                </SidebarMenuItem>
            </SidebarMenu>
        </SidebarGroup>
    }
}

#[component]
fn NavPinnedSources() -> impl IntoView {
    let store = SettingsStore::expect();
    let sources = Sources::expect();
    let pinned = store.pinned_sources();

    // The sidebar is the first thing to want the source list, and it outlives
    // every route that used to be the one loading it.
    sources.ensure_loaded();

    // A pin outlives the source it points at: the extension can be uninstalled
    // or switched off long after being pinned, and neither clears the setting.
    let entries = Signal::derive(move || {
        let rows = sources.rows.get().unwrap_or_default();
        pinned
            .get()
            .into_iter()
            .filter_map(|id| {
                rows.iter()
                    .find(|row| row.info.id == id && row.preference.enabled)
                    .map(|row| row.info.clone())
            })
            .collect::<Vec<_>>()
    });

    view! {
        {move || {
            entries
                .get()
                .into_iter()
                .map(|info| view! { <PinnedSource info=info /> })
                .collect_view()
        }}
    }
}

#[component]
fn PinnedSource(info: nomanga_core::extension::source::SourceInfo) -> impl IntoView {
    let location = use_location();
    let navigate = use_navigate();
    let path = browse_source_path(&info.id);
    let target = path.clone();

    let active = Signal::derive({
        let path = path.clone();
        move || location.pathname.get() == path
    });

    let name = info.name.clone();
    let icon_url = info.icon_url.clone();

    view! {
        <SidebarMenuItem>
            <SidebarMenuButton
                active=active
                tooltip=Signal::derive({
                    let name = name.clone();
                    move || name.clone()
                })
                class="data-[active=true]:bg-primary data-[active=true]:text-primary-foreground data-[active=true]:shadow-[2px_2px_0_var(--panel-shadow)]"
                render=Callback::new(move |styled: StyledRender| {
                    let navigate = navigate.clone();
                    let target = target.clone();
                    let name = name.clone();
                    let icon_url = icon_url.clone();
                    view! {
                        <a
                            node_ref=styled.node_ref
                            class=move || styled.class.get()
                            href=target.clone()
                            on:click=move |ev: leptos::ev::MouseEvent| {
                                if ev.ctrl_key() || ev.meta_key() {
                                    return;
                                }
                                ev.prevent_default();
                                navigate(&target, Default::default());
                            }
                        >
                            <SourceIcon
                                url=icon_url.clone()
                                name=name.clone()
                                class="size-4 rounded-sm"
                                icon_size=14
                            />
                            <span class="truncate">{name.clone()}</span>
                        </a>
                    }
                        .into_any()
                })
            />
        </SidebarMenuItem>
    }
}
