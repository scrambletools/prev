use scramble_ui::mobile;

/// Android's log gets what a program prints.
struct Printed;

impl log::Log for Printed {
    fn enabled(&self, about: &log::Metadata<'_>) -> bool {
        about.level() <= log::Level::Warn || about.target().starts_with("iced_wgpu")
    }

    fn log(&self, record: &log::Record<'_>) {
        if self.enabled(record.metadata()) {
            println!("{}: {}", record.target(), record.args());
        }
    }

    fn flush(&self) {}
}

#[unsafe(no_mangle)]
fn android_main(app: mobile::AndroidApp) {
    mobile::start(app);
    if log::set_logger(&Printed).is_ok() {
        log::set_max_level(log::LevelFilter::Info);
    }
    if let Err(error) = crate::run() {
        eprintln!("prev: {error}");
    }
}
