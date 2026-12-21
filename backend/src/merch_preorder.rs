use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct MerchVariantKey {
    pub item_id: String,
    pub size: String,
    pub color: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MerchPreorder {
    pub preorder_id: String,
    pub ticket_id: String,
    pub attendee_id: String,
    pub variant: MerchVariantKey,
    pub quantity: u32,
    pub picked_up: bool,
}

#[derive(Debug, Default)]
pub struct MerchInventory {
    stock: HashMap<MerchVariantKey, u32>,
    preorders: HashMap<String, MerchPreorder>,
}

impl MerchInventory {
    pub fn set_stock(&mut self, item_id: &str, size: &str, color: &str, available: u32) {
        self.stock.insert(
            MerchVariantKey {
                item_id: item_id.to_string(),
                size: size.to_string(),
                color: color.to_string(),
            },
            available,
        );
    }

    pub fn remaining_stock(&self, variant: &MerchVariantKey) -> u32 {
        self.stock.get(variant).copied().unwrap_or(0)
    }

    pub fn get_preorder(&self, preorder_id: &str) -> Option<&MerchPreorder> {
        self.preorders.get(preorder_id)
    }
}

pub fn reserve_variant_stock(
    inventory: &mut MerchInventory,
    variant: &MerchVariantKey,
    quantity: u32,
) -> Result<u32, String> {
    if quantity == 0 {
        return Err("quantity must be greater than zero".to_string());
    }
    let available = inventory
        .stock
        .get_mut(variant)
        .ok_or_else(|| "variant not found".to_string())?;
    if *available < quantity {
        return Err("insufficient variant stock".to_string());
    }
    *available -= quantity;
    Ok(*available)
}

pub fn create_merch_preorder(
    inventory: &mut MerchInventory,
    preorder_id: &str,
    ticket_id: &str,
    attendee_id: &str,
    variant: MerchVariantKey,
    quantity: u32,
) -> Result<MerchPreorder, String> {
    if inventory.preorders.contains_key(preorder_id) {
        return Err("duplicate preorder_id".to_string());
    }
    reserve_variant_stock(inventory, &variant, quantity)?;
    let preorder = MerchPreorder {
        preorder_id: preorder_id.to_string(),
        ticket_id: ticket_id.to_string(),
        attendee_id: attendee_id.to_string(),
        variant,
        quantity,
        picked_up: false,
    };
    inventory
        .preorders
        .insert(preorder.preorder_id.clone(), preorder.clone());
    Ok(preorder)
}

pub fn confirm_preorder_pickup(
    inventory: &mut MerchInventory,
    preorder_id: &str,
) -> Result<MerchPreorder, String> {
    let preorder = inventory
        .preorders
        .get_mut(preorder_id)
        .ok_or_else(|| "preorder not found".to_string())?;
    if preorder.picked_up {
        return Err("preorder already picked up".to_string());
    }
    preorder.picked_up = true;
    Ok(preorder.clone())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reserves_creates_and_confirms_merch_preorder() {
        let mut inventory = MerchInventory::default();
        inventory.set_stock("hoodie-1", "L", "Black", 5);
        let variant = MerchVariantKey {
            item_id: "hoodie-1".to_string(),
            size: "L".to_string(),
            color: "Black".to_string(),
        };

        let preorder = create_merch_preorder(
            &mut inventory,
            "po-1",
            "tkt-9",
            "user-42",
            variant.clone(),
            2,
        )
        .expect("preorder should succeed");
        assert!(!preorder.picked_up);
        assert_eq!(inventory.remaining_stock(&variant), 3);

        let picked = confirm_preorder_pickup(&mut inventory, "po-1")
            .expect("pickup confirmation should succeed");
        assert!(picked.picked_up);
    }
}
