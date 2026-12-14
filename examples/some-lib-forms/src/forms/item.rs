use gpui_form::runtime::shape::{
    GpuiComponentEventOf, GpuiComponentStateOf, ValueChange, seed_value_binding_state, value_change,
};
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::component::Disableable as _;
use gpui_kit::component::form::field;
use gpui_kit::component::form::v_form;
use gpui_kit::component::separator::Separator;
use gpui_kit::component::v_flex;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    App, AppContext as _, Context, Entity, FocusHandle, Focusable, IntoElement, Render, Window,
};
use gpui_kit::{InteractiveElement as _, ParentElement as _, Styled as _, Subscription, div};
use some_lib::structs::form_action::FormAction;
use some_lib::structs::new_type::*;
const CONTEXT: &str = "ItemForm";
#[gpui_storybook::story_init]
pub fn init(_cx: &mut App) {}
#[gpui_storybook::story]
#[derive(gpui_storybook::StoryControls)]
pub struct ItemForm {
    current_data: ItemFormValueHolder,
    preview_open: bool,
    fields: ItemFormFields,
    focus_handle: FocusHandle,
    _subscriptions: Vec<Subscription>,
}
impl Focusable for ItemForm {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}
impl gpui_storybook::Story for ItemForm {
    fn title(cx: &gpui_kit::App) -> String {
        gpui_es_fluent::localize_label::<Item>(cx)
    }
    fn new_view(window: &mut Window, cx: &mut App) -> Entity<Self> {
        cx.new(|cx| Self::new(window, cx))
    }
}
impl ItemForm {
    fn on_index_input_event(
        &mut self,
        state: &Entity<GpuiComponentStateOf<gpui_form_collection::input::Input<Age>>>,
        event: &GpuiComponentEventOf<gpui_form_collection::input::Input<Age>, Age>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) {
        let form_change = {
            let state = state.read(_cx);
            value_change::<gpui_form_collection::input::Input<Age>, Age>(state, event)
        };
        match form_change {
            ValueChange::Set(value) => {
                self.current_data.index = value;
            },
            ValueChange::Clear => {
                self.current_data.index = <<gpui_form_collection::input::Input<
                    Age,
                > as gpui_form::runtime::shape::GpuiFormComponentShapePolicy>::ValueStoragePolicy as gpui_form::runtime::shape::DefaultValueStorage<
                    Age,
                >>::default_storage();
            },
            ValueChange::Unchanged => {},
        }
    }
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let current_data = ItemFormValueHolder::default();
        let index = cx.new(|cx| ItemFormComponents::index(window, cx));
        let mut _subscriptions = vec![cx.subscribe_in(&index, window, Self::on_index_input_event)];
        index.update(cx, |state, cx| {
            seed_value_binding_state::<gpui_form_collection::input::Input<Age>, Age>(
                state,
                Some(&current_data.index),
                window,
                cx,
            );
        });
        Self {
            current_data,
            preview_open: false,
            fields: ItemFormFields { index },
            focus_handle: cx.focus_handle(),
            _subscriptions,
        }
    }
    fn reset_form(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        *self = Self::new(window, cx);
        cx.notify();
    }
    fn submit_payload(&self) -> Result<Option<Item>, String> {
        match self.current_data.validate() {
            Ok(_) => Ok(self.current_data.clone().try_into_original().ok()),
            Err(error) => Err(format!("{error:?}")),
        }
    }
    fn submit_button(
        &self,
        cx: &mut Context<Self>,
        label: impl Into<gpui_kit::SharedString>,
        on_submit: impl Fn(Result<Option<Item>, String>, &mut Window, &mut Context<Self>) + 'static,
    ) -> gpui_kit::component::button::Button {
        gpui_kit::component::button::Button::new(format!("{}-submit-button", "item-form"))
            .label(label)
            .disabled(self.current_data.validate().is_err())
            .on_click(cx.listener(move |this, _, window, cx| {
                on_submit(this.submit_payload(), window, cx);
            }))
    }
    fn reset_button(
        &self,
        cx: &mut Context<Self>,
        label: impl Into<gpui_kit::SharedString>,
    ) -> gpui_kit::component::button::Button {
        gpui_kit::component::button::Button::new(format!("{}-reset-button", "item-form"))
            .label(label)
            .on_click(cx.listener(|this, _, window, cx| {
                this.reset_form(window, cx);
            }))
    }
    fn action_buttons(
        &self,
        cx: &mut Context<Self>,
        on_submit: impl Fn(Result<Option<Item>, String>, &mut Window, &mut Context<Self>) + 'static,
    ) -> impl IntoElement {
        div()
            .flex()
            .gap_2()
            .child(self.submit_button(
                cx,
                gpui_es_fluent::localize_message(cx, &FormAction::Submit),
                on_submit,
            ))
            .child(self.reset_button(cx, gpui_es_fluent::localize_message(cx, &FormAction::Reset)))
    }
}
impl Render for ItemForm {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let validation_errors = self.current_data.validate().err();
        v_flex()
            .key_context(CONTEXT)
            .id("item-form")
            .w_full()
            .p_4()
            .justify_start()
            .gap_3()
            .child(Separator::horizontal())
            .child(
                v_form()
                    .child({
                        let __gpui_form_field_label = {
                            let message = ItemLabelVariants::Index;
                            gpui_es_fluent::localize_message(cx, &message)
                        };
                        field()
                            .map(|this| {
                                let label = &__gpui_form_field_label;
                                let description = {
                                    let message = ItemDescriptionVariants::Index;
                                    gpui_es_fluent::localize_message(cx, &message)
                                };
                                let show_description = !description.trim().is_empty()
                                    && description.trim() != label.trim();
                                let error = {
                                    if true {
                                        validation_errors
                                            .as_ref()
                                            .and_then(|e| {
                                                let errors = e
                                                    .index()
                                                    .all()
                                                    .map(|v| gpui_es_fluent::localize_message(cx, &v))
                                                    .collect::<Vec<_>>();
                                                if errors.is_empty() {
                                                    None
                                                } else {
                                                    Some(errors.join("\n"))
                                                }
                                            })
                                    } else {
                                        None
                                    }
                                };
                                if !show_description && error.is_none() {
                                    this
                                } else {
                                    let error_color = cx.theme().danger;
                                    let field_label = label.to_string();
                                    this.description_fn(move |_, _| {
                                        use gpui_kit::{
                                            StatefulInteractiveElement as _, TestSupportExt as _,
                                        };
                                        div()
                                            .flex()
                                            .flex_col()
                                            .gap_1()
                                            .when(
                                                show_description,
                                                |this| {
                                                    this.child(
                                                        div()
                                                            .id("index-field-description")
                                                            .test_support()
                                                            .role(gpui_kit::Role::Paragraph)
                                                            .aria_label(description.clone())
                                                            .aria_description(field_label.clone())
                                                            .child(description.clone()),
                                                    )
                                                },
                                            )
                                            .when_some(
                                                error.clone(),
                                                |this, error| {
                                                    this.child(
                                                        div()
                                                            .id("index-field-error")
                                                            .test_support()
                                                            .role(gpui_kit::Role::Paragraph)
                                                            .aria_label(error.clone())
                                                            .aria_description(field_label.clone())
                                                            .text_color(error_color)
                                                            .child(error),
                                                    )
                                                },
                                            )
                                    })
                                }
                            })
                            .label(__gpui_form_field_label)
                            .child(
                                <<gpui_form_collection::input::Input<
                                    Age,
                                > as gpui_form::runtime::shape::GpuiComponentShape>::RenderComponent as gpui_form::runtime::shape::GpuiComponentRender<
                                    <gpui_form_collection::input::Input<
                                        Age,
                                    > as gpui_form::runtime::shape::GpuiComponentShape>::State,
                                >>::new(&self.fields.index),
                            )
                    })
                    .child(
                        field()
                            .label_indent(false)
                            .child(
                                self
                                    .action_buttons(
                                        cx,
                                        |payload, _, _| {
                                            let _ = payload;
                                        },
                                    ),
                            ),
                    ),
            )
            .child(Separator::horizontal())
            .child(
                gpui_kit::component::button::Button::new(
                        concat!("item-form", "-model-preview"),
                    )
                    .label(
                        gpui_es_fluent::localize_message(
                            cx,
                            &if self.preview_open {
                                FormAction::HideModelPreview
                            } else {
                                FormAction::ShowModelPreview
                            },
                        ),
                    )
                    .on_click(
                        cx
                            .listener(|this, _, _, cx| {
                                this.preview_open = !this.preview_open;
                                cx.notify();
                            }),
                    ),
            )
            .when(
                self.preview_open,
                |form| {
                    use gpui_kit::TestSupportExt as _;
                    form.child(
                        v_flex()
                            .id(concat!("item-form", "-model-preview-content"))
                            .test_support()
                            .child(format!("value_holder: {:?}", self.current_data))
                            .child(
                                format!(
                                    "try_into_original: {:?}", self.current_data.clone()
                                    .try_into_original()
                                ),
                            ),
                    )
                },
            )
    }
}
