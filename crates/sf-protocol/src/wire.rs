use std::borrow::Cow;
use std::fmt::{Display, Write as _};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WireError {
    pub path: String,
    pub message: String,
}

impl WireError {
    pub fn new(message: impl Into<String>) -> Self {
        Self {
            path: String::new(),
            message: message.into(),
        }
    }

    pub fn with_field(mut self, field: &str) -> Self {
        if self.path.is_empty() {
            self.path = field.to_string();
        } else {
            self.path = format!("{field}.{}", self.path);
        }
        self
    }
}

impl Display for WireError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if self.path.is_empty() {
            write!(f, "{}", self.message)
        } else {
            write!(f, "{}: {}", self.path, self.message)
        }
    }
}

impl std::error::Error for WireError {}

#[derive(Debug, Default)]
pub struct ValueWriter {
    buf: String,
}

impl ValueWriter {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn push<T: Display>(&mut self, value: T) {
        if !self.buf.is_empty() {
            self.buf.push('/');
        }
        let _ = write!(self.buf, "{value}");
    }

    pub fn push_raw(&mut self, value: &str) {
        if !self.buf.is_empty() {
            self.buf.push('/');
        }
        self.buf.push_str(value);
    }

    pub fn finish(self) -> String {
        self.buf
    }
}

#[derive(Debug)]
pub struct WireCursor<'a> {
    fields: &'a [&'a str],
    pos: usize,
}

impl<'a> WireCursor<'a> {
    pub fn new(fields: &'a [&'a str]) -> Self {
        Self { fields, pos: 0 }
    }

    pub fn next_field(&mut self) -> Result<&'a str, WireError> {
        let value = self
            .fields
            .get(self.pos)
            .copied()
            .ok_or_else(|| WireError::new("not enough wire values"))?;
        self.pos += 1;
        Ok(value)
    }

    pub fn remaining(&self) -> usize {
        self.fields.len().saturating_sub(self.pos)
    }

    pub fn is_empty(&self) -> bool {
        self.remaining() == 0
    }
}

pub trait WireValue: Sized {
    fn write(&self, out: &mut ValueWriter);
    fn wire_len(&self) -> usize;
    fn decode(cursor: &mut WireCursor<'_>) -> Result<Self, WireError>;
}

macro_rules! impl_int_wire {
    ($($ty:ty),* $(,)?) => {
        $(
            impl WireValue for $ty {
                fn write(&self, out: &mut ValueWriter) {
                    out.push(self);
                }
                fn wire_len(&self) -> usize { 1 }
                fn decode(cursor: &mut WireCursor<'_>) -> Result<Self, WireError> {
                    let raw = cursor.next_field()?;
                    raw.parse().map_err(|_| WireError::new(format!("invalid {}: {raw}", stringify!($ty))))
                }
            }
        )*
    };
}

impl_int_wire!(i64, i32, i16, i8, u64, u32, u16, u8, usize);

impl WireValue for bool {
    fn write(&self, out: &mut ValueWriter) {
        out.push(if *self { 1 } else { 0 });
    }
    fn wire_len(&self) -> usize {
        1
    }
    fn decode(cursor: &mut WireCursor<'_>) -> Result<Self, WireError> {
        let raw = cursor.next_field()?;
        match raw {
            "0" | "false" => Ok(false),
            "1" | "true" => Ok(true),
            _ => Err(WireError::new(format!("invalid bool: {raw}"))),
        }
    }
}

impl WireValue for String {
    fn write(&self, out: &mut ValueWriter) {
        out.push_raw(self);
    }
    fn wire_len(&self) -> usize {
        1
    }
    fn decode(cursor: &mut WireCursor<'_>) -> Result<Self, WireError> {
        Ok(cursor.next_field()?.to_string())
    }
}

impl<T: WireValue, const N: usize> WireValue for [T; N] {
    fn write(&self, out: &mut ValueWriter) {
        for value in self {
            value.write(out);
        }
    }
    fn wire_len(&self) -> usize {
        self.iter().map(WireValue::wire_len).sum()
    }
    fn decode(cursor: &mut WireCursor<'_>) -> Result<Self, WireError> {
        let mut values = Vec::with_capacity(N);
        for _ in 0..N {
            values.push(T::decode(cursor)?);
        }
        values
            .try_into()
            .map_err(|_| WireError::new("array length mismatch"))
    }
}

impl<T: WireValue> WireValue for Vec<T> {
    fn write(&self, out: &mut ValueWriter) {
        for value in self {
            value.write(out);
        }
    }
    fn wire_len(&self) -> usize {
        self.iter().map(WireValue::wire_len).sum()
    }
    fn decode(cursor: &mut WireCursor<'_>) -> Result<Self, WireError> {
        let mut values = Vec::new();
        while !cursor.is_empty() {
            values.push(T::decode(cursor)?);
        }
        Ok(values)
    }
}

pub trait ResponseSection {
    fn key(&self) -> Cow<'static, str>;
    fn write_value(&self, out: &mut ValueWriter);

    fn value(&self) -> String {
        let mut out = ValueWriter::new();
        self.write_value(&mut out);
        out.finish()
    }
}

#[derive(Debug, Clone)]
pub struct RawSection {
    pub key: Cow<'static, str>,
    pub value: String,
}

impl RawSection {
    pub fn new(
        key: impl Into<Cow<'static, str>>,
        value: impl Into<String>,
    ) -> Self {
        Self {
            key: key.into(),
            value: value.into(),
        }
    }
}

impl ResponseSection for RawSection {
    fn key(&self) -> Cow<'static, str> {
        self.key.clone()
    }
    fn write_value(&self, out: &mut ValueWriter) {
        out.push_raw(&self.value);
    }
}

#[derive(Debug, Default, Clone)]
pub struct Response {
    sections: Vec<(Cow<'static, str>, String)>,
}

impl Response {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn push<S: ResponseSection>(&mut self, section: &S) {
        self.sections.push((section.key(), section.value()));
    }

    pub fn push_raw(
        &mut self,
        key: impl Into<Cow<'static, str>>,
        value: impl Into<String>,
    ) {
        self.sections.push((key.into(), value.into()));
    }

    pub fn sections(&self) -> &[(Cow<'static, str>, String)] {
        &self.sections
    }

    pub fn into_sections(self) -> Vec<(Cow<'static, str>, String)> {
        self.sections
    }

    pub fn append(&mut self, other: Response) {
        self.sections.extend(other.sections);
    }

    pub fn is_empty(&self) -> bool {
        self.sections.is_empty()
    }

    pub fn finish(self) -> String {
        let mut out = String::new();
        for (idx, (key, value)) in self.sections.into_iter().enumerate() {
            if idx > 0 {
                out.push('&');
            }
            out.push_str(&key);
            out.push(':');
            out.push_str(&value);
        }
        out
    }
}

pub fn success() -> String {
    "Success:".to_string()
}

pub fn error_response(message: &str) -> String {
    format!("error:{message}")
}

pub fn split_sections(body: &str) -> Vec<(&str, &str)> {
    body.split('&')
        .filter(|p| !p.is_empty())
        .map(|part| part.split_once(':').map_or((part, ""), |(k, v)| (k, v)))
        .collect()
}
