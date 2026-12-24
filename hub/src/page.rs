//! The page the phone opens, built into the binary.

use axum::extract::Path;
use axum::http::{StatusCode, header};
use axum::response::{IntoResponse, Response};

// Framing is refused so another site cannot trick a tap on "Permitir".
pub async fn page_file(Path(file): Path<String>) -> Response {
    let (kind, content) = match file.as_str() {
        "index.html" => ("text/html", include_str!("../web/index.html")),
        "style.css" => ("text/css", include_str!("../web/style.css")),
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
    let policy = "default-src 'none'; script-src 'self'; style-src 'self'; img-src blob: data:; connect-src 'self'; frame-src http:; base-uri 'none'; form-action 'none'; frame-ancestors 'none'";
    let headers = [
        (header::CONTENT_TYPE, format!("{kind}; charset=utf-8")),
        (header::CONTENT_SECURITY_POLICY, policy.into()),
        (header::CACHE_CONTROL, "no-cache".into()),
    ];
    (headers, content).into_response()
}
