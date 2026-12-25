use std::io;

pub fn get_user_id() -> io::Result<String> {
    Ok(uzers::get_effective_uid().to_string())
}
