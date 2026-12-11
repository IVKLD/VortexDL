pub mod background;
pub mod bootstrap;
pub mod error;
pub mod state;

pub use background::start_library_watcher;
pub use bootstrap::{init_app, run};
pub use error::AppError;
pub use state::AppState;
