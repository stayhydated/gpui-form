use gpui_form_derive::GpuiForm;

#[derive(GpuiForm)]
#[gpui_form(empty)]
struct Demo {
    #[gpui_form(hidden)]
    title: String,
}

fn main() {}
