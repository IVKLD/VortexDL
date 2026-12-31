use clap::Parser;
use mimalloc::MiMalloc;

use crate::{app::AppError, cli::Args};

pub mod api;
pub mod app;
pub mod backup;
pub mod cli;
pub mod devices;
pub mod domain;
pub mod downloader;
pub mod events;
pub mod infra;
pub mod library;
pub mod providers;
pub mod search;
pub mod settings;
pub mod stream;
pub mod terminal;

#[global_allocator]
static ALLOC: MiMalloc = MiMalloc;

const MIN_WORKER_THREADS: usize = 2;
const MAX_WORKER_THREADS: usize = 8;
const DEFAULT_WORKER_THREADS: usize = 4;

fn worker_threads() -> usize {
    std::thread::available_parallelism()
        .map(|parallelism| {
            parallelism
                .get()
                .clamp(MIN_WORKER_THREADS, MAX_WORKER_THREADS)
        })
        .unwrap_or(DEFAULT_WORKER_THREADS)
}

fn main() -> Result<(), AppError> {
    infra::init_logging();
    let args = Args::parse();

    let runtime = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(worker_threads())
        .enable_all()
        .build()?;

    runtime.block_on(app::run(args))
}
