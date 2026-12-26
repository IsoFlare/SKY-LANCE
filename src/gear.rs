//! Reading what the items in play can do, from their components.

use crate::rules;
use mod_api::*;

/// `component` as `stack` holds it: the stack's own change if any, else the item's default.
pub fn component(host: &dyn Host, stack: &ItemStack, id: &str) -> Option<Tag> {
    if let Some(patch) = stack.components().map(Components::as_nbt) {
        if let Some(value) = patch.get(&id.into()) {
            return Some(value.clone());
        }
        let removed = format!("!{id}");
        if patch.get(&removed.as_str().into()).is_some() {
            return None;
        }
    }
    host.item_default_component(stack.item(), id)
}

fn number(tag: &Tag) -> Option<f64> {
    match tag {
        Tag::Byte(v) => Some(f64::from(*v)),
        Tag::Short(v) => Some(f64::from(*v)),
        Tag::Int(v) => Some(f64::from(*v)),
        Tag::Long(v) => Some(*v as f64),
        Tag::Float(bits) => Some(f64::from(f32::from_bits(*bits))),
        Tag::Double(bits) => Some(f64::from_bits(*bits)),
        _ => None,
    }
}

/// Ticks a spear must be held before letting go launches: its kinetic weapon's charge delay.
pub fn wind_up(host: &dyn Host, spear: &ItemStack) -> i32 {
    match component(host, spear, "minecraft:kinetic_weapon") {
        Some(Tag::Compound(kinetic)) => kinetic
            .get(&"delay_ticks".into())
            .and_then(number)
            .map_or(rules::DEFAULT_WIND_UP, |ticks| ticks as i32),
        _ => rules::DEFAULT_WIND_UP,
    }
}

/// Whether the next point of wear breaks `stack`.
pub fn breaking(host: &dyn Host, stack: &ItemStack) -> bool {
    let max = component(host, stack, "minecraft:max_damage")
        .and_then(|tag| number(&tag))
        .map(|max| max as u32);
    let unbreakable = component(host, stack, "minecraft:unbreakable").is_some();
    rules::about_to_break(stack.damage(), max, unbreakable)
}

/// Whether the chest item lets its wearer glide right now.
pub fn usable_glider(host: &dyn Host, chest: &ItemStack) -> bool {
    component(host, chest, "minecraft:glider").is_some() && !breaking(host, chest)
}

/// The level of `enchantment` on `stack`, or 0 without it.
pub fn enchantment_level(host: &dyn Host, stack: &ItemStack, enchantment: &str) -> i32 {
    match component(host, stack, "minecraft:enchantments") {
        Some(Tag::Compound(levels)) => levels
            .get(&enchantment.into())
            .and_then(number)
            .map_or(0, |level| level as i32),
        _ => 0,
    }
}

pub fn is_spear(host: &dyn Host, stack: &ItemStack) -> bool {
    let Some(tag) = Identifier::parse("minecraft:spears")
        .ok()
        .and_then(|id| host.tags().key(&id))
    else {
        return false;
    };
    host.tags().is_in_tag(stack.item(), tag.typed()) == Some(true)
}
