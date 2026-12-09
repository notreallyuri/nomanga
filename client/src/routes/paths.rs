//! Every in-app link that carries an id is built here. An id is the source's to
//! choose and some hold slashes -- a Webtoons series is `genre/slug/title_no` --
//! so written raw one would spill over into route segments that match nothing.
//! The router decodes each param once, after matching, so encoding once on the
//! way in is all a round trip needs.

pub fn encode_segment(s: &str) -> String {
    use std::fmt::Write;

    let mut out = String::with_capacity(s.len());

    for byte in s.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(byte as char);
            }
            _ => {
                let _ = write!(out, "%{byte:02X}");
            }
        }
    }

    out
}

pub fn manga_path(source_id: &str, manga_id: &str) -> String {
    format!(
        "/manga/{}/{}",
        encode_segment(source_id),
        encode_segment(manga_id)
    )
}

pub fn read_path(source_id: &str, manga_id: &str, chapter_id: &str) -> String {
    format!(
        "/read/{}/{}/{}",
        encode_segment(source_id),
        encode_segment(manga_id),
        encode_segment(chapter_id)
    )
}

pub fn browse_source_path(source_id: &str) -> String {
    format!("/browse/{}", encode_segment(source_id))
}

#[cfg(test)]
mod tests {
    use super::*;
    use leptos_router::{PossibleRouteMatch, path};

    #[test]
    fn slashes_stay_inside_their_segment() {
        assert_eq!(
            manga_path("webtoons", "fantasy/tower-of-god/95"),
            "/manga/webtoons/fantasy%2Ftower-of-god%2F95"
        );
        assert_eq!(
            read_path("webtoons", "fantasy/tower-of-god/95", "ep/1"),
            "/read/webtoons/fantasy%2Ftower-of-god%2F95/ep%2F1"
        );
        assert_eq!(browse_source_path("a/b"), "/browse/a%2Fb");
    }

    #[test]
    fn reserved_and_non_ascii_bytes_are_encoded() {
        assert_eq!(encode_segment("a?b#c%d e"), "a%3Fb%23c%25d%20e");
        assert_eq!(encode_segment("é"), "%C3%A9");
    }

    #[test]
    fn plain_ids_are_left_alone() {
        assert_eq!(encode_segment("one-piece_1.0~x"), "one-piece_1.0~x");
    }

    #[test]
    fn the_router_sees_one_segment_per_id() {
        let target = read_path("webtoons", "fantasy/tower-of-god/95", "12");
        let route = path!("/read/:source_id/:manga_id/:chapter_id");
        let found = route.test(&target).expect("the route matches");

        assert_eq!(found.remaining(), "");
        assert_eq!(
            found
                .params()
                .into_iter()
                .map(|(_, value)| value)
                .collect::<Vec<_>>(),
            ["webtoons", "fantasy%2Ftower-of-god%2F95", "12"]
        );
    }
}
