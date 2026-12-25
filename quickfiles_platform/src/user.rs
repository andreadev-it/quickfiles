use std::io;
use crate::system::user as system;

pub fn get_user_id() -> io::Result<String> {
    system::get_user_id()
}
