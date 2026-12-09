use leptos::wasm_bindgen::JsCast;
use leptos::wasm_bindgen::prelude::Closure;
use leptos::web_sys::HtmlImageElement;
use nomanga_core::data::chapter::Page;
use nomanga_dto::settings::reader::{ReaderOverride, ReaderSettings};
use serde_json::json;

use std::cell::Cell;
use std::rc::Rc;

use crate::services::image::source_image_url;
use crate::services::ipc;

pub async fn effective_settings(source_id: &str, manga_id: &str) -> Result<ReaderSettings, String> {
    let args = json!({ "sourceId": source_id, "mangaId": manga_id });
    ipc::call("effective_reader_settings", args).await
}

pub async fn manga_override(source_id: &str, manga_id: &str) -> Result<ReaderOverride, String> {
    let args = json!({ "sourceId": source_id, "mangaId": manga_id });
    ipc::call("get_manga_reader_override", args).await
}

pub async fn set_manga_override(
    source_id: &str,
    manga_id: &str,
    over: &ReaderOverride,
) -> Result<(), String> {
    let args = json!({ "sourceId": source_id, "mangaId": manga_id, "over": over });
    ipc::call_unit("set_manga_reader_override", args).await
}

pub async fn source_override(source_id: &str) -> Result<ReaderOverride, String> {
    let args = json!({ "sourceId": source_id });
    ipc::call("get_source_reader_override", args).await
}

pub async fn set_source_override(source_id: &str, over: &ReaderOverride) -> Result<(), String> {
    let args = json!({ "sourceId": source_id, "over": over });
    ipc::call_unit("set_source_reader_override", args).await
}

/// A downloaded chapter is read off disk; only a chapter that is not downloaded
/// goes back to the source. Local pages come back as filesystem paths, which
/// have to be handed through the asset protocol before an `<img>` will take
/// them.
pub async fn chapter_pages(
    source_id: &str,
    manga_id: &str,
    chapter_id: &str,
) -> Result<Vec<Page>, String> {
    let args = json!({
        "sourceId": source_id,
        "mangaId": manga_id,
        "chapterId": chapter_id,
    });

    let local = ipc::call::<Vec<Page>>("local_pages", args.clone()).await?;

    if !local.is_empty() {
        return Ok(local
            .into_iter()
            .map(|page| Page {
                number: page.number,
                image_url: ipc::file_src(&page.image_url, "asset"),
            })
            .collect());
    }

    ipc::call("source_pages", args).await
}

/// The page list with every URL already put through the source image proxy, so
/// callers hand the same strings to an `<img>` and to the cache warm-up.
pub async fn resolved_chapter_pages(
    source_id: &str,
    manga_id: &str,
    chapter_id: &str,
) -> Result<Vec<Page>, String> {
    let pages = chapter_pages(source_id, manga_id, chapter_id).await?;

    Ok(pages
        .into_iter()
        .map(|page| Page {
            number: page.number,
            image_url: source_image_url(source_id, &page.image_url, false),
        })
        .collect())
}

/// Holds a batch of off-screen images alive until every one of them has
/// settled. Nothing is drawn: the elements exist only to make the browser fetch
/// the bytes, so that the reader's own `<img>` for the same URL is then served
/// from cache. Dropping this releases them.
pub struct Warmup {
    images: Vec<HtmlImageElement>,
    _handlers: Vec<Closure<dyn FnMut()>>,
}

/// An image still loading outlives its batch, and would call a handler that has
/// been freed along with it.
impl Drop for Warmup {
    fn drop(&mut self) {
        for image in &self.images {
            image.set_onload(None);
            image.set_onerror(None);
        }
    }
}

/// `on_settled` fires once, after the last image has either loaded or failed --
/// a page that 404s must not hold the batch open forever.
pub fn warm_images(urls: Vec<String>, on_settled: impl Fn() + 'static) -> Warmup {
    let total = urls.len();

    if total == 0 {
        on_settled();
        return Warmup {
            images: Vec::new(),
            _handlers: Vec::new(),
        };
    }

    let remaining = Rc::new(Cell::new(total));
    let on_settled = Rc::new(on_settled);

    let mut images = Vec::with_capacity(total);
    let mut handlers = Vec::with_capacity(total * 2);

    let count_down = {
        let remaining = Rc::clone(&remaining);
        let on_settled = Rc::clone(&on_settled);

        move || {
            let left = remaining.get().saturating_sub(1);
            remaining.set(left);

            if left == 0 {
                on_settled();
            }
        }
    };

    for url in urls {
        let Ok(image) = HtmlImageElement::new() else {
            count_down();
            continue;
        };

        // An image reports one of load or error, but the pair is guarded anyway
        // so a stray second event cannot count the same page twice.
        let settled = Rc::new(Cell::new(false));
        let settle: Rc<dyn Fn()> = {
            let count_down = count_down.clone();
            Rc::new(move || {
                if settled.replace(true) {
                    return;
                }
                count_down();
            })
        };

        let on_load = Closure::<dyn FnMut()>::new({
            let settle = Rc::clone(&settle);
            move || settle()
        });
        let on_error = Closure::<dyn FnMut()>::new({
            let settle = Rc::clone(&settle);
            move || settle()
        });

        // Handlers before the source: a cached image would otherwise settle
        // before anything was listening.
        image.set_onload(Some(on_load.as_ref().unchecked_ref()));
        image.set_onerror(Some(on_error.as_ref().unchecked_ref()));
        image.set_src(&url);

        handlers.push(on_load);
        handlers.push(on_error);
        images.push(image);
    }

    Warmup {
        images,
        _handlers: handlers,
    }
}
