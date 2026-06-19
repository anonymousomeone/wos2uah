use dashmap::DashMap as HashMap;
use std::sync::OnceLock;
pub mod types;
use self::types::Tag;

#[derive(Copy, Clone, Eq, PartialEq, Hash, Debug)]
pub struct ItemId(u32);

#[derive(Clone, Debug)]
pub struct Item {
    pub id: ItemId,
    pub name: String,
    pub tag: Tag,
}

pub struct ItemRegistry {
    items: HashMap<ItemId, Item>,
    next_id: std::sync::atomic::AtomicU32,
}

impl ItemRegistry {
    pub fn register(&self, name: &str, tag: Tag) -> ItemId {
        let id = ItemId(self.next_id.fetch_add(1, std::sync::atomic::Ordering::SeqCst));
        let item = Item {
            id,
            name: name.to_string(),
            tag,
        };
        self.items.insert(id, item);
        id
    }

    pub fn get(&self, id: ItemId) -> Option<Item> {
        self.items.get(&id).map(|item_ref| item_ref.clone())
    }
}

static ITEM_REGISTRY: OnceLock<ItemRegistry> = OnceLock::new();

pub fn item_registry() -> &'static ItemRegistry {
    ITEM_REGISTRY.get_or_init(|| ItemRegistry {
        items: HashMap::new(),
        next_id: std::sync::atomic::AtomicU32::new(0),
    })
}
