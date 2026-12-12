// SPDX-License-Identifier: GPL-3.0-or-later
//
// Inventory and bag rules adapted from Shattered Pixel Dungeon Item.java,
// Bag.java and Belongings.java.
// Copyright (C) 2012-2015 Oleg Dolya
// Copyright (C) 2014-2026 Evan Debenham

//! Platform-independent inventory, nested bags, stacking and equipment state.
//!
//! The application adapter supplies stable item/type/similarity IDs and owns
//! item activation, quickslots, sorting, badges, UI, localization and Bundle
//! persistence. The model preserves the reusable storage rules and iteration
//! order while preventing invalid indices and cyclic bag ownership.

/// Stable identity of one runtime item instance.
pub type ItemInstanceId = u64;
/// Adapter-defined identity for a Java item class.
pub type ItemTypeId = u64;
/// Adapter-defined key equivalent to Java Item.isSimilar.
pub type ItemSimilarityKey = u64;
/// Stable identity of a bag container.
pub type BagId = u64;

/// One item instance or stack, optionally owning a nested bag.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ItemStack {
    pub instance_id: ItemInstanceId,
    pub type_id: ItemTypeId,
    pub similarity_key: ItemSimilarityKey,
    pub quantity: i32,
    pub stackable: bool,
    pub unique: bool,
    pub kept_through_lost_inventory: bool,
    pub bag: Option<Box<Bag>>,
}

impl ItemStack {
    pub fn new(
        instance_id: ItemInstanceId,
        type_id: ItemTypeId,
        similarity_key: ItemSimilarityKey,
        quantity: i32,
        stackable: bool,
        unique: bool,
        kept_through_lost_inventory: bool,
    ) -> Self {
        Self {
            instance_id,
            type_id,
            similarity_key,
            quantity,
            stackable,
            unique,
            kept_through_lost_inventory,
            bag: None,
        }
    }

    /// Bags are unique items and have a separate, recursively owned container.
    pub fn new_bag(
        instance_id: ItemInstanceId,
        type_id: ItemTypeId,
        similarity_key: ItemSimilarityKey,
        capacity: usize,
    ) -> Self {
        Self {
            instance_id,
            type_id,
            similarity_key,
            quantity: 1,
            stackable: false,
            unique: true,
            kept_through_lost_inventory: false,
            bag: Some(Box::new(Bag::new(instance_id, capacity))),
        }
    }

    pub const fn is_bag(&self) -> bool {
        self.bag.is_some()
    }

    pub fn is_similar(&self, other: &Self) -> bool {
        self.similarity_key == other.similarity_key
    }
}

/// Equipment iteration order matches Belongings.ItemIterator.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(usize)]
pub enum EquipmentSlot {
    Weapon = 0,
    Armor = 1,
    Artifact = 2,
    Misc = 3,
    Ring = 4,
    SecondaryWeapon = 5,
}

impl EquipmentSlot {
    pub const ALL: [Self; 6] = [
        Self::Weapon,
        Self::Armor,
        Self::Artifact,
        Self::Misc,
        Self::Ring,
        Self::SecondaryWeapon,
    ];

    pub const fn index(self) -> usize {
        self as usize
    }
}

/// Rules known by Bag.canHold and restoreFromBundle.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct InventoryContext {
    pub lost_inventory: bool,
    pub owner_attached: bool,
    /// Bundle restore temporarily bypasses LostInventory restrictions.
    pub loading: bool,
    /// The secondary weapon consumes one backpack slot.
    pub second_weapon_equipped: bool,
}

impl InventoryContext {
    const fn blocks_item(self, item: &ItemStack) -> bool {
        self.owner_attached
            && self.lost_inventory
            && !self.loading
            && !item.kept_through_lost_inventory
    }
}

/// Result of a successful collection operation.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CollectOutcome {
    IgnoredNonPositiveQuantity,
    AlreadyContained,
    Inserted {
        destination_bag: BagId,
        item: ItemInstanceId,
    },
    Merged {
        destination_bag: BagId,
        into_item: ItemInstanceId,
        added_quantity: i32,
    },
}

/// Why a collection failed. The caller receives the item back unchanged.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CollectError {
    NoCapacity,
    WouldCreateCycle,
    QuantityOverflow,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CollectFailure {
    pub reason: CollectError,
    pub item: ItemStack,
}

/// Snapshot information about one bag in the inventory tree.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct BagInfo {
    pub bag_id: BagId,
    /// None identifies the root backpack.
    pub item_instance: Option<ItemInstanceId>,
    pub capacity: usize,
    pub direct_item_count: usize,
}

/// A generic bag, including the dynamically sized hero backpack.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Bag {
    pub id: BagId,
    base_capacity: usize,
    is_backpack: bool,
    items: Vec<ItemStack>,
}

impl Bag {
    pub fn new(id: BagId, capacity: usize) -> Self {
        Self {
            id,
            base_capacity: capacity,
            is_backpack: false,
            items: Vec::new(),
        }
    }

    pub fn backpack(id: BagId) -> Self {
        Self {
            id,
            base_capacity: 20,
            is_backpack: true,
            items: Vec::new(),
        }
    }

    pub fn items(&self) -> &[ItemStack] {
        &self.items
    }

    pub fn len(&self) -> usize {
        self.items.len()
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    /// Backpack capacity is 20 + direct nested bags - secondary weapon.
    /// Other bags retain their configured fixed capacity.
    pub fn capacity(&self, second_weapon_equipped: bool) -> usize {
        if !self.is_backpack {
            return self.base_capacity;
        }

        let nested_bags = self.items.iter().filter(|item| item.is_bag()).count();
        self.base_capacity
            .saturating_add(nested_bags)
            .saturating_sub(usize::from(second_weapon_equipped))
    }

    pub fn contains_instance(&self, id: ItemInstanceId) -> bool {
        self.items.iter().any(|item| {
            item.instance_id == id
                || item
                    .bag
                    .as_ref()
                    .is_some_and(|nested| nested.contains_instance(id))
        })
    }

    fn contains_bag_id(&self, id: BagId) -> bool {
        self.id == id
            || self.items.iter().any(|item| {
                item.bag
                    .as_ref()
                    .is_some_and(|nested| nested.contains_bag_id(id))
            })
    }

    /// Equivalent to Java Bag.canHold, including LostInventory and stack merging.
    pub fn can_hold(&self, item: &ItemStack, context: InventoryContext) -> bool {
        if context.blocks_item(item) {
            return false;
        }

        if self
            .items
            .iter()
            .any(|stored| stored.instance_id == item.instance_id)
            || item.is_bag()
            || self.items.len() < self.capacity(context.second_weapon_equipped)
        {
            return true;
        }

        item.stackable && self.items.iter().any(|stored| item.is_similar(stored))
    }

    /// Collect recursively into the first existing nested bag that can hold
    /// the item, then into this container. Similar stacks merge at one level.
    ///
    /// This follows Item.collect's order. Bag-specific content evacuation
    /// (Bag.grabItems), quickslot updates and visual callbacks stay in adapters.
    pub fn collect(
        &mut self,
        item: ItemStack,
        context: InventoryContext,
    ) -> Result<CollectOutcome, CollectFailure> {
        if item.quantity <= 0 {
            return Ok(CollectOutcome::IgnoredNonPositiveQuantity);
        }

        if self
            .items
            .iter()
            .any(|stored| stored.instance_id == item.instance_id)
        {
            return Ok(CollectOutcome::AlreadyContained);
        }

        if item
            .bag
            .as_ref()
            .is_some_and(|incoming| incoming.contains_bag_id(self.id))
        {
            return Err(CollectFailure {
                reason: CollectError::WouldCreateCycle,
                item,
            });
        }

        let mut pending = item;
        for index in 0..self.items.len() {
            let can_enter_nested = self.items[index]
                .bag
                .as_ref()
                .is_some_and(|nested| nested.can_hold(&pending, context));

            if can_enter_nested {
                let nested_result = self.items[index]
                    .bag
                    .as_mut()
                    .expect("bag presence was checked")
                    .collect(pending, context);

                match nested_result {
                    Ok(outcome) => return Ok(outcome),
                    Err(failure) => {
                        if failure.reason == CollectError::WouldCreateCycle {
                            return Err(failure);
                        }
                        pending = failure.item;
                    }
                }
            }
        }

        if !self.can_hold(&pending, context) {
            return Err(CollectFailure {
                reason: CollectError::NoCapacity,
                item: pending,
            });
        }

        if pending.stackable {
            if let Some(existing) = self
                .items
                .iter_mut()
                .find(|stored| pending.is_similar(stored))
            {
                let added_quantity = pending.quantity;
                let Some(merged_quantity) = existing.quantity.checked_add(added_quantity) else {
                    return Err(CollectFailure {
                        reason: CollectError::QuantityOverflow,
                        item: pending,
                    });
                };
                existing.quantity = merged_quantity;
                return Ok(CollectOutcome::Merged {
                    destination_bag: self.id,
                    into_item: existing.instance_id,
                    added_quantity,
                });
            }
        }

        let item_id = pending.instance_id;
        self.items.push(pending);
        Ok(CollectOutcome::Inserted {
            destination_bag: self.id,
            item: item_id,
        })
    }

    /// Iterate in stable depth-first insertion order: bag item first, then
    /// its contents, matching the legacy Bag.ItemIterator.
    pub fn iter_depth_first(&self) -> Vec<&ItemStack> {
        let mut result = Vec::new();
        self.append_depth_first(&mut result);
        result
    }

    fn append_depth_first<'a>(&'a self, result: &mut Vec<&'a ItemStack>) {
        for item in &self.items {
            result.push(item);
            if let Some(nested) = item.bag.as_ref() {
                nested.append_depth_first(result);
            }
        }
    }

    pub fn get_bags(&self) -> Vec<BagInfo> {
        let mut result = vec![BagInfo {
            bag_id: self.id,
            item_instance: None,
            capacity: self.base_capacity,
            direct_item_count: self.items.len(),
        }];
        self.append_bags(&mut result);
        result
    }

    fn append_bags(&self, result: &mut Vec<BagInfo>) {
        for item in &self.items {
            if let Some(nested) = item.bag.as_ref() {
                result.push(BagInfo {
                    bag_id: nested.id,
                    item_instance: Some(item.instance_id),
                    capacity: nested.base_capacity,
                    direct_item_count: nested.items.len(),
                });
                nested.append_bags(result);
            }
        }
    }

    /// Split an arbitrary positive quantity from an item, matching Item.split.
    ///
    /// The adapter supplies the new runtime identity, just as Java reflection
    /// creates a distinct Item instance. All item metadata is copied unchanged.
    pub fn split_stack(
        &mut self,
        id: ItemInstanceId,
        amount: i32,
        new_instance_id: ItemInstanceId,
    ) -> Option<ItemStack> {
        if amount <= 0 || self.contains_instance(new_instance_id) {
            return None;
        }

        if let Some(index) = self.items.iter().position(|item| item.instance_id == id) {
            if amount >= self.items[index].quantity {
                return None;
            }

            self.items[index].quantity -= amount;
            let mut split = self.items[index].clone();
            split.instance_id = new_instance_id;
            split.quantity = amount;
            return Some(split);
        }

        for item in &mut self.items {
            if let Some(nested) = item.bag.as_mut() {
                if let Some(split) = nested.split_stack(id, amount, new_instance_id) {
                    return Some(split);
                }
            }
        }
        None
    }

    /// Remove one unit. A stack with quantity > 1 is split; a single item is
    /// detached from its direct or nested bag.
    pub fn take_one(&mut self, id: ItemInstanceId) -> Option<ItemStack> {
        let index = self.items.iter().position(|item| item.instance_id == id);
        if let Some(index) = index {
            if self.items[index].quantity <= 0 {
                return None;
            }

            if self.items[index].quantity == 1 {
                return Some(self.items.remove(index));
            }

            self.items[index].quantity = self.items[index].quantity.wrapping_sub(1);
            let mut split = self.items[index].clone();
            split.quantity = 1;
            return Some(split);
        }

        for item in &mut self.items {
            if let Some(nested) = item.bag.as_mut() {
                if let Some(detached) = nested.take_one(id) {
                    return Some(detached);
                }
            }
        }
        None
    }

    /// Remove the whole item instance from this bag or any nested bag.
    pub fn detach_all(&mut self, id: ItemInstanceId) -> Option<ItemStack> {
        if let Some(index) = self.items.iter().position(|item| item.instance_id == id) {
            return Some(self.items.remove(index));
        }

        for item in &mut self.items {
            if let Some(nested) = item.bag.as_mut() {
                if let Some(detached) = nested.detach_all(id) {
                    return Some(detached);
                }
            }
        }
        None
    }

    pub fn clear(&mut self) {
        self.items.clear();
    }

    /// Java Bag.resurrect removes non-unique direct contents.
    pub fn resurrect(&mut self) {
        self.items.retain(|item| item.unique);
    }
}

/// Equipment and backpack state, in Belongings iteration order.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Inventory {
    equipment: [Option<ItemStack>; 6],
    backpack: Bag,
    lost_inventory: bool,
    owner_attached: bool,
}

impl Inventory {
    pub fn new(backpack_id: BagId) -> Self {
        Self {
            equipment: [None, None, None, None, None, None],
            backpack: Bag::backpack(backpack_id),
            lost_inventory: false,
            owner_attached: true,
        }
    }

    pub fn set_lost_inventory(&mut self, value: bool) {
        self.lost_inventory = value;
    }

    pub fn lost_inventory(&self) -> bool {
        self.lost_inventory
    }

    pub fn set_owner_attached(&mut self, value: bool) {
        self.owner_attached = value;
    }

    pub fn raw_equipped(&self, slot: EquipmentSlot) -> Option<&ItemStack> {
        self.equipment[slot.index()].as_ref()
    }

    /// Belongings accessors hide non-kept equipment while LostInventory is active.
    pub fn equipped(&self, slot: EquipmentSlot) -> Option<&ItemStack> {
        let item = self.raw_equipped(slot)?;
        if self.lost_inventory && !item.kept_through_lost_inventory {
            None
        } else {
            Some(item)
        }
    }

    /// Returns the previous item, if any. Equipment activation/deactivation
    /// callbacks remain the application's responsibility.
    pub fn equip(&mut self, slot: EquipmentSlot, item: Option<ItemStack>) -> Option<ItemStack> {
        std::mem::replace(&mut self.equipment[slot.index()], item)
    }

    pub fn backpack(&self) -> &Bag {
        &self.backpack
    }

    pub fn backpack_mut(&mut self) -> &mut Bag {
        &mut self.backpack
    }

    pub fn backpack_capacity(&self) -> usize {
        self.backpack
            .capacity(self.equipment[EquipmentSlot::SecondaryWeapon.index()].is_some())
    }

    fn context(&self, loading: bool) -> InventoryContext {
        InventoryContext {
            lost_inventory: self.lost_inventory,
            owner_attached: self.owner_attached,
            loading,
            second_weapon_equipped: self.equipment[EquipmentSlot::SecondaryWeapon.index()]
                .is_some(),
        }
    }

    pub fn collect(&mut self, item: ItemStack) -> Result<CollectOutcome, CollectFailure> {
        self.backpack.collect(item, self.context(false))
    }

    /// Bundle restore bypasses LostInventory while the save is being rebuilt.
    pub fn collect_while_loading(
        &mut self,
        item: ItemStack,
    ) -> Result<CollectOutcome, CollectFailure> {
        self.backpack.collect(item, self.context(true))
    }

    /// Belongings iteration includes raw equipment followed by recursive
    /// backpack contents. LostInventory filtering is applied by accessors.
    pub fn iter_items(&self) -> Vec<&ItemStack> {
        let mut result = Vec::new();
        for slot in EquipmentSlot::ALL {
            if let Some(item) = self.raw_equipped(slot) {
                result.push(item);
            }
        }
        result.extend(self.backpack.iter_depth_first());
        result
    }

    pub fn get_item_by_type(&self, type_id: ItemTypeId) -> Option<&ItemStack> {
        self.iter_items().into_iter().find(|item| {
            item.type_id == type_id && (!self.lost_inventory || item.kept_through_lost_inventory)
        })
    }

    pub fn contains_instance(&self, id: ItemInstanceId) -> bool {
        self.equipment
            .iter()
            .flatten()
            .any(|item| item.instance_id == id)
            || self.backpack.contains_instance(id)
    }

    pub fn get_bags(&self) -> Vec<BagInfo> {
        self.backpack.get_bags()
    }
}

/// Current version of the platform-neutral inventory save snapshot.
pub const INVENTORY_SAVE_SCHEMA_VERSION: u16 = 1;

/// Versioned inventory data transfer object for the Android Bundle adapter.
///
/// The adapter maps legacy Bundle fields to this type and writes the returned
/// snapshot back without changing legacy item class names or IDs. Unknown item
/// payloads remain the adapter's responsibility; this type never discards
/// fields it does not own.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct InventorySaveV1 {
    pub schema_version: u16,
    pub equipment: [Option<ItemSaveV1>; 6],
    pub backpack: BagSaveV1,
    pub lost_inventory: bool,
}

/// Serializable data shape for one item instance.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ItemSaveV1 {
    pub instance_id: ItemInstanceId,
    pub type_id: ItemTypeId,
    pub similarity_key: ItemSimilarityKey,
    pub quantity: i32,
    pub stackable: bool,
    pub unique: bool,
    pub kept_through_lost_inventory: bool,
    pub bag: Option<BagSaveV1>,
}

/// Serializable data shape for one bag, preserving insertion order and capacity.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BagSaveV1 {
    pub id: BagId,
    pub base_capacity: usize,
    pub is_backpack: bool,
    pub items: Vec<ItemSaveV1>,
}

/// Errors that prevent a snapshot from being restored without ambiguity.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum InventorySaveError {
    UnsupportedVersion(u16),
    RootIsNotBackpack,
    DuplicateItemInstance(ItemInstanceId),
    DuplicateBagId(BagId),
}

impl ItemSaveV1 {
    fn from_item(item: &ItemStack) -> Self {
        Self {
            instance_id: item.instance_id,
            type_id: item.type_id,
            similarity_key: item.similarity_key,
            quantity: item.quantity,
            stackable: item.stackable,
            unique: item.unique,
            kept_through_lost_inventory: item.kept_through_lost_inventory,
            bag: item.bag.as_deref().map(BagSaveV1::from_bag),
        }
    }

    fn into_item(self) -> ItemStack {
        ItemStack {
            instance_id: self.instance_id,
            type_id: self.type_id,
            similarity_key: self.similarity_key,
            quantity: self.quantity,
            stackable: self.stackable,
            unique: self.unique,
            kept_through_lost_inventory: self.kept_through_lost_inventory,
            bag: self.bag.map(|bag| Box::new(bag.into_bag())),
        }
    }
}

impl BagSaveV1 {
    fn from_bag(bag: &Bag) -> Self {
        Self {
            id: bag.id,
            base_capacity: bag.base_capacity,
            is_backpack: bag.is_backpack,
            items: bag.items.iter().map(ItemSaveV1::from_item).collect(),
        }
    }

    fn into_bag(self) -> Bag {
        Bag {
            id: self.id,
            base_capacity: self.base_capacity,
            is_backpack: self.is_backpack,
            items: self.items.into_iter().map(ItemSaveV1::into_item).collect(),
        }
    }

    fn validate_ids(
        &self,
        item_ids: &mut std::collections::HashSet<ItemInstanceId>,
        bag_ids: &mut std::collections::HashSet<BagId>,
    ) -> Result<(), InventorySaveError> {
        if !bag_ids.insert(self.id) {
            return Err(InventorySaveError::DuplicateBagId(self.id));
        }

        for item in &self.items {
            if !item_ids.insert(item.instance_id) {
                return Err(InventorySaveError::DuplicateItemInstance(item.instance_id));
            }
            if let Some(nested) = &item.bag {
                nested.validate_ids(item_ids, bag_ids)?;
            }
        }
        Ok(())
    }
}

impl Inventory {
    /// Capture equipment, nested bags, item metadata and insertion order.
    pub fn save_snapshot_v1(&self) -> InventorySaveV1 {
        InventorySaveV1 {
            schema_version: INVENTORY_SAVE_SCHEMA_VERSION,
            equipment: std::array::from_fn(|index| {
                self.equipment[index].as_ref().map(ItemSaveV1::from_item)
            }),
            backpack: BagSaveV1::from_bag(&self.backpack),
            lost_inventory: self.lost_inventory,
        }
    }

    /// Restore a validated snapshot. The live owner is reattached by the
    /// application adapter after loading; runtime callbacks are not serialized.
    pub fn restore_snapshot(snapshot: InventorySaveV1) -> Result<Self, InventorySaveError> {
        if snapshot.schema_version != INVENTORY_SAVE_SCHEMA_VERSION {
            return Err(InventorySaveError::UnsupportedVersion(
                snapshot.schema_version,
            ));
        }
        if !snapshot.backpack.is_backpack {
            return Err(InventorySaveError::RootIsNotBackpack);
        }

        let mut item_ids = std::collections::HashSet::new();
        let mut bag_ids = std::collections::HashSet::new();
        for item in snapshot.equipment.iter().flatten() {
            if !item_ids.insert(item.instance_id) {
                return Err(InventorySaveError::DuplicateItemInstance(item.instance_id));
            }
            if let Some(bag) = &item.bag {
                bag.validate_ids(&mut item_ids, &mut bag_ids)?;
            }
        }
        snapshot
            .backpack
            .validate_ids(&mut item_ids, &mut bag_ids)?;

        Ok(Self {
            equipment: snapshot
                .equipment
                .map(|item| item.map(ItemSaveV1::into_item)),
            backpack: snapshot.backpack.into_bag(),
            lost_inventory: snapshot.lost_inventory,
            owner_attached: true,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(id: u64, kind: u64, qty: i32, stackable: bool) -> ItemStack {
        ItemStack::new(id, kind, kind, qty, stackable, false, false)
    }

    fn bag_item(id: u64, kind: u64, capacity: usize) -> ItemStack {
        ItemStack::new_bag(id, kind, kind, capacity)
    }

    #[test]
    fn stack_merge_overflow_returns_incoming_item_without_corrupting_inventory() {
        let mut bag = Bag::new(99, 4);
        bag.collect(item(1, 7, i32::MAX, true), InventoryContext::default())
            .unwrap();

        let failure = bag
            .collect(item(2, 7, 1, true), InventoryContext::default())
            .expect_err("overflowing stack merge must be rejected");

        assert_eq!(failure.reason, CollectError::QuantityOverflow);
        assert_eq!(failure.item.instance_id, 2);
        assert_eq!(failure.item.quantity, 1);
        assert_eq!(bag.len(), 1);
        assert_eq!(bag.items()[0].instance_id, 1);
        assert_eq!(bag.items()[0].quantity, i32::MAX);
    }

    #[test]
    fn versioned_snapshot_round_trips_equipment_nested_bags_and_metadata() {
        let mut inventory = Inventory::new(100);
        let mut equipped = item(1, 10, 1, false);
        equipped.unique = true;
        inventory.equip(EquipmentSlot::Armor, Some(equipped));

        let mut outer = bag_item(20, 50, 7);
        outer.kept_through_lost_inventory = true;
        outer
            .bag
            .as_mut()
            .unwrap()
            .collect(item(21, 60, 4, true), InventoryContext::default())
            .unwrap();
        inventory.collect(outer).unwrap();
        inventory.set_lost_inventory(true);

        let snapshot = inventory.save_snapshot_v1();
        assert_eq!(snapshot.schema_version, INVENTORY_SAVE_SCHEMA_VERSION);
        let restored = Inventory::restore_snapshot(snapshot).unwrap();
        assert_eq!(restored, inventory);
        assert_eq!(restored.backpack_capacity(), inventory.backpack_capacity());
    }

    #[test]
    fn snapshot_restore_rejects_unknown_versions_and_non_backpack_roots() {
        let mut snapshot = Inventory::new(100).save_snapshot_v1();
        snapshot.schema_version = INVENTORY_SAVE_SCHEMA_VERSION + 1;
        assert_eq!(
            Inventory::restore_snapshot(snapshot),
            Err(InventorySaveError::UnsupportedVersion(
                INVENTORY_SAVE_SCHEMA_VERSION + 1
            ))
        );

        let mut snapshot = Inventory::new(100).save_snapshot_v1();
        snapshot.backpack.is_backpack = false;
        assert_eq!(
            Inventory::restore_snapshot(snapshot),
            Err(InventorySaveError::RootIsNotBackpack)
        );
    }

    #[test]
    fn snapshot_restore_rejects_duplicate_item_and_bag_ids() {
        let mut inventory = Inventory::new(100);
        inventory.collect(item(1, 10, 1, false)).unwrap();
        let mut snapshot = inventory.save_snapshot_v1();
        snapshot.equipment[EquipmentSlot::Armor.index()] = snapshot.backpack.items.first().cloned();
        assert_eq!(
            Inventory::restore_snapshot(snapshot),
            Err(InventorySaveError::DuplicateItemInstance(1))
        );

        let mut inventory = Inventory::new(100);
        inventory.collect(bag_item(10, 50, 2)).unwrap();
        let mut snapshot = inventory.save_snapshot_v1();
        snapshot.backpack.items[0].bag.as_mut().unwrap().id = snapshot.backpack.id;
        assert_eq!(
            Inventory::restore_snapshot(snapshot),
            Err(InventorySaveError::DuplicateBagId(100))
        );
    }

    #[test]
    fn collection_inserts_then_merges_similar_stacks() {
        let mut bag = Bag::new(100, 1);
        let first = bag.collect(item(1, 10, 3, true), InventoryContext::default());
        assert_eq!(
            first,
            Ok(CollectOutcome::Inserted {
                destination_bag: 100,
                item: 1
            })
        );

        let merged = bag.collect(item(2, 10, 4, true), InventoryContext::default());
        assert_eq!(
            merged,
            Ok(CollectOutcome::Merged {
                destination_bag: 100,
                into_item: 1,
                added_quantity: 4
            })
        );
        assert_eq!(bag.items()[0].quantity, 7);
        assert_eq!(bag.len(), 1);
    }

    #[test]
    fn split_stack_preserves_item_metadata_and_supports_nested_bags() {
        let mut bag = Bag::new(100, 2);
        let mut original = item(1, 10, 9, true);
        original.unique = true;
        original.kept_through_lost_inventory = true;
        bag.collect(bag_item(10, 50, 2), InventoryContext::default())
            .unwrap();
        bag.items[0]
            .bag
            .as_mut()
            .unwrap()
            .collect(original, InventoryContext::default())
            .unwrap();

        let split = bag.split_stack(1, 4, 2).unwrap();
        assert_eq!(split.instance_id, 2);
        assert_eq!(split.quantity, 4);
        assert_eq!(split.type_id, 10);
        assert_eq!(split.similarity_key, 10);
        assert!(split.stackable);
        assert!(split.unique);
        assert!(split.kept_through_lost_inventory);
        assert_eq!(bag.items[0].bag.as_ref().unwrap().items()[0].quantity, 5);
    }

    #[test]
    fn split_stack_rejects_invalid_amounts_and_duplicate_instance_ids() {
        let mut bag = Bag::new(100, 1);
        bag.collect(item(1, 10, 5, true), InventoryContext::default())
            .unwrap();

        assert!(bag.split_stack(1, 0, 2).is_none());
        assert!(bag.split_stack(1, -1, 2).is_none());
        assert!(bag.split_stack(1, 5, 2).is_none());
        assert!(bag.split_stack(1, 2, 1).is_none());
        assert!(bag.split_stack(1, 2, 2).is_some());
        assert_eq!(bag.items()[0].quantity, 3);
    }

    #[test]
    fn full_bag_rejects_nonstackable_item_and_returns_it_unchanged() {
        let mut bag = Bag::new(100, 1);
        bag.collect(item(1, 10, 1, false), InventoryContext::default())
            .unwrap();
        let failed = bag.collect(item(2, 11, 1, false), InventoryContext::default());
        assert_eq!(failed.unwrap_err().reason, CollectError::NoCapacity);
        assert!(!bag.contains_instance(2));
    }

    #[test]
    fn nested_bag_is_tried_before_the_parent_container() {
        let mut bag = Bag::new(100, 1);
        bag.collect(bag_item(10, 50, 2), InventoryContext::default())
            .unwrap();

        let outcome = bag.collect(item(1, 10, 1, false), InventoryContext::default());
        assert_eq!(
            outcome,
            Ok(CollectOutcome::Inserted {
                destination_bag: 10,
                item: 1
            })
        );
        assert_eq!(bag.len(), 1);
        assert_eq!(bag.items()[0].bag.as_ref().unwrap().len(), 1);
    }

    #[test]
    fn backpack_capacity_grows_for_nested_bags_and_shrinks_for_second_weapon() {
        let mut inventory = Inventory::new(100);
        assert_eq!(inventory.backpack_capacity(), 20);

        inventory.collect(bag_item(10, 50, 5)).unwrap();
        assert_eq!(inventory.backpack_capacity(), 21);

        inventory.equip(EquipmentSlot::SecondaryWeapon, Some(item(90, 90, 1, false)));
        assert_eq!(inventory.backpack_capacity(), 20);
    }

    #[test]
    fn lost_inventory_hides_equipment_and_rejects_non_kept_collection() {
        let mut inventory = Inventory::new(100);
        inventory.equip(EquipmentSlot::Weapon, Some(item(1, 10, 1, false)));
        let mut kept = item(2, 11, 1, false);
        kept.kept_through_lost_inventory = true;
        inventory.equip(EquipmentSlot::Armor, Some(kept));

        inventory.set_lost_inventory(true);
        assert!(inventory.equipped(EquipmentSlot::Weapon).is_none());
        assert_eq!(
            inventory
                .equipped(EquipmentSlot::Armor)
                .unwrap()
                .instance_id,
            2
        );

        assert_eq!(
            inventory.collect(item(3, 12, 1, false)).unwrap_err().reason,
            CollectError::NoCapacity
        );
        assert!(inventory.collect(item(4, 13, 1, false)).is_err());
        let mut allowed = item(5, 13, 1, false);
        allowed.kept_through_lost_inventory = true;
        assert!(inventory.collect(allowed).is_ok());
    }

    #[test]
    fn bundle_loading_temporarily_bypasses_lost_inventory() {
        let mut inventory = Inventory::new(100);
        inventory.set_lost_inventory(true);
        assert!(inventory.collect(item(1, 10, 1, false)).is_err());
        assert!(inventory
            .collect_while_loading(item(2, 10, 1, false))
            .is_ok());
    }

    #[test]
    fn inventory_iteration_preserves_equipment_then_depth_first_bag_order() {
        let mut inventory = Inventory::new(100);
        inventory.equip(EquipmentSlot::Weapon, Some(item(1, 10, 1, false)));
        inventory.equip(EquipmentSlot::Armor, Some(item(2, 20, 1, false)));
        inventory.collect(bag_item(10, 50, 5)).unwrap();
        inventory
            .backpack_mut()
            .items
            .iter_mut()
            .find(|item| item.instance_id == 10)
            .unwrap()
            .bag
            .as_mut()
            .unwrap()
            .collect(item(11, 60, 1, false), InventoryContext::default())
            .unwrap();
        inventory.collect(item(3, 30, 1, false)).unwrap();

        let ids: Vec<_> = inventory
            .iter_items()
            .iter()
            .map(|item| item.instance_id)
            .collect();
        assert_eq!(ids, vec![1, 2, 10, 11, 3]);
    }

    #[test]
    fn bag_iteration_and_get_bags_include_nested_containers() {
        let mut inventory = Inventory::new(100);
        inventory.collect(bag_item(10, 50, 5)).unwrap();
        let outer = inventory
            .backpack_mut()
            .items
            .iter_mut()
            .find(|item| item.instance_id == 10)
            .unwrap();
        outer
            .bag
            .as_mut()
            .unwrap()
            .collect(bag_item(11, 51, 3), InventoryContext::default())
            .unwrap();

        let bags = inventory.get_bags();
        assert_eq!(
            bags.iter().map(|bag| bag.bag_id).collect::<Vec<_>>(),
            vec![100, 10, 11]
        );
    }

    #[test]
    fn take_one_splits_a_stack_and_detach_all_removes_nested_items() {
        let mut bag = Bag::new(100, 5);
        bag.collect(item(1, 10, 3, true), InventoryContext::default())
            .unwrap();

        let split = bag.take_one(1).unwrap();
        assert_eq!(split.quantity, 1);
        assert_eq!(bag.items()[0].quantity, 2);

        let mut nested_item = bag_item(10, 50, 3);
        nested_item
            .bag
            .as_mut()
            .unwrap()
            .collect(item(2, 11, 1, false), InventoryContext::default())
            .unwrap();
        bag.collect(nested_item, InventoryContext::default())
            .unwrap();

        let removed = bag.detach_all(2).unwrap();
        assert_eq!(removed.instance_id, 2);
        assert!(!bag.contains_instance(2));
    }

    #[test]
    fn resurrect_keeps_unique_direct_items_and_removes_nonunique_items() {
        let mut bag = Bag::new(100, 5);
        bag.collect(item(1, 10, 1, false), InventoryContext::default())
            .unwrap();
        let mut unique = item(2, 11, 1, false);
        unique.unique = true;
        bag.collect(unique, InventoryContext::default()).unwrap();

        bag.resurrect();
        assert_eq!(
            bag.items()
                .iter()
                .map(|item| item.instance_id)
                .collect::<Vec<_>>(),
            vec![2]
        );
    }

    #[test]
    fn collect_ignores_zero_or_negative_quantity_and_prevents_cycles() {
        let mut bag = Bag::new(100, 5);
        assert_eq!(
            bag.collect(item(1, 10, 0, true), InventoryContext::default()),
            Ok(CollectOutcome::IgnoredNonPositiveQuantity)
        );

        let mut outer = bag_item(10, 50, 5);
        let inner = bag_item(11, 51, 5);
        outer
            .bag
            .as_mut()
            .unwrap()
            .collect(inner, InventoryContext::default())
            .unwrap();

        let nested = outer.bag.as_mut().unwrap();
        let cycle_item = ItemStack {
            instance_id: 20,
            type_id: 50,
            similarity_key: 50,
            quantity: 1,
            stackable: false,
            unique: true,
            kept_through_lost_inventory: false,
            // The incoming bag already contains the destination bag ID.
            bag: Some(Box::new(Bag::new(10, 5))),
        };
        assert_eq!(
            nested
                .collect(cycle_item, InventoryContext::default())
                .unwrap_err()
                .reason,
            CollectError::WouldCreateCycle
        );
    }
}
