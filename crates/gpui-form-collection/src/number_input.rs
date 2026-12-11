use std::{any::TypeId, str::FromStr};

use component_shape::ValueChange;
use component_shape_gpui::{GpuiComponentValueBinding, component_shape};
use gpui_kit::component::input::{
    InputEvent, InputState, NumberInput as GpuiNumberInput,
    NumberInputEvent as GpuiNumberInputEvent, StepAction,
};
use gpui_kit::{
    App, AppContext as _, Context, Entity, EventEmitter, IntoElement, RenderOnce, Subscription,
    Window,
};

#[derive(Clone, Debug)]
pub enum NumberInputEvent {
    Change(String),
}

fn number_input_value_change<T>(event: &NumberInputEvent) -> ValueChange<T>
where
    T: FromStr,
{
    match event {
        NumberInputEvent::Change(value) if value.is_empty() => ValueChange::Clear,
        NumberInputEvent::Change(value) => value
            .parse()
            .map_or(ValueChange::Unchanged, ValueChange::Set),
    }
}

fn step_u64(text: &str, step: StepAction) -> Option<u64> {
    let current = if text.is_empty() {
        0
    } else {
        text.parse::<u64>().ok()?
    };
    match step {
        StepAction::Increment => current.checked_add(1),
        StepAction::Decrement => current.checked_sub(1),
    }
}

#[derive(Debug)]
pub struct NumberInputState {
    input: Entity<InputState>,
    _subscription: Subscription,
    _integer_step: Option<Subscription>,
}

impl NumberInputState {
    pub fn new<T>(window: &mut Window, cx: &mut Context<Self>) -> Self
    where
        T: FromStr + ToString + 'static,
    {
        // GPUI's default stepper rounds through f64, which can skip integers
        // above 2^53. Opt into caller-controlled stepping only for u64.
        let exact_steps = TypeId::of::<T>() == TypeId::of::<u64>();
        let input = cx.new(|cx| {
            let mut input = InputState::new(window, cx)
                .validate(|value, _| crate::input::accepts_edit::<T>(value));
            if exact_steps {
                input.set_step(None, window, cx);
            }
            input
        });
        let integer_step = exact_steps.then(|| {
            cx.subscribe_in(
                &input,
                window,
                |_, input, GpuiNumberInputEvent::Step(step), window, cx| {
                    if let Some(next) = step_u64(&input.read(cx).value(), *step) {
                        input.update(cx, |state, cx| {
                            state.replace_all(next.to_string(), window, cx);
                        });
                    }
                },
            )
        });

        let subscription = cx.subscribe_in(&input, window, |_, input, event, _, cx| {
            if let InputEvent::Change = event {
                cx.emit(NumberInputEvent::Change(input.read(cx).value().to_string()));
            }
        });

        Self {
            input,
            _subscription: subscription,
            _integer_step: integer_step,
        }
    }
}

impl EventEmitter<NumberInputEvent> for NumberInputState {}

#[derive(IntoElement)]
pub struct NumberInputField {
    state: Entity<NumberInputState>,
}

impl NumberInputField {
    pub fn new(state: &Entity<NumberInputState>) -> Self {
        Self {
            state: state.clone(),
        }
    }
}

impl RenderOnce for NumberInputField {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let input = self.state.read(cx).input.clone();
        GpuiNumberInput::new(&input)
    }
}

component_shape! {
    /// Form component for a `gpui_kit::component::input::NumberInput` backed by `InputState`.
    pub struct NumberInput<T = String>
    where
        T: FromStr + ToString + 'static,
    {
        state = NumberInputState;
        new = |window, cx| NumberInputState::new::<T>(window, cx);
        component = gpui_form_collection::number_input::NumberInputField;
        value = T;
        field_suffix = "number_input";
        value_binding;

        impl<T> GpuiComponentValueBinding<T> for NumberInput<T>
        where
            T: FromStr + ToString + 'static,
        {
            type Event = NumberInputEvent;

            fn seed_value_binding_state(
                state: &mut Self::State,
                value: Option<&T>,
                window: &mut Window,
                cx: &mut Context<'_, Self::State>,
            ) {
                let value = value.map(ToString::to_string).unwrap_or_default();

                state.input.update(cx, |state, cx| {
                    state.set_value(value.as_str(), window, cx);
                });
            }

            fn value_change(_state: &Self::State, event: &Self::Event) -> ValueChange<T> {
                number_input_value_change(event)
            }
        }
    }
}

impl_form_component_shape!(
    impl<T> NumberInput<T>
    where [
        T: FromStr + ToString + 'static
    ];
    gpui_form_runtime::shape::DirectValueStorage
);

#[cfg(test)]
mod tests {
    use super::*;

    #[gpui_kit::test]
    fn signed_inputs_keep_the_minus_while_typing(cx: &mut gpui_kit::TestAppContext) {
        use crate::input::Input;
        use component_shape_gpui::GpuiComponentShape as _;
        use gpui_kit::{ParentElement as _, Render, VisualTestContext, div};

        struct View {
            text: Entity<InputState>,
            number: Entity<NumberInputState>,
        }
        impl Render for View {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                div()
                    .child(gpui_kit::component::input::Input::new(&self.text))
                    .child(NumberInputField::new(&self.number))
            }
        }

        cx.update(gpui_kit::component::init);
        let window = cx.add_window(|window, cx| View {
            text: cx.new(|cx| Input::<i32>::new(window, cx)),
            number: cx.new(|cx| NumberInputState::new::<i32>(window, cx)),
        });
        let inputs = window
            .update(cx, |view, _, cx| {
                [view.text.clone(), view.number.read(cx).input.clone()]
            })
            .unwrap();
        let mut visual = VisualTestContext::from_window(window.into(), cx);
        for input in inputs {
            visual.update(|window, cx| {
                input.update(cx, |state, cx| state.focus(window, cx));
                window.draw(cx).clear(cx);
            });
            visual.simulate_input("-");
            input.read_with(&visual.cx, |state, _| {
                assert_eq!(state.value().as_ref(), "-");
                assert_eq!(
                    Input::<i32>::value_change(state, &InputEvent::Change),
                    ValueChange::Unchanged
                );
            });
            visual.simulate_input("42");
            input.read_with(&visual.cx, |state, _| {
                assert_eq!(state.value().as_ref(), "-42");
                assert_eq!(
                    Input::<i32>::value_change(state, &InputEvent::Change),
                    ValueChange::Set(-42)
                );
            });
        }
    }

    fn check_number_steps<T: FromStr + ToString + 'static>(
        cx: &mut gpui_kit::TestAppContext,
        cases: &[(&str, &str, Option<&str>)],
    ) {
        use gpui_kit::{Render, VisualTestContext};

        use component_shape_gpui::GpuiComponentShape as _;

        struct View(Entity<NumberInputState>);
        impl Render for View {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                NumberInputField::new(&self.0)
            }
        }

        cx.update(gpui_kit::component::init);
        let window =
            cx.add_window(|window, cx| View(cx.new(|cx| NumberInput::<T>::new(window, cx))));
        let state = window.update(cx, |view, _, _| view.0.clone()).unwrap();
        let input = state.read_with(cx, |state, _| state.input.clone());
        let mut events = cx.events(&state);
        let mut visual = VisualTestContext::from_window(window.into(), cx);
        for &(value, key, expected) in cases {
            visual.update(|window, cx| {
                input.update(cx, |state, cx| {
                    state.set_value(value, window, cx);
                    state.focus(window, cx);
                });
                window.draw(cx).clear(cx);
            });
            visual.simulate_keystrokes(key);
            let actual = input.read_with(&visual.cx, |state, _| state.value().to_string());
            let change = events
                .try_recv()
                .ok()
                .map(|NumberInputEvent::Change(value)| value);
            assert_eq!(actual, expected.unwrap_or(value), "{value} {key}");
            assert_eq!(change.as_deref(), expected, "{value} {key}");
            assert!(events.try_recv().is_err());
        }
    }

    #[gpui_kit::test]
    fn number_steps_only_report_changes_inside_the_field_range(cx: &mut gpui_kit::TestAppContext) {
        check_number_steps::<u8>(
            cx,
            &[
                ("255", "up", None),
                ("0", "down", None),
                ("0", "up", Some("1")),
                ("1", "down", Some("0")),
            ],
        );
    }

    #[gpui_kit::test]
    fn u64_number_steps_preserve_integer_precision(cx: &mut gpui_kit::TestAppContext) {
        check_number_steps::<u64>(
            cx,
            &[
                ("9007199254740991", "up", Some("9007199254740992")),
                ("9007199254740992", "up", Some("9007199254740993")),
                ("9007199254740993", "down", Some("9007199254740992")),
                ("9007199254740994", "up", Some("9007199254740995")),
                ("18446744073709551614", "up", Some("18446744073709551615")),
                ("18446744073709551615", "up", None),
                ("18446744073709551615", "down", Some("18446744073709551614")),
                ("0", "down", None),
                ("", "up", Some("1")),
            ],
        );
    }

    #[test]
    fn number_input_events_parse_clear_and_preserve_invalid_values() {
        assert_eq!(
            number_input_value_change::<i32>(&NumberInputEvent::Change("42".to_owned())),
            ValueChange::Set(42)
        );
        assert_eq!(
            number_input_value_change::<i32>(&NumberInputEvent::Change(String::new())),
            ValueChange::Clear
        );
        assert_eq!(
            number_input_value_change::<i32>(&NumberInputEvent::Change("nope".to_owned())),
            ValueChange::Unchanged
        );
    }
}
