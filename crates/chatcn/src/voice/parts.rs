//! What the Voice elements share.

use gui::value::Value;

use crate::read;

/// A prop's value as a setter takes it: a closure that reads it where it is called (tracked when it is bound).
pub(crate) fn live<T: Clone + 'static>(v: &Value<T>) -> impl Fn() -> T + Clone + 'static {
    let v = v.clone();
    move || read(&v)
}
