#[derive(Debug)]
pub struct CommandArguments<'a>(pub Vec<&'a str>);

impl<'a> CommandArguments<'a> {
    pub fn get_int(
        &self,
        pos: usize,
        name: &'static str,
    ) -> Result<i64, crate::wire::WireError> {
        self.0
            .get(pos)
            .and_then(|a| a.parse().ok())
            .ok_or_else(|| crate::wire::WireError::new(name))
    }

    pub fn get_str(
        &self,
        pos: usize,
        name: &'static str,
    ) -> Result<&str, crate::wire::WireError> {
        self.0
            .get(pos)
            .copied()
            .ok_or_else(|| crate::wire::WireError::new(name))
    }
}
