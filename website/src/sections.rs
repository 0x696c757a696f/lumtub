//! The page's sections, top to bottom.

mod download;
mod hero;
mod highlights;
mod learning;
mod start;
mod support;
mod trust;

pub use download::Download;
pub use hero::Hero;
pub use highlights::Highlights;
pub use learning::Learning;
pub use start::{Features, Steps, Tagline};
pub use support::{Final, Support};
pub use trust::{Faq, Privacy};
