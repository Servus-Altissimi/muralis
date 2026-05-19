#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Source {
    Chan,
    Reddit,
}

pub struct UrlPair {
    pub full: String,
    pub thumb: String,
    pub source: Source,
}
