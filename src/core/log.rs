use std::sync::Mutex;

pub static LOG_LOCK: Mutex<()> = Mutex::new(());

#[macro_export]
macro_rules! logln {
    ($($arg:tt)*) => {{
        let _g = $crate::core::log::LOG_LOCK.lock();
        let mut err = std::io::stderr();
        let _ = {
            use std::io::Write;
            writeln!(err, $($arg)*)
        };
    }};
}
