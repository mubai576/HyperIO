use std::sync::Mutex;

pub static LOG_LOCK: Mutex<()> = Mutex::new(());

#[macro_export]
macro_rules! logln {
    ($($arg:tt)*) => {{
        let _g = $crate::core::log::LOG_LOCK.lock();
        let mut err = std::io::stderr();
        let _ = {
            use std::io::Write;
            let ts = chrono::Local::now().format("%Y-%H-%d %H:%M:%S%.3f");
            write!(err, "{} ", ts).ok();
            writeln!(err, $($arg)*)
        };
    }};
}
