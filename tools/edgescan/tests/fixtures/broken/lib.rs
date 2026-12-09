//! Deliberately broken variants: each must make the scan fail.

mod engine;

use std::rc::Rc;

pub struct Node {
    handlers: Vec<Rc<dyn Fn(u32)>>,
    log: Vec<String>,
}

impl Node {
    /// Broken: a fat generic handler body. Its whole logic is compiled again for every closure type.
    pub fn on_click(mut self, f: impl Fn(u32) + 'static) -> Self {
        let name = format!("handler {}", self.handlers.len());
        self.log.push(name.clone());
        let role = if self.handlers.is_empty() { "button" } else { "link" };
        self.log.push(role.to_string());
        let f = Rc::new(move |e: u32| {
            if e > 0 {
                f(e);
            }
        });
        self.handlers.push(f);
        self.log.push(format!("{name} as {role}"));
        self.log.sort();
        self.log.dedup();
        self
    }
}

/// Broken: a closure literal built inside a closure-generic fn and handed to another generic fn (batch 1a's
/// largest cost: each one is a new type per caller, and `engine::with` is instantiated again for it).
pub fn read<R, F: FnOnce(&u32) -> R>(f: F) -> R {
    engine::with(|v| f(v))
}

/// Broken: the same, through a `let` and an element parameter.
pub fn child<E: IntoElement>(e: E) -> u32 {
    let build = move || e.into_element();
    engine::with_build(build)
}

pub trait IntoElement {
    fn into_element(self) -> u32;
}
