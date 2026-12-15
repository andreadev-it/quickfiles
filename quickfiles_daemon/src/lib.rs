// quickfiles_daemon: the background process answering the UI's requests
pub mod handlers;
mod jobs;
mod server;
mod visits;

pub use server::run;
