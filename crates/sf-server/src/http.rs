use std::collections::HashMap;

use bytes::Bytes;
use http_body_util::Full;
use hyper::header;
use hyper::{Response, StatusCode};

pub struct HttpResponse {
    pub status: StatusCode,
    pub content_type: Option<&'static str>,
    pub location: Option<String>,
    pub body: Vec<u8>,
}

impl HttpResponse {
    pub fn new(
        status: StatusCode,
        content_type: &'static str,
        body: impl Into<Vec<u8>>,
    ) -> Self {
        Self {
            status,
            content_type: Some(content_type),
            location: None,
            body: body.into(),
        }
    }

    pub fn text(body: String) -> Self {
        Self::new(
            StatusCode::OK,
            "text/plain; charset=UTF-8",
            body.into_bytes(),
        )
    }

    pub fn plain(status: StatusCode, body: &'static str) -> Self {
        Self::new(status, "text/plain; charset=UTF-8", body.as_bytes())
    }

    pub fn html(body: &'static str) -> Self {
        Self::new(StatusCode::OK, "text/html; charset=utf-8", body.as_bytes())
    }

    pub fn javascript(body: &'static str) -> Self {
        Self::new(
            StatusCode::OK,
            "application/javascript; charset=utf-8",
            body.as_bytes(),
        )
    }

    pub fn json(body: String) -> Self {
        Self::new(StatusCode::OK, "application/json", body.into_bytes())
    }

    pub fn redirect(location: String) -> Self {
        Self {
            status: StatusCode::PERMANENT_REDIRECT,
            content_type: None,
            location: Some(location),
            body: Vec::new(),
        }
    }

    pub fn into_hyper(self) -> Response<Full<Bytes>> {
        let mut builder = Response::builder().status(self.status);
        if let Some(content_type) = self.content_type {
            builder = builder.header(header::CONTENT_TYPE, content_type);
        }
        if let Some(location) = self.location {
            builder = builder.header(header::LOCATION, location);
        }
        builder
            .body(Full::new(Bytes::from(self.body)))
            .expect("valid response")
    }
}

pub fn parse_query(query: Option<&str>) -> HashMap<String, String> {
    query
        .map(|query| {
            form_urlencoded::parse(query.as_bytes())
                .into_owned()
                .collect()
        })
        .unwrap_or_default()
}
