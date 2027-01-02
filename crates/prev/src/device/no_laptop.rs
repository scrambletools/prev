use scramble_system::files::File;

pub fn is_one() -> bool {
    false
}

pub fn number() -> u32 {
    0
}

pub fn claim() {}

pub fn open_window(_: &[File]) -> bool {
    false
}

pub fn open_again() {}

pub fn name(_: &str) {}

pub fn fill_screen(_: bool) {}

pub fn end() {}

pub fn on_closed(_: fn() -> bool) {}
