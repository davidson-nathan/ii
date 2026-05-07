#[derive(Debug, Clone)]
pub enum BackendEvent {
    Progress(String, f32), // message, percent
    Log(String),
    Success(String),
    Error(String),
}

#[cfg(test)]
mod tests {}
