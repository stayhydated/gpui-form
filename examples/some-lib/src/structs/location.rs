//! Example of nested infinite select enums for location selection.
//!
//! This demonstrates a 3-level hierarchy: Country -> State/Province -> City
//! using the InfiniteSelect derive macro.

use es_fluent::{EsFluent, EsFluentLabel, EsFluentVariants};
use gpui_form_component::InfiniteSelect;
use gpui_form_component::infinite_select::InfiniteSelectItem;
use gpui_kit::component::select::SearchableVec;
use strum::EnumIter;

// ============================================================================
// Level 3: Cities (leaf nodes - no inner values)
// ============================================================================

#[derive(
    Clone, Debug, Default, EnumIter, EsFluent, EsFluentLabel, InfiniteSelect, Eq, PartialEq,
)]
pub enum CaliforniaCity {
    #[default]
    LosAngeles,
    SanFrancisco,
    SanDiego,
    SanJose,
    Sacramento,
}

#[derive(
    Clone, Debug, Default, EnumIter, EsFluent, EsFluentLabel, InfiniteSelect, Eq, PartialEq,
)]
pub enum TexasCity {
    #[default]
    Houston,
    Dallas,
    Austin,
    SanAntonio,
    FortWorth,
}

#[derive(
    Clone, Debug, Default, EnumIter, EsFluent, EsFluentLabel, InfiniteSelect, Eq, PartialEq,
)]
pub enum NewYorkCity {
    #[default]
    NewYorkCity,
    Buffalo,
    Rochester,
    Albany,
    Syracuse,
}

#[derive(
    Clone, Debug, Default, EnumIter, EsFluent, EsFluentLabel, InfiniteSelect, Eq, PartialEq,
)]
pub enum OntarioCity {
    #[default]
    Toronto,
    Ottawa,
    Mississauga,
    Hamilton,
    London,
}

#[derive(
    Clone, Debug, Default, EnumIter, EsFluent, EsFluentLabel, InfiniteSelect, Eq, PartialEq,
)]
pub enum QuebecCity {
    #[default]
    Montreal,
    QuebecCity,
    Laval,
    Gatineau,
    Longueuil,
}

#[derive(
    Clone, Debug, Default, EnumIter, EsFluent, EsFluentLabel, InfiniteSelect, Eq, PartialEq,
)]
pub enum BritishColumbiaCity {
    #[default]
    Vancouver,
    Victoria,
    Surrey,
    Burnaby,
    Richmond,
}

// ============================================================================
// Level 2: States/Provinces (contain cities)
// ============================================================================

#[derive(
    Clone, Debug, EnumIter, EsFluent, EsFluentVariants, EsFluentLabel, InfiniteSelect, Eq, PartialEq,
)]
#[fluent_variants(keys = ["description", "label"])]
pub enum USAState {
    California(CaliforniaCity),
    Texas(TexasCity),
    NewYork(NewYorkCity),
}

impl Default for USAState {
    fn default() -> Self {
        Self::California(CaliforniaCity::default())
    }
}

#[derive(
    Clone, Debug, EnumIter, EsFluent, EsFluentVariants, EsFluentLabel, InfiniteSelect, Eq, PartialEq,
)]
#[fluent_variants(keys = ["description", "label"])]
pub enum CanadaProvince {
    Ontario(OntarioCity),
    Quebec(QuebecCity),
    BritishColumbia(BritishColumbiaCity),
}

impl Default for CanadaProvince {
    fn default() -> Self {
        Self::Ontario(OntarioCity::default())
    }
}

// ============================================================================
// Level 1: Countries (contain states/provinces)
// ============================================================================

#[derive(
    Clone, Debug, EnumIter, EsFluent, EsFluentVariants, EsFluentLabel, InfiniteSelect, Eq, PartialEq,
)]
#[fluent_variants(keys = ["description", "label"])]
pub enum Country {
    USA(USAState),
    Canada { province: CanadaProvince },
}

impl Default for Country {
    fn default() -> Self {
        Self::USA(USAState::default())
    }
}

// ============================================================================
// Form struct using the nested infinite select enum
// ============================================================================

use gpui_form::GpuiForm;

/// Filter each level by its localized item titles.
pub type LocationChoices = SearchableVec<InfiniteSelectItem<Country>>;

/// A form that demonstrates tuple select with nested enums.
#[derive(Clone, Debug, Default, EsFluentLabel, EsFluentVariants, GpuiForm)]
#[fluent_variants(keys = ["description", "label"])]
pub struct LocationForm {
    /// User's name
    #[gpui_form(component(gpui_form_collection::input::Input::<_>))]
    pub name: String,

    /// Location selection using cascading selects
    #[gpui_form(component(
        gpui_form_component::infinite_select::InfiniteSelect::<_, LocationChoices>.searchable(true)
    ))]
    pub location: Country,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::i18n::{Languages, apply_locale};
    use gpui_form_component::infinite_select::{InfiniteSelectState, to_select_items};
    use gpui_kit::component::{IndexPath, select::SelectDelegate as _};
    use gpui_kit::{AppContext as _, Entity};

    #[gpui_kit::test]
    fn location_search_filters_and_restores_countries(cx: &mut gpui_kit::TestAppContext) {
        cx.update(gpui_kit::component::init);
        cx.add_empty_window().update(|window, cx| {
            apply_locale(Languages::En, cx).unwrap();
            let _location: Entity<InfiniteSelectState<Country, LocationChoices>> =
                cx.new(|cx| LocationFormFormComponents::location(window, cx));
            let mut choices = LocationChoices::from(to_select_items::<Country>(cx));
            choices.perform_search("can", window, cx).detach();
            assert_eq!(choices.items_count(0), 1);
            assert!(matches!(
                choices.item(IndexPath::new(0)).unwrap().get_value(),
                Country::Canada { .. }
            ));
            choices.perform_search("", window, cx).detach();
            assert_eq!(choices.items_count(0), 2);
        });
    }
}
