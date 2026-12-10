//! What the tests share: a test window opened and waited for.

use gpui_kit::{Result, Task, TestAppContext};

/// A window waited for in a test: since gpui 0.3.16 every window opens on the app's next turn.
pub(crate) trait Opened<T> {
    /// Runs the app until the window stands, and gives it back.
    ///
    /// # Panics
    /// When the test window does not open.
    fn opened(self, cx: &TestAppContext) -> T;
}

impl<T: 'static> Opened<T> for Task<Result<T>> {
    fn opened(self, cx: &TestAppContext) -> T {
        cx.foreground_executor()
            .block_test(self)
            .expect("a test window opens")
    }
}
