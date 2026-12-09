use leptos::prelude::*;
use leptos::task::spawn_local;
use nomanga_dto::library::Category;
use phosphor_leptos::{Icon, LOCK_KEY};

use crate::components::nc::button::{Button, ButtonType};
use crate::components::nc::input::{Input, InputType};
use crate::services::category_lock::CategoryLock;
use crate::services::library::verify_library_password;

#[component]
pub fn CategoryLockGate(category: Category) -> impl IntoView {
    let lock = CategoryLock::expect();
    let category = StoredValue::new(category);

    let password = RwSignal::new(String::new());
    let wrong = RwSignal::new(false);
    let checking = RwSignal::new(false);

    // Typing is the retry, so the failure clears itself rather than needing a
    // dismiss.
    Effect::new(move |_| {
        password.track();
        if wrong.get_untracked() {
            wrong.set(false);
        }
    });

    let submit = move || {
        let entered = password.get_untracked();
        if entered.is_empty() || checking.get_untracked() {
            return;
        }

        // Read before the await: unlocking from elsewhere unmounts this gate,
        // and its stored category with it.
        let category_id = category.with_value(|c| c.id.clone());

        checking.set(true);
        spawn_local(async move {
            match verify_library_password(&entered).await {
                Ok(true) => {
                    lock.unlock(category_id);
                    password.try_set(String::new());
                }
                Ok(false) | Err(_) => {
                    wrong.try_set(true);
                }
            }

            checking.try_set(false);
        });
    };

    view! {
        <div class="flex flex-col items-center gap-3 py-20 text-center">
            <span class="text-muted-foreground">
                <Icon icon=LOCK_KEY size="32px" />
            </span>

            <div>
                <p class="font-medium text-sm">
                    {category.with_value(|c| c.name.clone())} " is locked"
                </p>
                <p class="mt-0.5 text-muted-foreground text-xs">
                    "Enter your library password to open it."
                </p>
            </div>

            <form
                class="flex w-full max-w-64 flex-col gap-2"
                on:submit=move |ev| {
                    ev.prevent_default();
                    submit();
                }
            >
                <Input
                    input_type=InputType::Password
                    model=password
                    attr:aria-label="Library password"
                    attr:aria-invalid=move || wrong.get().to_string()
                    attr:placeholder="Password"
                    attr:autofocus=true
                />
                <Button
                    r#type=ButtonType::Submit
                    disabled=Signal::derive(move || {
                        password.with(String::is_empty) || checking.get()
                    })
                >
                    "Unlock"
                </Button>
            </form>

            <Show when=move || wrong.get()>
                <p class="text-destructive text-xs">"Wrong password."</p>
            </Show>
        </div>
    }
}
