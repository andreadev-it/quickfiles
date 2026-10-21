// quickfiles_daemon: the background process answering the UI's requests
pub mod handlers;
mod server;

pub use server::run;
