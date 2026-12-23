//! Faults of the engine itself, where work has to go on after one.

use std::panic::{self, AssertUnwindSafe};

/// Does `work`; a panic in it gives what it said instead. Nothing that `work`
/// was changing may be used after that.
pub fn caught<T>(work: impl FnOnce() -> T) -> Result<T, String> {
    panic::catch_unwind(AssertUnwindSafe(work)).map_err(|panic| {
        let said = panic.downcast_ref::<String>().map(String::as_str);
        let said = said.or_else(|| panic.downcast_ref::<&str>().copied());
        said.unwrap_or("it did not say why").to_owned()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_panic_says_what_happened() {
        assert_eq!(caught(|| 1), Ok(1));
        assert_eq!(caught(|| panic!("no luck")), Err::<(), _>("no luck".into()));
        let number = 2;
        let said = caught(|| panic!("no luck {number} times"));
        assert_eq!(said, Err::<(), _>("no luck 2 times".into()));
    }
}
