use leptos::prelude::*;
use leptos_router::components::{Outlet, ParentRoute, Route, Router, Routes};
use leptos_router::path;
use nocomponents::primitives::sidebar::SidebarCollapsible;

use crate::components::nav::AppSidebar;
use crate::components::nc::sidebar::{SidebarInset, SidebarProvider};
use crate::components::settings::SettingsDialog;
use crate::components::titlebar::Titlebar;
use crate::providers::Providers;
use crate::routes::browse::BrowseIndex;
use crate::routes::browse::by_source::BrowseSourcePage;
use crate::routes::history::HistoryPage;
use crate::routes::home::HomePage;
use crate::routes::library::LibraryPage;
use crate::routes::manga::MangaPage;
use crate::routes::reader::ReaderPage;

#[component]
pub fn App() -> impl IntoView {
    view! {
        <Providers>
            <Router>
                <div class="h-svh overflow-hidden bg-sidebar">
                    <Routes fallback=|| view! { <p class="p-8">"Not found"</p> }>
                        <Route
                            path=path!("/read/:source_id/:manga_id/:chapter_id")
                            view=ReaderShell
                        />
                        <ParentRoute path=path!("") view=AppShell>
                            <Route path=path!("/") view=HomePage />
                            <Route path=path!("/library") view=LibraryPage />
                            <Route path=path!("/manga/:source_id/:manga_id") view=MangaPage />
                            <Route path=path!("/history") view=HistoryPage />
                            <Route path=path!("/browse") view=BrowseIndex />
                            <Route
                                path=path!("/browse/:source_id")
                                view=BrowseSourcePage
                            />
                        </ParentRoute>
                    </Routes>
                </div>
                <SettingsDialog />
            </Router>
        </Providers>
    }
}

#[component]
fn ReaderShell() -> impl IntoView {
    view! {
        <div class="flex h-svh flex-col overflow-hidden bg-background">
            <Titlebar />
            <div class="min-h-0 flex-1 overflow-hidden">
                <ReaderPage />
            </div>
        </div>
    }
}

#[component]
fn AppShell() -> impl IntoView {
    view! {
        <SidebarProvider
            collapsible=SidebarCollapsible::Icon
            class="h-svh flex-col overflow-hidden bg-sidebar"
        >
            <Titlebar with_sidebar_toggle=true auto_hide=true />
            <div data-shell-body="" class="flex min-h-0 flex-1 overflow-hidden">
                <AppSidebar />
                <SidebarInset class="manga-inset-frame min-w-0 overflow-hidden">
                    <div class="min-h-0 min-w-0 flex-1 overflow-hidden">
                        <Outlet />
                    </div>
                </SidebarInset>
            </div>
        </SidebarProvider>
    }
}
