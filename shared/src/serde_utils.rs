use crate::data::modifier::ModifiableValue;

pub fn is_false(value: &bool) -> bool {
    !*value
}

pub fn default_true() -> bool {
    true
}

pub fn default_1f64() -> f64 {
    1.0
}

pub fn default_one() -> u8 {
    1
}

pub fn default_modifiable_one() -> ModifiableValue<u8> {
    1.into()
}
