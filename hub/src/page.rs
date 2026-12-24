//! The page the phone opens, built into the binary.

use axum::body::Bytes;
use axum::extract::Path;
use axum::http::{StatusCode, header};
use axum::response::{IntoResponse, Response};

// Framing is refused so another site cannot trick a tap on "Permitir".
pub async fn page_file(Path(file): Path<String>) -> Response {
    if let Some(font) = font(&file) {
        let headers = [(header::CONTENT_TYPE, "font/woff2"), (header::CACHE_CONTROL, "max-age=604800")];
        return (headers, Bytes::from_static(font)).into_response();
    }
    let (kind, content) = match file.as_str() {
        "index.html" => ("text/html", include_str!("../web/index.html")),
        "style.css" => ("text/css", include_str!("../web/style.css")),
        "graticule.css" => ("text/css", include_str!("../web/graticule.css")),
        "back.js" => ("text/javascript", include_str!("../web/back.js")),
        "gallery.js" => ("text/javascript", include_str!("../web/gallery.js")),
        "pictures.js" => ("text/javascript", include_str!("../web/pictures.js")),
        "zoom.js" => ("text/javascript", include_str!("../web/zoom.js")),
        "queue.js" => ("text/javascript", include_str!("../web/queue.js")),
        "doctor.js" => ("text/javascript", include_str!("../web/doctor.js")),
        "file-kind.js" => ("text/javascript", include_str!("../web/file-kind.js")),
        "shown.js" => ("text/javascript", include_str!("../web/shown.js")),
        "slash.js" => ("text/javascript", include_str!("../web/slash.js")),
        "pets.js" => ("text/javascript", include_str!("../web/pets.js")),
        "heads.js" => ("text/javascript", include_str!("../web/heads.js")),
        "graphics.js" => ("text/javascript", include_str!("../web/graphics.js")),
        "pet.js" => ("text/javascript", include_str!("../web/pet.js")),
        "dots.js" => ("text/javascript", include_str!("../web/dots.js")),
        "state-symbol.js" => ("text/javascript", include_str!("../web/state-symbol.js")),
        "divider.js" => ("text/javascript", include_str!("../web/divider.js")),
        "describe.js" => ("text/javascript", include_str!("../web/describe.js")),
        "ansi.js" => ("text/javascript", include_str!("../web/ansi.js")),
        "app.js" => ("text/javascript", include_str!("../web/app.js")),
        "hub.js" => ("text/javascript", include_str!("../web/hub.js")),
        "panes.js" => ("text/javascript", include_str!("../web/panes.js")),
        "requests.js" => ("text/javascript", include_str!("../web/requests.js")),
        "gestures.js" => ("text/javascript", include_str!("../web/gestures.js")),
        "keys.js" => ("text/javascript", include_str!("../web/keys.js")),
        "organize.js" => ("text/javascript", include_str!("../web/organize.js")),
        "paste.js" => ("text/javascript", include_str!("../web/paste.js")),
        "search.js" => ("text/javascript", include_str!("../web/search.js")),
        "shortcut.js" => ("text/javascript", include_str!("../web/shortcut.js")),
        "branches.js" => ("text/javascript", include_str!("../web/branches.js")),
        "folders.js" => ("text/javascript", include_str!("../web/folders.js")),
        "preview.js" => ("text/javascript", include_str!("../web/preview.js")),
        "usage.js" => ("text/javascript", include_str!("../web/usage.js")),
        "usage-numbers.js" => ("text/javascript", include_str!("../web/usage-numbers.js")),
        "annotate.js" => ("text/javascript", include_str!("../web/annotate.js")),
        "attach.js" => ("text/javascript", include_str!("../web/attach.js")),
        "voice.js" => ("text/javascript", include_str!("../web/voice.js")),
        "shells.js" => ("text/javascript", include_str!("../web/shells.js")),
        "shortcuts.js" => ("text/javascript", include_str!("../web/shortcuts.js")),
        "pad.js" => ("text/javascript", include_str!("../web/pad.js")),
        "panel.js" => ("text/javascript", include_str!("../web/panel.js")),
        "places.js" => ("text/javascript", include_str!("../web/places.js")),
        "prefs.js" => ("text/javascript", include_str!("../web/prefs.js")),
        "board.js" => ("text/javascript", include_str!("../web/board.js")),
        "highlight.js" => ("text/javascript", include_str!("../web/highlight.js")),
        "words.js" => ("text/javascript", include_str!("../web/words.js")),
        "visual.html" => ("text/html", include_str!("../web/visual.html")),
        "saved.js" => ("text/javascript", include_str!("../web/saved.js")),
        "options.js" => ("text/javascript", include_str!("../web/options.js")),
        "scripts.js" => ("text/javascript", include_str!("../web/scripts.js")),
        "code.js" => ("text/javascript", include_str!("../web/code.js")),
        "devices.js" => ("text/javascript", include_str!("../web/devices.js")),
        "diff.js" => ("text/javascript", include_str!("../web/diff.js")),
        "chat.js" => ("text/javascript", include_str!("../web/chat.js")),
        "viewer.js" => ("text/javascript", include_str!("../web/viewer.js")),
        "terminal.js" => ("text/javascript", include_str!("../web/terminal.js")),
        "markdown.js" => ("text/javascript", include_str!("../web/markdown.js")),
        _ => return StatusCode::NOT_FOUND.into_response(),
    };
    // What Claude wrote runs there: it reaches neither this page nor the network.
    let visual = "sandbox allow-scripts; default-src 'none'; script-src 'unsafe-inline'; style-src 'unsafe-inline'; img-src data:; font-src data:; base-uri 'none'; form-action 'none'; frame-ancestors 'self'";
    let page = "default-src 'none'; script-src 'self'; style-src 'self'; img-src blob: data:; media-src 'self'; font-src 'self'; connect-src 'self'; frame-src http:; base-uri 'none'; form-action 'none'; frame-ancestors 'none'";
    let policy = if file == "visual.html" { visual } else { page };
    let headers = [
        (header::CONTENT_TYPE, format!("{kind}; charset=utf-8")),
        (header::CONTENT_SECURITY_POLICY, policy.into()),
        (header::CACHE_CONTROL, "no-cache".into()),
    ];
    (headers, content).into_response()
}

/// The fonts of the design system, so that the page asks nothing from the internet.
fn font(file: &str) -> Option<&'static [u8]> {
    Some(match file {
        "hanken-grotesk.woff2" => include_bytes!("../web/fonts/hanken-grotesk.woff2"),
        "jetbrains-mono.woff2" => include_bytes!("../web/fonts/jetbrains-mono.woff2"),
        "newsreader.woff2" => include_bytes!("../web/fonts/newsreader.woff2"),
        "terminal-symbols.woff2" => include_bytes!("../web/fonts/terminal-symbols.woff2"),
        "terminal-icons.woff2" => include_bytes!("../web/fonts/terminal-icons.woff2"),
        "newsreader-italic.woff2" => include_bytes!("../web/fonts/newsreader-italic.woff2"),
        _ => return None,
    })
}
