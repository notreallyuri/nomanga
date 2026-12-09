use js_sys::{Date, Object, Reflect};
use leptos::wasm_bindgen::JsCast;
use leptos::wasm_bindgen::JsValue;

const MS_DAY: f64 = 24.0 * 60.0 * 60.0 * 1000.0;

/// A date's place in a "Today / Yesterday / Week of / Month" list. The key is
/// what groups rows together; the heading is what is drawn above them.
pub struct Bucket {
    pub key: String,
    pub heading: String,
}

fn start_of_day(date: &Date) -> Date {
    let start = Date::new(&JsValue::from_f64(date.get_time()));
    start.set_hours(0);
    start.set_minutes(0);
    start.set_seconds(0);
    start.set_milliseconds(0);
    start
}

/// Monday, whichever day the locale considers first: the groupings are read
/// against the working week, not the calendar's start.
fn start_of_week(date: &Date) -> Date {
    let start = start_of_day(date);
    let back = (start.get_day() + 6) % 7;
    start.set_date(start.get_date() - back);
    start
}

fn day_key(date: &Date) -> String {
    format!(
        "{:04}-{:02}-{:02}",
        date.get_full_year(),
        date.get_month() + 1,
        date.get_date()
    )
}

/// The locale's own rendering rather than a hand-rolled one -- the app has no
/// business deciding whether a reader writes "5 Jan" or "Jan 5".
fn format(date: &Date, parts: &[(&str, &str)]) -> String {
    let options = Object::new();

    for (key, value) in parts {
        let _ = Reflect::set(&options, &JsValue::from_str(key), &JsValue::from_str(value));
    }

    date.to_locale_date_string("default", &options)
        .as_string()
        .unwrap_or_default()
}

pub fn bucket(iso: &str) -> Bucket {
    bucket_at(Date::new(&JsValue::from_str(iso)).get_time())
}

/// Milliseconds since the epoch. The chrono types the commands return format
/// only with a feature this build does not carry, so they hand over a timestamp
/// instead of a string that would have to be reparsed.
pub fn bucket_at(millis: f64) -> Bucket {
    let date = Date::new(&JsValue::from_f64(millis));
    let now = Date::new_0();

    let days_ago =
        ((start_of_day(&now).get_time() - start_of_day(&date).get_time()) / MS_DAY).round();

    if days_ago < 7.0 {
        let key = format!("d:{}", day_key(&date));

        let heading = if days_ago <= 0.0 {
            "Today".to_owned()
        } else if days_ago == 1.0 {
            "Yesterday".to_owned()
        } else {
            format(
                &date,
                &[("weekday", "long"), ("month", "short"), ("day", "numeric")],
            )
        };

        return Bucket { key, heading };
    }

    if days_ago < 28.0 {
        let start = start_of_week(&date);

        return Bucket {
            key: format!("w:{}", day_key(&start)),
            heading: format!(
                "Week of {}",
                format(&start, &[("month", "short"), ("day", "numeric")])
            ),
        };
    }

    Bucket {
        key: format!("m:{}-{}", date.get_full_year(), date.get_month()),
        heading: format(&date, &[("month", "long"), ("year", "numeric")]),
    }
}

const RELATIVE_STEPS: [(&str, f64); 6] = [
    ("year", 365.0 * 24.0 * 60.0 * 60.0),
    ("month", 30.0 * 24.0 * 60.0 * 60.0),
    ("week", 7.0 * 24.0 * 60.0 * 60.0),
    ("day", 24.0 * 60.0 * 60.0),
    ("hour", 60.0 * 60.0),
    ("minute", 60.0),
];

/// "3 days ago", in the viewer's language. `Intl` does the wording, including
/// the "yesterday" it prefers over "1 day ago".
pub fn relative(iso: &str) -> String {
    relative_at(Date::new(&JsValue::from_str(iso)).get_time())
}

/// `relative` for a timestamp in milliseconds since the epoch, for the same
/// reason `bucket_at` takes one.
pub fn relative_at(millis: f64) -> String {
    let seconds = (millis - Date::now()) / 1000.0;
    let magnitude = seconds.abs();

    if magnitude < 60.0 {
        return "just now".to_owned();
    }

    for (unit, span) in RELATIVE_STEPS {
        if magnitude >= span {
            return format_relative((seconds / span).round(), unit);
        }
    }

    "just now".to_owned()
}

fn format_relative(value: f64, unit: &str) -> String {
    let options = Object::new();
    let _ = Reflect::set(
        &options,
        &JsValue::from_str("numeric"),
        &JsValue::from_str("auto"),
    );

    let Ok(formatter) = js_sys::Reflect::get(&js_sys::global(), &JsValue::from_str("Intl"))
        .and_then(|intl| Reflect::get(&intl, &JsValue::from_str("RelativeTimeFormat")))
    else {
        return format!("{value} {unit}");
    };

    let Ok(formatter) = js_sys::Reflect::construct(
        &formatter.unchecked_into::<js_sys::Function>(),
        &js_sys::Array::of2(&JsValue::UNDEFINED, &options),
    ) else {
        return format!("{value} {unit}");
    };

    let formatted = Reflect::get(&formatter, &JsValue::from_str("format"))
        .ok()
        .and_then(|f| f.dyn_into::<js_sys::Function>().ok())
        .and_then(|f| {
            f.call2(
                &formatter,
                &JsValue::from_f64(value),
                &JsValue::from_str(unit),
            )
            .ok()
        })
        .and_then(|s| s.as_string());

    formatted.unwrap_or_else(|| format!("{value} {unit}"))
}
