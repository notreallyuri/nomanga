use leptos::prelude::*;
use nomanga_core::extension::source::SourceInfo;
use phosphor_leptos::{
    ARROW_CLOCKWISE, CLOUD_ARROW_DOWN, GLOBE, Icon, PLUGS, TRASH, UPLOAD_SIMPLE, WARNING,
};

use crate::components::nc::badge::{Badge, BadgeVariant};
use crate::components::nc::button::{Button, ButtonSize, ButtonVariant};
use crate::components::nc::card::Card;
use crate::components::nc::collapsible::*;
use crate::components::nc::dialog::*;
use crate::components::nc::input::Input;
use crate::components::nc::skeleton::Skeleton;
use crate::components::settings::components::SettingGroup;
use crate::services::deep_link::DeepLink;
use crate::services::extensions::{Extensions, RepositoryOffer};

#[component]
pub fn ExtensionSection() -> impl IntoView {
    let extensions = Extensions::expect();
    extensions.ensure_loaded();
    let offers = extensions.offers();

    let confirming = RwSignal::new(None::<RepositoryOffer>);

    let available = Signal::derive(move || {
        let installed: Vec<String> = extensions
            .installed
            .get()
            .unwrap_or_default()
            .into_iter()
            .map(|e| e.info.id)
            .collect();

        offers
            .get()
            .into_iter()
            .filter(|offer| !installed.contains(&offer.extension.info.id))
            .collect::<Vec<_>>()
    });

    view! {
        <SettingGroup title="Sources of extensions">
            <RepositoryGroup extensions=extensions />
        </SettingGroup>

        <SettingGroup title=move || {
            match extensions.installed.get().map(|i| i.len()).unwrap_or_default() {
                0 => "Installed".to_owned(),
                n => format!("Installed ({n})"),
            }
        }>
            <Show when=move || extensions.installed.get().is_none()>
                <Skeleton class="h-20" />
            </Show>

            {move || {
                extensions
                    .error
                    .get()
                    .map(|err| view! { <p class="text-destructive text-sm">{err}</p> })
            }}

            <Show when=move || {
                extensions.installed.get().is_some_and(|i| i.is_empty())
            }>
                <div class="flex flex-col items-center gap-2 py-10 text-center">
                    <span class="text-muted-foreground">
                        <Icon icon=PLUGS size="32px" />
                    </span>
                    <p class="text-muted-foreground text-sm">
                        "No extensions installed. Add a repository above, or install a file."
                    </p>
                </div>
            </Show>

            <div class="flex flex-col gap-3 py-2">
                {move || {
                    let offers = offers.get();
                    extensions
                        .installed
                        .get()
                        .unwrap_or_default()
                        .into_iter()
                        .map(|extension| {
                            let update = offers
                                .iter()
                                .find(|o| {
                                    o.extension.info.id == extension.info.id
                                        && o.extension.info.version != extension.info.version
                                })
                                .cloned();
                            let id = extension.info.id.clone();
                            let name = extension.info.name.clone();
                            view! {
                                <ExtensionCard
                                    name=extension.info.name.clone()
                                    version=extension.info.version.clone()
                                    author=extension.info.author.clone()
                                    sources=extension.sources.clone()
                                >
                                    {update
                                        .map(|update| {
                                            let version = update.extension.info.version.clone();
                                            let unsupported = update.unsupported;
                                            view! {
                                                <Button
                                                    size=ButtonSize::Sm
                                                    disabled=Signal::derive(move || {
                                                        extensions.busy.get() || unsupported
                                                    })
                                                    on_click=Callback::new(move |_| {
                                                        confirming.set(Some(update.clone()))
                                                    })
                                                >
                                                    <Icon icon=CLOUD_ARROW_DOWN />
                                                    {format!("Update to {version}")}
                                                </Button>
                                            }
                                        })}
                                    <Button
                                        size=ButtonSize::Icon
                                        variant=ButtonVariant::Ghost
                                        disabled=Signal::derive(move || extensions.busy.get())
                                        on_click=Callback::new(move |_| {
                                            extensions.uninstall(id.clone(), name.clone())
                                        })
                                    >
                                        <Icon icon=TRASH />
                                    </Button>
                                </ExtensionCard>
                            }
                        })
                        .collect_view()
                }}
            </div>
        </SettingGroup>

        <Show when=move || !available.get().is_empty()>
            <SettingGroup title=move || format!("Available ({})", available.get().len())>
                <div class="flex flex-col gap-3 py-2">
                    {move || {
                        available
                            .get()
                            .into_iter()
                            .map(|offer| {
                                let unsupported = offer.unsupported;
                                let abi = offer.extension.info.abi_version;
                                let picked = offer.clone();
                                view! {
                                    <ExtensionCard
                                        name=offer.extension.info.name.clone()
                                        version=offer.extension.info.version.clone()
                                        author=offer.extension.info.author.clone()
                                        sources=offer.extension.sources.clone()
                                        unsupported_abi=unsupported.then_some(abi)
                                    >
                                        <Button
                                            size=ButtonSize::Sm
                                            disabled=Signal::derive(move || {
                                                unsupported || extensions.busy.get()
                                            })
                                            on_click=Callback::new(move |_| {
                                                confirming.set(Some(picked.clone()))
                                            })
                                        >
                                            <Icon icon=CLOUD_ARROW_DOWN />
                                            "Install"
                                        </Button>
                                    </ExtensionCard>
                                }
                            })
                            .collect_view()
                    }}
                </div>
            </SettingGroup>
        </Show>

        <SettingGroup title="Add manually">
            <div class="py-4">
                <Button
                    variant=ButtonVariant::Outline
                    disabled=Signal::derive(move || extensions.busy.get())
                    on_click=Callback::new(move |_| extensions.install_from_file())
                >
                    <Icon icon=UPLOAD_SIMPLE />
                    "Install from file…"
                </Button>
                <p class="mt-2 text-muted-foreground text-xs">
                    "For a `.wasm` you built yourself. Extensions are sandboxed and can only reach the domains they declare."
                </p>
            </div>
        </SettingGroup>

        <InstallDialog confirming=confirming extensions=extensions />
    }
}

#[component]
fn ExtensionCard(
    name: String,
    version: String,
    author: String,
    sources: Vec<SourceInfo>,
    #[prop(default = None)] unsupported_abi: Option<u32>,
    children: Children,
) -> impl IntoView {
    let nsfw = sources.iter().any(|s| s.nsfw);
    let count = sources.len();
    let names = sources
        .iter()
        .map(|s| s.name.clone())
        .collect::<Vec<_>>()
        .join(", ");

    view! {
        <Card class="flex flex-row items-start gap-4 p-4">
            <div class="min-w-0 flex-1">
                <div class="flex items-baseline gap-2">
                    <p class="truncate font-medium">{name}</p>
                    <span class="text-muted-foreground text-xs">{format!("v{version}")}</span>
                    <Show when=move || nsfw>
                        <Badge variant=BadgeVariant::Destructive>"18+"</Badge>
                    </Show>
                </div>
                <p class="text-muted-foreground text-xs">{format!("by {author}")}</p>
                <p class="mt-2 text-xs">
                    {format!("{count} {}: ", if count == 1 { "source" } else { "sources" })}
                    <span class="text-muted-foreground">{names}</span>
                </p>
                {unsupported_abi
                    .map(|abi| {
                        view! {
                            <p class="mt-2 flex items-center gap-1.5 text-destructive text-xs">
                                <Icon icon=WARNING size="14px" />
                                {format!(
                                    "Built for extension ABI {abi}, which this version of nomanga cannot load.",
                                )}
                            </p>
                        }
                    })}
            </div>

            <div class="flex shrink-0 items-center gap-2">{children()}</div>
        </Card>
    }
}

#[component]
fn InstallDialog(
    confirming: RwSignal<Option<RepositoryOffer>>,
    extensions: Extensions,
) -> impl IntoView {
    let open = RwSignal::new(false);

    Effect::new(move |_| {
        let wanted = confirming.get().is_some();
        if open.get_untracked() != wanted {
            open.set(wanted);
        }
    });

    Effect::new(move |_| {
        if !open.get() && confirming.get_untracked().is_some() {
            confirming.set(None);
        }
    });

    let hosts = Signal::derive(move || {
        let Some(offer) = confirming.get() else {
            return Vec::new();
        };

        let mut hosts = offer
            .extension
            .sources
            .iter()
            .flat_map(|s| s.hosts.clone())
            .collect::<Vec<_>>();
        hosts.sort();
        hosts.dedup();
        hosts
    });

    view! {
        <Dialog open=open>
            <DialogPortal>
                <DialogHeader>
                    <DialogTitle>
                        {move || {
                            confirming
                                .get()
                                .map(|o| format!("Install {}?", o.extension.info.name))
                                .unwrap_or_default()
                        }}
                    </DialogTitle>
                    <DialogDescription>
                        "It runs in a sandbox and may only reach these domains:"
                    </DialogDescription>
                </DialogHeader>

                <ul class="max-h-52 overflow-y-auto rounded-md border p-3 font-mono text-xs">
                    {move || {
                        hosts
                            .get()
                            .into_iter()
                            .map(|host| view! { <li class="py-0.5">{host}</li> })
                            .collect_view()
                    }}
                </ul>

                <DialogFooter>
                    <Button
                        variant=ButtonVariant::Outline
                        on_click=Callback::new(move |_| confirming.set(None))
                    >
                        "Cancel"
                    </Button>
                    <Button on_click=Callback::new(move |_| {
                        if let Some(offer) = confirming.get_untracked() {
                            extensions
                                .install_from_repository(
                                    offer.repository_url.clone(),
                                    offer.extension.info.id.clone(),
                                );
                        }
                        confirming.set(None);
                    })>"Install"</Button>
                </DialogFooter>
            </DialogPortal>
        </Dialog>
    }
}

#[component]
fn RepositoryGroup(extensions: Extensions) -> impl IntoView {
    let url = RwSignal::new(String::new());
    let open = RwSignal::new(false);

    let count = Signal::derive(move || extensions.catalogs.get().unwrap_or_default().len());
    let failing = Signal::derive(move || {
        extensions
            .catalogs
            .get()
            .unwrap_or_default()
            .iter()
            .filter(|c| c.error.is_some())
            .count()
    });

    let submit = move || {
        let value = url.get_untracked().trim().to_owned();
        if value.is_empty() {
            return;
        }
        extensions.add_repository(value);
        url.set(String::new());
    };

    view! {
        <Collapsible open=open>
            <div class="flex items-center gap-2">
                <CollapsibleTrigger class="flex flex-1 items-center gap-2 py-3 text-left">
                    <span class=move || {
                        if open.get() {
                            "shrink-0 text-muted-foreground transition-transform rotate-90"
                        } else {
                            "shrink-0 text-muted-foreground transition-transform"
                        }
                    }>
                        <Icon icon=phosphor_leptos::CARET_RIGHT size="16px" />
                    </span>
                    <span class="font-medium text-sm">"Repositories"</span>
                    <span class="text-muted-foreground text-xs">
                        {move || match (count.get(), failing.get()) {
                            (0, _) => "none added".to_owned(),
                            (n, 0) => format!("{n} added"),
                            (n, f) => format!("{n} added · {f} unreachable"),
                        }}
                    </span>
                </CollapsibleTrigger>

                <Show when=move || { count.get() > 0 }>
                    <Button
                        size=ButtonSize::Sm
                        variant=ButtonVariant::Ghost
                        disabled=Signal::derive(move || extensions.fetching.get())
                        on_click=Callback::new(move |_| extensions.refresh_catalogs())
                    >
                        <Icon icon=ARROW_CLOCKWISE />
                        {move || {
                            if extensions.fetching.get() {
                                "Checking…"
                            } else {
                                "Check for updates"
                            }
                        }}
                    </Button>
                </Show>
            </div>

            <CollapsibleContent>
                <div class="pb-4 pl-6">
                    <div class="flex gap-2">
                        <Input
                            model=url
                            attr:placeholder="https://example.github.io/pack/index.min.json"
                            on:keydown=move |ev| {
                                if ev.key() == "Enter" {
                                    submit();
                                }
                            }
                        />
                        <Button
                            disabled=Signal::derive(move || {
                                extensions.busy.get() || url.get().trim().is_empty()
                            })
                            on_click=Callback::new(move |_| submit())
                        >
                            "Add"
                        </Button>
                    </div>

                    {move || {
                        extensions
                            .catalogs
                            .get()
                            .unwrap_or_default()
                            .into_iter()
                            .map(|catalog| {
                                let repo_url = catalog.repository.url.clone();
                                let name = catalog
                                    .index
                                    .as_ref()
                                    .map(|i| i.name.clone())
                                    .unwrap_or_else(|| catalog.repository.name.clone());
                                view! {
                                    <div class="flex items-center gap-3 pt-3">
                                        <span class="shrink-0 text-muted-foreground">
                                            <Icon icon=GLOBE size="18px" />
                                        </span>
                                        <div class="min-w-0 flex-1">
                                            <p class="truncate text-sm">{name}</p>
                                            <p class="truncate text-muted-foreground text-xs">
                                                {catalog.repository.url.clone()}
                                            </p>
                                            {catalog
                                                .error
                                                .map(|err| {
                                                    view! { <p class="text-destructive text-xs">{err}</p> }
                                                })}
                                        </div>
                                        <Button
                                            size=ButtonSize::Icon
                                            variant=ButtonVariant::Ghost
                                            on_click=Callback::new(move |_| {
                                                extensions.remove_repository(repo_url.clone())
                                            })
                                        >
                                            <Icon icon=TRASH />
                                        </Button>
                                    </div>
                                }
                            })
                            .collect_view()
                    }}
                </div>
            </CollapsibleContent>
        </Collapsible>

        <AddFromLinkDialog extensions=extensions />
    }
}

#[component]
fn AddFromLinkDialog(extensions: Extensions) -> impl IntoView {
    let pending = DeepLink::expect().pending_repository;
    let open = RwSignal::new(false);

    Effect::new(move |_| {
        let wanted = pending.get().is_some();
        if open.get_untracked() != wanted {
            open.set(wanted);
        }
    });

    Effect::new(move |_| {
        if !open.get() && pending.get_untracked().is_some() {
            pending.set(None);
        }
    });

    view! {
        <Dialog open=open>
            <DialogPortal>
                <DialogHeader>
                    <DialogTitle>"Add this repository?"</DialogTitle>
                    <DialogDescription>
                        "A link asked nomanga to add the repository below. Nothing is installed — you pick what to install afterwards."
                    </DialogDescription>
                </DialogHeader>

                <p class="break-all rounded-md border bg-muted/40 p-3 font-mono text-xs">
                    {move || pending.get().unwrap_or_default()}
                </p>

                <DialogFooter>
                    <Button
                        variant=ButtonVariant::Outline
                        on_click=Callback::new(move |_| pending.set(None))
                    >
                        "Cancel"
                    </Button>
                    <Button
                        disabled=Signal::derive(move || extensions.busy.get())
                        on_click=Callback::new(move |_| {
                            if let Some(url) = pending.get_untracked() {
                                extensions.add_repository(url);
                            }
                            pending.set(None);
                        })
                    >
                        "Add repository"
                    </Button>
                </DialogFooter>
            </DialogPortal>
        </Dialog>
    }
}
