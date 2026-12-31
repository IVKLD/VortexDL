mod auto_git;
mod background;
mod bootstrap;
mod error;
mod library_reindex;
mod state;

pub use bootstrap::run;
pub use error::AppError;
pub use library_reindex::reindex_library_with_events;
pub use state::AppState;
