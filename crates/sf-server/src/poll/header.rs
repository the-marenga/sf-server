use sf_domain::Session;
use sf_protocol::constants::*;
use sf_protocol::wire::Response;

pub fn push_header(
    resp: &mut Response,
    session: &Session,
    tracking: Option<&str>,
) {
    resp.push_raw("serverversion", SERVER_VERSION.to_string());
    resp.push_raw(
        "preregister",
        format!("{PREREGISTER_START}/{PREREGISTER_END}/{TIMEZONE}"),
    );
    resp.push_raw("login count", session.login_count.to_string());
    resp.push_raw("sessionid", session.session_id.clone());
    resp.push_raw("cryptoid", session.crypto_id.clone());
    resp.push_raw("cryptokey", session.crypto_key.clone());
    if let Some(tracking) = tracking {
        resp.push_raw("tracking.s", tracking.to_string());
    }
}

pub fn server_version_response() -> Response {
    let mut resp = Response::new();
    resp.push_raw("serverversion", SERVER_VERSION.to_string());
    resp.push_raw(
        "preregister",
        format!("{PREREGISTER_START}/{PREREGISTER_END}/{TIMEZONE}"),
    );
    resp
}
