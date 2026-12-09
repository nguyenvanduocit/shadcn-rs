//! Gallery for pendulum bell.
use crate::gallery::{example, page_frame};
use crate::microinteractions::{PendulumBellProps, pendulum_bell};

use gui::component::{once, show};
use gui::{Element, IntoElement, Scenario, ScenarioError};
use std::time::Duration;

/// Show the interaction in a scripted response.
pub fn render() -> Element {
    once::component(|| {
        let stream = crate::ChatcnStream::play(
            crate::script()
                .assistant()
                .tool_call("pendulum-bell")
                .output(crate::Json::Null)
                .build(),
        );
        page_frame(
            "Pendulum bell",
            "",
            [example(
                "Pendulum bell",
                show(
                    move || !stream.parts().is_empty(),
                    || {
                        let unread = gui::Signal::new(1_u32);
                        let open = gui::Signal::new(false);
                        let timer = crate::generative_ui::parts::Timer::scoped();
                        timer.start(Duration::from_millis(100), move || unread.set(2));
                        pendulum_bell(move || {
                            PendulumBellProps::default()
                                .count(unread.get())
                                .open(open.get())
                                .on_click(move || {
                                    open.update(|v| *v = !*v);
                                    unread.set(0);
                                })
                        })
                    },
                ),
            )],
        )
    })
    .into_element()
}
/// Capture the initial, active and settled states.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.play_motion();
    s.frame("initial")?;
    crate::gallery::click_named(s, "pendulum-bell")?;
    s.wait(Duration::from_millis(180));
    s.frame("active")?;
    s.wait(Duration::from_millis(1460));
    s.frame("settled")?;
    Ok(())
}
